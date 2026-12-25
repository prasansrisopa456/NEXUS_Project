//! The C code that the compiler writes to call C functions.
//!
//! Most C functions are called directly. Two kinds are called through a
//! small C function written here, which the C compiler then compiles:
//!
//! - a function that a header declares. The small function includes the
//!   header and calls the real one, so the C compiler converts each
//!   value to the type the header gives (an `i64` to a `size_t`, an
//!   `f64` to a `float`, a `short` result to an `i32`), and rejects a
//!   call that the header does not allow;
//! - a function that takes or returns a struct. How a struct is passed
//!   differs from one platform to the next, and the C compiler knows it.
//!   The generated code passes the address, and the small function
//!   passes the struct itself;
//! - a declaration with a C expression, `= "..."`, which is what the
//!   small function computes.
//!
//! A NEXUS function that C code calls with a struct gets a small C
//! function the other way round. The driver has the C compiler turn
//! all of this into LLVM IR and puts it into each module of the
//! program, so the small functions are put inline where they are used.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::ast::{ExternDecl, Ty};
use crate::check::Types;
use crate::diag;

/// The structs that cross to C, each with its number in the C code.
struct Structs<'a> {
    types: &'a Types,
    names: Vec<String>,
    text: String,
}

impl Structs<'_> {
    /// The C type for `ty`, declaring the structs it needs first.
    fn c_type(&mut self, ty: &Ty) -> String {
        match ty {
            Ty::I32 => "int32_t".into(),
            Ty::I64 => "int64_t".into(),
            Ty::F64 => "double".into(),
            Ty::Bool => "bool".into(),
            Ty::Str => "const char *".into(),
            Ty::Struct(name) => {
                if let Some(index) = self.names.iter().position(|known| known == name) {
                    return format!("struct nxs{index}");
                }
                let fields: Vec<String> =
                    self.types.structs[name].fields.iter().enumerate().map(|(i, (_, ty))| format!("{} f{i};", self.c_type(ty))).collect();
                let index = self.names.len();
                self.names.push(name.clone());
                writeln!(self.text, "struct nxs{index} {{ {} }}; // {name}", fields.join(" ")).unwrap();
                format!("struct nxs{index}")
            }
            _ => "void *".into(),
        }
    }
}

/// The headers that the program names, in the order they are first named.
pub fn headers(types: &Types) -> Vec<String> {
    let mut headers: Vec<String> = Vec::new();
    for (_, link, _) in types.links() {
        if link.ends_with(".h") && !headers.contains(&link) {
            headers.push(link);
        }
    }
    headers
}

/// A name that C accepts for the NEXUS name `name`.
pub fn c_name(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect()
}

/// The name of the function that a call of a C function goes to: the
/// function itself, or the one written here to call it. `key` is the
/// name the function has in `types.externs`; each call of a function
/// with `...` has its own.
pub fn target(types: &Types, key: &str, decl: &ExternDecl) -> String {
    if !types.wrapped(decl) {
        decl.symbol.clone()
    } else if decl.variadic {
        let extra: Vec<String> = types.fns[key].params[decl.params.len()..].iter().map(|ty| ty.to_string()).collect();
        format!("nxffi_{}__{}", decl.symbol, extra.join("_"))
    } else {
        format!("nxffi_{}", decl.symbol)
    }
}

/// True for a NEXUS function given to C that takes or returns a struct:
/// C code calls it through a function written here.
pub fn struct_callback(types: &Types, name: &str) -> bool {
    let sig = &types.fns[name];
    sig.params.iter().chain([&sig.ret]).any(|ty| matches!(ty, Ty::Struct(_)))
}

/// The C code for the program, or `None` if it needs none. `files` and
/// `src` give the place of each declaration, so that what the C
/// compiler reports names the NEXUS file.
pub fn generate(types: &Types, files: &[String], src: &str) -> Option<String> {
    let mut wrapped: BTreeMap<String, (&String, &ExternDecl)> = BTreeMap::new();
    for (key, decl) in types.externs.iter().filter(|(_, decl)| types.wrapped(decl)) {
        wrapped.entry(target(types, key, decl)).or_insert((key, decl));
    }
    let callbacks: Vec<&String> = types.callbacks.iter().filter(|name| struct_callback(types, name)).collect();
    if wrapped.is_empty() && callbacks.is_empty() {
        return None;
    }
    let mut structs = Structs { types, names: Vec::new(), text: String::new() };
    let mut functions = String::new();
    for (index, (name, (key, decl))) in wrapped.iter().enumerate() {
        let sig = &types.fns[*key];
        let struct_params = sig.params.iter().any(|ty| matches!(ty, Ty::Struct(_)));
        let struct_ret = matches!(sig.ret, Ty::Struct(_));
        let has_header = decl.links.iter().any(|link| link.ends_with(".h"));
        let c_types: Vec<String> = sig.params.iter().map(|ty| structs.c_type(ty)).collect();
        let c_ret = if sig.ret == Ty::Unit { "void".to_string() } else { structs.c_type(&sig.ret) };

        let start = decl.name_span.start.min(src.len());
        let file = &files[diag::file_index(src, start).min(files.len() - 1)];
        let (line, _) = diag::line_col(src, start);
        writeln!(functions, "#line {line} \"{}\"", file.replace('\\', "\\\\").replace('"', "\\\"")).unwrap();

        // A C expression names the parameters as the declaration does.
        let names: Vec<String> = (0..sig.params.len())
            .map(|i| match (&decl.expr, decl.params.get(i)) {
                (Some(_), Some(param)) => param.name.clone(),
                _ => format!("a{i}"),
            })
            .collect();
        let mut params: Vec<String> = Vec::new();
        let mut copies = String::new();
        for ((ty, c_type), name) in sig.params.iter().zip(&c_types).zip(&names) {
            if matches!(ty, Ty::Struct(_)) {
                params.push(format!("const {c_type} *{name}_p"));
                write!(copies, "{c_type} {name} = *{name}_p; ").unwrap();
            } else {
                params.push(format!("{c_type} {name}"));
            }
        }

        // What is computed. A function that a header declares is called
        // as it is declared, so the C compiler checks the call. A struct
        // argument has another type than the header gives, and without
        // a header there is no declaration; then the function is taken
        // as one with these parameters.
        let taken_as = decl.expr.is_none() && (struct_params || (struct_ret && !has_header));
        let call = if let Some(expr) = &decl.expr {
            format!("({expr})")
        } else if taken_as {
            let function = if has_header {
                decl.symbol.clone()
            } else {
                writeln!(functions, "extern void nxsym{index}(void) __asm__(NX_TEXT(__USER_LABEL_PREFIX__) \"{}\");", decl.symbol).unwrap();
                format!("nxsym{index}")
            };
            let list = if c_types.is_empty() { "void".to_string() } else { c_types.join(", ") };
            format!("(({c_ret} (*)({list})){function})({})", names.join(", "))
        } else {
            format!("{}({})", decl.symbol, names.join(", "))
        };
        let (ret, body) = match &sig.ret {
            Ty::Unit => ("void".to_string(), format!("{call};")),
            Ty::Struct(_) => {
                params.push(format!("{c_ret} *out"));
                let body = if taken_as {
                    format!("*out = {call};")
                } else {
                    // The C struct has its own name; it must be as large.
                    format!(
                        "__typeof__({call}) result = {call}; _Static_assert(sizeof result == sizeof *out, \"the struct does not have the size of the C struct\"); __builtin_memcpy(out, &result, sizeof result);"
                    )
                };
                ("void".to_string(), body)
            }
            // A result that is an address may point to something `const`.
            Ty::Ptr => (c_ret.clone(), format!("const void *result = {call}; return (void *)result;")),
            _ => (c_ret.clone(), format!("return {call};")),
        };
        let params = if params.is_empty() { "void".to_string() } else { params.join(", ") };
        writeln!(functions, "{ret} {name}({params}) {{ {copies}{body} }}").unwrap();
    }

    // What C code calls for a NEXUS function with a struct: it passes
    // the addresses on to the function `nxcbp_...` of the generated code.
    for name in callbacks {
        let sig = &types.fns[name];
        let c_types: Vec<String> = sig.params.iter().map(|ty| structs.c_type(ty)).collect();
        let c_ret = if sig.ret == Ty::Unit { "void".to_string() } else { structs.c_type(&sig.ret) };
        let struct_ret = matches!(sig.ret, Ty::Struct(_));
        let (mut inner, mut outer, mut args) = (Vec::new(), Vec::new(), Vec::new());
        for (i, (ty, c_type)) in sig.params.iter().zip(&c_types).enumerate() {
            outer.push(format!("{c_type} a{i}"));
            if matches!(ty, Ty::Struct(_)) {
                inner.push(format!("const {c_type} *"));
                args.push(format!("&a{i}"));
            } else {
                inner.push(c_type.clone());
                args.push(format!("a{i}"));
            }
        }
        if struct_ret {
            inner.push(format!("{c_ret} *"));
            args.push("&out".to_string());
        }
        let list = |items: &[String]| if items.is_empty() { "void".to_string() } else { items.join(", ") };
        let c = c_name(name);
        let inner_ret = if struct_ret { "void" } else { c_ret.as_str() };
        writeln!(functions, "{inner_ret} nxcbp_{c}({});", list(&inner)).unwrap();
        let body = match (&sig.ret, struct_ret) {
            (_, true) => format!("{c_ret} out; nxcbp_{c}({}); return out;", args.join(", ")),
            (Ty::Unit, _) => format!("nxcbp_{c}({});", args.join(", ")),
            _ => format!("return nxcbp_{c}({});", args.join(", ")),
        };
        writeln!(functions, "{c_ret} nxcb_{c}({}) {{ {body} }}", list(&outer)).unwrap();
    }

    let mut out = String::from("// Written by the NEXUS compiler, to call C functions.\n#include <stdbool.h>\n#include <stdint.h>\n");
    for header in headers(types) {
        writeln!(out, "#include \"{header}\"").unwrap();
    }
    out.push_str("#define NX_TEXT2(x) #x\n#define NX_TEXT(x) NX_TEXT2(x)\n");
    out.push_str(&structs.text);
    out.push_str(&functions);
    Some(out)
}
