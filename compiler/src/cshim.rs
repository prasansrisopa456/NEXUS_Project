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
//!   passes the struct itself.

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

/// The C code for the program, or `None` if every C function is called
/// directly. `files` and `src` give the place of each declaration, so
/// that what the C compiler reports names the NEXUS file.
pub fn generate(types: &Types, files: &[String], src: &str) -> Option<String> {
    let mut wrapped: BTreeMap<&str, &ExternDecl> = BTreeMap::new();
    for decl in types.externs.values().filter(|decl| types.wrapped(decl)) {
        wrapped.entry(decl.symbol.as_str()).or_insert(decl);
    }
    if wrapped.is_empty() {
        return None;
    }
    let mut structs = Structs { types, names: Vec::new(), text: String::new() };
    let mut functions = String::new();
    for (index, (symbol, decl)) in wrapped.iter().enumerate() {
        let sig = &types.fns[&decl.name];
        let by_struct = sig.params.iter().chain([&sig.ret]).any(|ty| matches!(ty, Ty::Struct(_)));
        let has_header = decl.links.iter().any(|link| link.ends_with(".h"));
        let c_types: Vec<String> = sig.params.iter().map(|ty| structs.c_type(ty)).collect();
        let c_ret = if sig.ret == Ty::Unit { "void".to_string() } else { structs.c_type(&sig.ret) };

        let start = decl.name_span.start.min(src.len());
        let file = &files[diag::file_index(src, start).min(files.len() - 1)];
        let (line, _) = diag::line_col(src, start);
        writeln!(functions, "#line {line} \"{}\"", file.replace('\\', "\\\\").replace('"', "\\\"")).unwrap();

        // What is called: the function as the header declares it, or,
        // for a struct, the function taken as one with these parameters.
        let callee = if by_struct {
            let target = if has_header {
                symbol.to_string()
            } else {
                writeln!(functions, "extern void nxsym{index}(void) __asm__(NX_TEXT(__USER_LABEL_PREFIX__) \"{symbol}\");").unwrap();
                format!("nxsym{index}")
            };
            let list = if c_types.is_empty() { "void".to_string() } else { c_types.join(", ") };
            format!("(({c_ret} (*)({list})){target})")
        } else {
            symbol.to_string()
        };

        let mut params: Vec<String> = Vec::new();
        let mut args: Vec<String> = Vec::new();
        for (i, (ty, c_type)) in sig.params.iter().zip(&c_types).enumerate() {
            if matches!(ty, Ty::Struct(_)) {
                params.push(format!("const {c_type} *a{i}"));
                args.push(format!("*a{i}"));
            } else {
                params.push(format!("{c_type} a{i}"));
                args.push(format!("a{i}"));
            }
        }
        let call = format!("{callee}({})", args.join(", "));
        let (ret, body) = match &sig.ret {
            Ty::Unit => ("void".to_string(), format!("{call};")),
            Ty::Struct(_) => {
                params.push(format!("{c_ret} *out"));
                ("void".to_string(), format!("*out = {call};"))
            }
            // A result that is an address may point to something `const`.
            Ty::Ptr => (c_ret.clone(), format!("const void *result = {call}; return (void *)result;")),
            _ => (c_ret.clone(), format!("return {call};")),
        };
        let params = if params.is_empty() { "void".to_string() } else { params.join(", ") };
        writeln!(functions, "{ret} nxffi_{symbol}({params}) {{ {body} }}").unwrap();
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
