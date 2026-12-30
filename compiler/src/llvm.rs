//! Lowers verified NIR to textual LLVM IR.
//!
//! Every NIR local becomes an `alloca` slot; LLVM's mem2reg pass turns
//! these into registers. Strings and panics are handled by the C runtime in
//! `runtime.c`, which is compiled together with the program.

use crate::ast::{BinOp, Mode, Ty, UnOp};
use crate::cshim;
use crate::check::{Types, ARENA_FNS, DISTINCT, LIST_FNS, PTR_FNS, SHARED_FNS, VALUE_FNS};
use crate::nir::*;
use crate::parallel::at_once;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write;

/// What the generated `main` does.
#[derive(Clone, Copy)]
pub enum Entry<'a> {
    /// Calls the program's `main` function.
    Program,
    /// Runs the test function selected by the first command-line argument.
    Tests(&'a [String]),
}

/// `files` are the names of the program's source files, main file first.
pub fn generate(module: &Module, types: &Types, entry: Entry, files: &[String]) -> String {
    let all: Vec<&Function> = module.functions.iter().collect();
    emit(types, &Glue::new(types), Some(entry), files, &all, &[], false)
}

/// The weight above which the functions of one file are several modules.
const LARGE: usize = 8_000;

/// About how much work a function is for clang: its statements and blocks.
fn weight(f: &Function) -> usize {
    f.blocks.iter().map(|block| 1 + block.stmts.len()).sum()
}

/// The same program as one LLVM module per source file, so that a file
/// that has not changed does not have to be compiled again. A function
/// goes into the module of the file that declares it; `modules` are the
/// dotted names of the files, main file first. A file of more than
/// `LARGE` is several modules, so that they can be compiled at once.
pub fn generate_units(module: &Module, types: &Types, entry: Entry, files: &[String], modules: &[String]) -> Vec<String> {
    // An instance of a generic function is named after the function, as
    // in `text.join<i32>`, and belongs to the same file.
    let unit_of = |f: &Function| {
        let base = f.name.split('<').next().unwrap_or(&f.name);
        let owner = modules.iter().enumerate().skip(1).filter(|(_, name)| base.strip_prefix(name.as_str()).is_some_and(|rest| rest.starts_with('.')));
        owner.max_by_key(|(_, name)| name.len()).map_or(0, |(index, _)| index)
    };
    let mut of_files: Vec<Vec<&Function>> = vec![Vec::new(); files.len().max(1)];
    for f in &module.functions {
        of_files[unit_of(f)].push(f);
    }
    // The functions of one module, and what `main` does if it is there.
    let units: Vec<(Vec<&Function>, Option<Entry>)> = of_files
        .into_iter()
        .flat_map(parts)
        .enumerate()
        .map(|(index, own)| (own, if index == 0 { Some(entry) } else { None }))
        .collect();
    let glue = Glue::new(types);
    at_once(&units, |(own, entry)| {
        // The functions of other modules that this one calls.
        let mut called: HashSet<&str> = HashSet::new();
        for block in own.iter().flat_map(|f| &f.blocks) {
            let mut operands: Vec<&Operand> = block.term.operand().into_iter().collect();
            for stmt in &block.stmts {
                match &stmt.kind {
                    StmtKind::Call(name, args) | StmtKind::Assign(_, Rvalue::Call(name, args)) => {
                        called.insert(name);
                        // A function whose address is taken is used here too.
                        if let ("fn_ptr", Some(Operand::Str(target))) = (name.as_str(), args.first()) {
                            called.insert(target);
                        }
                        operands.extend(args);
                    }
                    StmtKind::Assign(_, rvalue) => operands.extend(rvalue.operands()),
                    StmtKind::Print(operand) => operands.push(operand),
                    StmtKind::Drop(_) | StmtKind::MarkMoved(_) => {}
                }
            }
            // So is a function that is used as a value.
            called.extend(operands.into_iter().filter_map(|operand| match operand {
                Operand::Fn(name) => Some(name.as_str()),
                _ => None,
            }));
        }
        // The code that ends a value is in every file, and calls
        // the `drop` of a struct wherever that was written.
        called.extend(module.functions.iter().map(|f| f.name.as_str()).filter(|name| name.starts_with("Drop.drop<")));
        match entry {
            Some(Entry::Program) => {
                called.insert("main");
            }
            Some(Entry::Tests(names)) => called.extend(names.iter().map(|name| name.as_str())),
            None => {}
        }
        let here: HashSet<&str> = own.iter().map(|f| f.name.as_str()).collect();
        let foreign: Vec<&Function> =
            module.functions.iter().filter(|f| called.contains(f.name.as_str()) && !here.contains(f.name.as_str())).collect();
        emit(types, &glue, *entry, files, own, &foreign, true)
    })
}

/// The functions of one file, in as many parts of about the same weight as
/// it takes for none to be much more than `LARGE`: their order is kept, so
/// that functions that stand together, and call each other, stay together.
fn parts(own: Vec<&Function>) -> Vec<Vec<&Function>> {
    let whole: usize = own.iter().map(|f| weight(f)).sum();
    let count = whole.div_ceil(LARGE).max(1);
    let mut parts = vec![Vec::new()];
    let mut before = 0;
    for f in own {
        if before * count >= whole * parts.len() {
            parts.push(Vec::new());
        }
        before += weight(f);
        parts.last_mut().unwrap().push(f);
    }
    parts
}

/// What the compiler writes for the types of a program: how LLVM lays
/// each out, how a value is dropped, compared, and hashed, and what the
/// runtime is told about it. It is made once, and each module gets the
/// pieces that it uses: a program has hundreds of types, and clang would
/// read all of them again for every file.
struct Glue {
    pieces: Vec<Piece>,
    /// Which piece defines a name.
    by_name: HashMap<String, usize>,
}

struct Piece {
    text: String,
    /// The pieces that this one names.
    uses: Vec<usize>,
}

impl Glue {
    fn new(types: &Types) -> Glue {
        let mut text = String::new();
        for (name, info) in &types.structs {
            let fields: Vec<String> = info.fields.iter().map(|(_, ty)| ll(ty)).collect();
            writeln!(text, "%S.{} = type {{ {} }}", sym(name), fields.join(", ")).unwrap();
        }
        for (name, info) in &types.enums {
            writeln!(text, "%E.{} = type {{ i32, [{} x i64] }}", sym(name), types.payload_words(info)).unwrap();
        }
        let mut gen = Gen::new(types, "@nxd", false);
        let descriptors = gen.descriptors();
        text.push_str(&gen.globals);
        text.push_str(&descriptors);
        text.push_str(&drop_glue(types));
        text.push_str(&value_glue(types));

        let (mut pieces, mut by_name): (Vec<Piece>, HashMap<String, usize>) = (Vec::new(), HashMap::new());
        let mut lines = text.split_inclusive('\n').filter(|line| *line != "\n");
        while let Some(line) = lines.next() {
            let mut text = line.to_string();
            // A function goes on to the brace that closes it.
            if line.starts_with("define ") {
                for line in lines.by_ref() {
                    text.push_str(line);
                    if line == "}\n" {
                        break;
                    }
                }
            }
            // The first name in a piece is the one it defines.
            if let Some(name) = names(line).next() {
                by_name.insert(name.to_string(), pieces.len());
            }
            pieces.push(Piece { text, uses: Vec::new() });
        }
        for piece in &mut pieces {
            piece.uses = names(&piece.text).filter_map(|name| by_name.get(name).copied()).collect();
        }
        Glue { pieces, by_name }
    }

    /// The pieces that `module` uses, and those that they use, in the
    /// order in which they were made.
    fn used(&self, module: &str) -> String {
        let mut wanted = vec![false; self.pieces.len()];
        let mut todo: Vec<usize> = names(module).filter_map(|name| self.by_name.get(name).copied()).collect();
        while let Some(at) = todo.pop() {
            if !std::mem::replace(&mut wanted[at], true) {
                todo.extend(&self.pieces[at].uses);
            }
        }
        self.pieces.iter().zip(wanted).filter(|(_, wanted)| *wanted).map(|(piece, _)| piece.text.as_str()).collect()
    }
}

/// The names of globals and types in LLVM IR, with their `@` or `%`. The
/// ones of values inside a function are among them.
fn names(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices(['@', '%']).map(|(at, _)| {
        let rest = &text[at + 1..];
        let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '$' | '-'))).unwrap_or(rest.len());
        &text[at..at + 1 + end]
    })
}

/// True if a function with this result gets a place for a part.
fn part_slot(ret_mode: Mode, ret: &Ty) -> bool {
    ret_mode == Mode::Shared && matches!(ret, Ty::String | Ty::List(_))
}

/// The types and parameter list of a function, as LLVM writes them.
fn signature(f: &Function, named: bool) -> (String, String) {
    let params: Vec<String> = f.locals[..f.params]
        .iter()
        .enumerate()
        .map(|(i, local)| {
            // A by-reference parameter is a pointer to the caller's value.
            let ty = if local.by_ref { "ptr".to_string() } else { ll(&local.ty) };
            if named {
                format!("{ty} %arg{i}")
            } else {
                ty
            }
        })
        .collect();
    let mut params = params;
    // A function that returns a borrow returns an address. For a string
    // or a list it also gets the address of a place of the caller, where
    // it writes what it returns: that may be a part, which is made in
    // the function and ends with it.
    if part_slot(f.ret_mode, &f.ret) {
        params.push(if named { "ptr %part".to_string() } else { "ptr".to_string() });
    }
    let ret = match f.ret_mode {
        Mode::Own if f.ret.has_value() => ll(&f.ret),
        Mode::Own => "void".to_string(),
        _ => "ptr".to_string(),
    };
    (ret, params.join(", "))
}

/// The function that the C code written for the NEXUS function `f`
/// calls: it takes the address of each struct, and the address that
/// receives a struct result last.
fn struct_callback(f: &Function) -> String {
    let mut params: Vec<String> = Vec::new();
    let mut body = String::new();
    let mut args: Vec<String> = Vec::new();
    for (i, local) in f.locals[..f.params].iter().enumerate() {
        params.push(format!("{} %a{i}", c_param(&local.ty)));
        if matches!(local.ty, Ty::Struct(_)) {
            writeln!(body, "  %v{i} = load {}, ptr %a{i}", ll(&local.ty)).unwrap();
            args.push(format!("{} %v{i}", ll(&local.ty)));
        } else {
            args.push(format!("{} %a{i}", ll(&local.ty)));
        }
    }
    let (name, c) = (sym(&f.name), cshim::c_name(&f.name));
    let args = args.join(", ");
    match &f.ret {
        Ty::Struct(_) => {
            params.push("ptr %out".into());
            let ret = ll(&f.ret);
            let call = barred(&format!("  %r = call {ret} @nx.{name}({args})"));
            writeln!(body, "{call}  store {ret} %r, ptr %out\n  ret void").unwrap();
        }
        Ty::Unit => writeln!(body, "{}  ret void", barred(&format!("  call void @nx.{name}({args})"))).unwrap(),
        other => {
            let call = barred(&format!("  %r = call {} @nx.{name}({args})", ll(other)));
            writeln!(body, "{call}  ret {} %r", ll(other)).unwrap();
        }
    }
    format!("define {} @nxcbp_{c}({}){PERSONALITY} {{\n{body}}}\n\n", c_ret(&f.ret), params.join(", "))
}

/// What a function with a landing block is marked with: the routine of C
/// that goes through them.
const PERSONALITY: &str = " personality ptr @__gcc_personality_v0";

/// The call of a NEXUS function that a failure must not come out of,
/// since what called is C, or would be left with a value half destroyed:
/// the program ends if one does. The function around it is marked with
/// `PERSONALITY`.
fn barred(call: &str) -> String {
    let invoke = call.replacen("call ", "invoke ", 1);
    format!(
        "{invoke} to label %back unwind label %fatal\nfatal:\n  %landed = landingpad {{ ptr, i32 }} cleanup\n  \
         call void @nxrt_fatal()\n  unreachable\nback:\n"
    )
}

/// The type of a parameter of a C function, as LLVM writes it.
fn c_param(ty: &Ty) -> String {
    match ty {
        Ty::Bool => "i1 zeroext".into(),
        Ty::Struct(_) => "ptr".into(),
        other => ll(other),
    }
}

/// The type of the result of a C function, as LLVM writes it.
fn c_ret(ty: &Ty) -> String {
    match ty {
        Ty::Bool => "zeroext i1".into(),
        Ty::Unit | Ty::Struct(_) => "void".into(),
        other => ll(other),
    }
}

/// The result type, parameter list and arguments of the function that
/// C code calls in place of the NEXUS function `f`.
fn callback_signature(f: &Function) -> (String, String, String) {
    let params: Vec<String> = f.locals[..f.params].iter().enumerate().map(|(i, local)| format!("{} %a{i}", c_param(&local.ty))).collect();
    let args: Vec<String> = f.locals[..f.params].iter().enumerate().map(|(i, local)| format!("{} %a{i}", ll(&local.ty))).collect();
    (c_ret(&f.ret), params.join(", "), args.join(", "))
}

/// One LLVM module with the functions `own`. `foreign` are functions of
/// other modules that these call; `external` makes the functions visible
/// to other modules. Only the module with an `entry` has `main`.
fn emit(types: &Types, glue: &Glue, entry: Option<Entry>, files: &[String], own: &[&Function], foreign: &[&Function], external: bool) -> String {
    let mut gen = Gen::new(types, "@nxs", external);

    let mut functions = String::new();
    for function in foreign {
        let (ret, params) = signature(function, false);
        writeln!(functions, "declare {ret} @nx.{}({params})", sym(&function.name)).unwrap();
        if types.callbacks.contains(&function.name) && !cshim::struct_callback(types, &function.name) {
            let (ret, params, _) = callback_signature(function);
            writeln!(functions, "declare {ret} @nxcb.{}({params})", sym(&function.name)).unwrap();
        }
    }
    for function in own {
        functions.push_str(&gen.function(function));
        if types.callbacks.contains(&function.name) && cshim::struct_callback(types, &function.name) {
            // With a struct, C code calls a function written in C,
            // which calls this one with the addresses of the structs.
            functions.push_str(&struct_callback(function));
        } else if types.callbacks.contains(&function.name) {
            // What C code calls: the same function, with its values
            // passed the way C passes them.
            let (ret, params, args) = callback_signature(function);
            let name = sym(&function.name);
            let (plain_ret, _) = signature(function, false);
            if function.ret.has_value() {
                let call = barred(&format!("  %r = call {plain_ret} @nx.{name}({args})"));
                writeln!(functions, "define {ret} @nxcb.{name}({params}){PERSONALITY} {{\n{call}  ret {plain_ret} %r\n}}\n").unwrap();
            } else {
                let call = barred(&format!("  call void @nx.{name}({args})"));
                writeln!(functions, "define void @nxcb.{name}({params}){PERSONALITY} {{\n{call}  ret void\n}}\n").unwrap();
            }
        }
    }

    let mut out = String::from("; Generated by the NEXUS bootstrap compiler.\n\n%String = type { ptr, i64, i64 }\n%List = type { ptr, i64, i64 }\n%Arena = type { ptr, i32, i32, i32, i32 }\n");
    // The glue goes here once it is known what of it is used: a type is
    // defined before the first use of its size.
    let head = out.len();
    // The file names, for run-time errors, are in the module with `main`.
    let names: Vec<String> = match entry {
        Some(_) => files.iter().map(|file| format!("ptr {}", gen.cstr(file))).collect(),
        None => Vec::new(),
    };
    out.push_str(&gen.globals);
    if entry.is_some() {
        writeln!(out, "@nxrt_files = constant [{} x ptr] [{}]", names.len(), names.join(", ")).unwrap();
    }
    out.push_str(RUNTIME);
    out.push_str(&inline_runtime());
    // The functions written in C, once for each C name. A struct is
    // passed to the C function that the compiler writes by its address,
    // and a struct result is written to an address given last.
    let mut declared = std::collections::HashSet::new();
    for (key, decl) in &types.externs {
        let target = cshim::target(types, key, decl);
        // `printf` is declared above, for `print`.
        if target == "printf" || !declared.insert(target.clone()) {
            continue;
        }
        let sig = &types.fns[key];
        // A function with `...` that is called directly is declared
        // with the parameters it always has.
        let direct = decl.variadic && !types.wrapped(decl);
        let count = if direct { decl.params.len() } else { sig.params.len() };
        let mut params: Vec<String> = sig.params.iter().take(count).map(c_param).collect();
        if direct {
            params.push("...".into());
        }
        if matches!(sig.ret, Ty::Struct(_)) {
            params.push("ptr".into());
        }
        writeln!(out, "declare {} @{target}({})", c_ret(&sig.ret), params.join(", ")).unwrap();
    }
    // A function that is called through another still has an address.
    for decl in types.externs.values() {
        if decl.expr.is_none() && declared.insert(decl.symbol.clone()) && decl.symbol != "printf" {
            writeln!(out, "declare void @{}()", decl.symbol).unwrap();
        }
    }
    // The C functions that C code calls for a NEXUS function with a struct.
    for name in types.callbacks.iter().filter(|name| cshim::struct_callback(types, name)) {
        writeln!(out, "declare void @nxcb_{}()", cshim::c_name(name)).unwrap();
    }
    for name in RUNTIME_FNS {
        let sig = &types.fns[name];
        let mut params: Vec<String> = Vec::new();
        if sig.ret == Ty::String {
            params.push("ptr".into());
        }
        for (ty, mode) in sig.params.iter().zip(&sig.modes) {
            params.push(if *mode == Mode::Own { ll(ty) } else { "ptr".into() });
        }
        if takes_line(name) {
            params.push("i32".into());
        }
        writeln!(out, "declare {} @nxrt_{name}({})", runtime_ret(&sig.ret).unwrap_or("void".into()), params.join(", ")).unwrap();
    }
    out.push('\n');
    out.push_str(&functions);
    out.extend(gen.trampolines.values().map(String::as_str));
    out.insert_str(head, &glue.used(&out));

    let Some(entry) = entry else { return out };
    match entry {
        Entry::Program if types.fns["main"].ret == Ty::I32 => out.push_str(
            "define i32 @main() {\n  %result = call i32 @nx.main()\n  %code = call i32 @nxrt_finish(i32 %result)\n  ret i32 %code\n}\n",
        ),
        Entry::Program => out.push_str(
            "define i32 @main() {\n  call void @nx.main()\n  %code = call i32 @nxrt_finish(i32 0)\n  ret i32 %code\n}\n",
        ),
        Entry::Tests(names) => {
            out.push_str(
                "declare i32 @atoi(ptr)\n\ndefine i32 @main(i32 %argc, ptr %argv) {\n  %has = icmp sgt i32 %argc, 1\n  br i1 %has, label %pick, label %bad\nbad:\n  ret i32 2\npick:\n  %slot = getelementptr inbounds ptr, ptr %argv, i64 1\n  %text = load ptr, ptr %slot\n  %index = call i32 @atoi(ptr %text)\n  switch i32 %index, label %bad [",
            );
            for i in 0..names.len() {
                write!(out, " i32 {i}, label %test{i}").unwrap();
            }
            out.push_str(" ]\n");
            for (i, name) in names.iter().enumerate() {
                writeln!(out, "test{i}:\n  call void @nx.{name}()\n  %code{i} = call i32 @nxrt_finish(i32 0)\n  ret i32 %code{i}").unwrap();
            }
            out.push_str("}\n");
        }
    }
    out
}

const RUNTIME: &str = r#"
declare i32 @printf(ptr, ...)
declare { i32, i1 } @llvm.sadd.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.ssub.with.overflow.i32(i32, i32)
declare { i32, i1 } @llvm.smul.with.overflow.i32(i32, i32)
declare { i64, i1 } @llvm.sadd.with.overflow.i64(i64, i64)
declare { i64, i1 } @llvm.ssub.with.overflow.i64(i64, i64)
declare { i64, i1 } @llvm.smul.with.overflow.i64(i64, i64)
declare i32 @llvm.fptosi.sat.i32.f64(double)
declare i64 @llvm.fptosi.sat.i64.f64(double)
declare void @nxrt_panic(ptr, i32) noreturn cold
declare void @nxrt_fatal() noreturn cold
declare zeroext i1 @nxrt_attempt(ptr, ptr, ptr)
declare i32 @__gcc_personality_v0(...)
declare void @llvm.memcpy.p0.p0.i64(ptr, ptr, i64, i1)
declare i32 @nxrt_finish(i32)
declare void @nxrt_string_drop(ptr)
declare void @nxrt_string_print(ptr)
declare void @nxrt_string_push_bytes(ptr, ptr, i64)
declare void @nxrt_list_new(ptr)
declare void @nxrt_list_push(ptr, ptr, i64)
declare void @nxrt_list_pop(ptr, ptr, i64, i32)
declare i32 @nxrt_list_len(ptr)
declare ptr @nxrt_list_at(ptr, i32, i64, i32)
declare void @nxrt_list_swap(ptr, i32, i32, i64, i32)
declare void @nxrt_list_free(ptr)
declare void @nxrt_list_remove(ptr, ptr, i32, i64, i32)
declare void @nxrt_arena_new(ptr)
declare ptr @nxrt_shared_new(ptr, i64)
declare ptr @nxrt_bound_new(ptr, i64, ptr, ptr, i64)
declare void @nxrt_bound_drop(ptr)
declare ptr @nxrt_bound_share(ptr)
declare void @nxrt_shared_release(ptr, ptr)
declare void @nxrt_shared_unique(ptr, ptr, ptr)
declare i64 @nxrt_arena_add(ptr, ptr, i64)
declare void @nxrt_arena_remove(ptr, ptr, i64, i64, i32)
declare zeroext i1 @nxrt_arena_has(ptr, i64, i64)
declare i32 @nxrt_arena_len(ptr)
declare void @nxrt_arena_handles(ptr, ptr, i64)
declare ptr @nxrt_arena_at(ptr, i64, i64, i32)
declare void @nxrt_arena_free(ptr, i64, ptr)
declare i32 @nxrt_compare(ptr, ptr, ptr)
declare void @nxrt_clone(ptr, ptr, ptr)
declare void @nxrt_to_string(ptr, ptr, ptr)
declare zeroext i1 @nxrt_str_eq(ptr, ptr)
declare i64 @nxrt_str_hash(ptr)
declare i64 @nxrt_string_hash(ptr)
declare zeroext i1 @nxrt_string_to_float(ptr, ptr)
declare zeroext i1 @nxrt_string_to_int(ptr, ptr)
"#;

/// The operations that a program does most often, written in LLVM IR so
/// that clang puts them into the code that uses them: reaching an element
/// of a list, a value of an arena or a byte of a string, and the common
/// case of adding to a list or a string. Each does the same checks as the
/// function of the C runtime with the same name, and calls that function
/// for the rare case, such as a buffer that has to grow.
fn inline_runtime() -> String {
    let mut out = String::new();
    let mut message = |name: &str, text: &str| {
        writeln!(out, "@nxin.{name} = private unnamed_addr constant [{} x i8] c\"{text}\\00\"", text.len() + 1).unwrap();
    };
    message("list", "list index out of range");
    message("pop", "pop from an empty list");
    message("string", "string index out of range");
    message("handle", "the value of this handle is not in the arena");
    out.push_str(INLINE);
    // Once more for values that hold no list, string, or arena: a copy of
    // one never writes to a length, which the optimizer is told.
    for name in PLAIN_FNS {
        let begin = INLINE.find(&format!("@nxin_{name}(")).expect("it is in `INLINE`");
        let start = INLINE[..begin].rfind("define").expect("it is defined");
        let end = begin + INLINE[begin..].find("\n}\n").expect("it ends") + 3;
        for line in INLINE[start..end].lines() {
            let line = line.replace(&format!("@nxin_{name}("), &format!("@nxin_{name}_plain("));
            let mark = if line.contains("@llvm.memcpy") { ", !tbaa !1000004" } else { "" };
            writeln!(out, "{line}{mark}").unwrap();
        }
    }
    out
}

/// Functions of `INLINE` that copy a value and have a version for plain ones.
const PLAIN_FNS: [&str; 4] = ["list_push", "list_pop", "arena_add", "arena_remove"];

/// What the name of one of them ends with for values of this type.
fn plain(types: &Types, ty: &Ty) -> &'static str {
    if types.needs_drop(ty) { "" } else { "_plain" }
}

const INLINE: &str = r#"
define internal ptr @nxin_list_at(ptr %list, i32 %index, i64 %size, i32 %line) alwaysinline {
entry:
  %lenp = getelementptr inbounds %List, ptr %list, i32 0, i32 1
  %len = load i64, ptr %lenp, !tbaa !1000003, !range !1000007
  %short = trunc i64 %len to i32
  %ok = icmp ult i32 %index, %short
  br i1 %ok, label %in, label %out
in:
  %wide = zext i32 %index to i64
  %data = load ptr, ptr %list, !tbaa !1000003
  %offset = mul i64 %wide, %size
  %at = getelementptr inbounds i8, ptr %data, i64 %offset
  ret ptr %at
out:
  call void @nxrt_panic(ptr @nxin.list, i32 %line)
  unreachable
}

define internal i32 @nxin_list_len(ptr %list) alwaysinline {
  %lenp = getelementptr inbounds %List, ptr %list, i32 0, i32 1
  %len = load i64, ptr %lenp, !tbaa !1000003, !range !1000007
  %short = trunc i64 %len to i32
  ret i32 %short
}

; Adds a value to a list. The runtime, which makes a list larger, gets the
; address of a copy in `spare`: with that of the value itself, the value would
; have to be in memory on the way through `in` too, and not only in registers.
; The caller has the room for it. An `alloca` here would move the stack
; pointer in a build without optimization, for which `size` is no constant:
; programs that caught a failure then crashed on macOS.
define internal void @nxin_list_push(ptr %list, ptr %value, ptr %spare, i64 %size) alwaysinline {
entry:
  %lenp = getelementptr inbounds %List, ptr %list, i32 0, i32 1
  %len = load i64, ptr %lenp, !tbaa !1000003, !range !1000007
  %capp = getelementptr inbounds %List, ptr %list, i32 0, i32 2
  %cap = load i64, ptr %capp, !tbaa !1000003
  %room = icmp slt i64 %len, %cap
  br i1 %room, label %in, label %grow
in:
  %data = load ptr, ptr %list, !tbaa !1000003
  %offset = mul i64 %len, %size
  %at = getelementptr inbounds i8, ptr %data, i64 %offset
  call void @llvm.memcpy.p0.p0.i64(ptr %at, ptr %value, i64 %size, i1 false)
  %next = add i64 %len, 1
  store i64 %next, ptr %lenp, !tbaa !1000003
  ret void
grow:
  call void @llvm.memcpy.p0.p0.i64(ptr %spare, ptr %value, i64 %size, i1 false)
  call void @nxrt_list_push(ptr %list, ptr %spare, i64 %size)
  ret void
}

define internal void @nxin_list_pop(ptr %list, ptr %result, i64 %size, i32 %line) alwaysinline {
entry:
  %lenp = getelementptr inbounds %List, ptr %list, i32 0, i32 1
  %len = load i64, ptr %lenp, !tbaa !1000003, !range !1000007
  %empty = icmp eq i64 %len, 0
  br i1 %empty, label %out, label %in
in:
  %next = sub i64 %len, 1
  store i64 %next, ptr %lenp, !tbaa !1000003
  %data = load ptr, ptr %list, !tbaa !1000003
  %offset = mul i64 %next, %size
  %at = getelementptr inbounds i8, ptr %data, i64 %offset
  call void @llvm.memcpy.p0.p0.i64(ptr %result, ptr %at, i64 %size, i1 false)
  ret void
out:
  call void @nxrt_panic(ptr @nxin.pop, i32 %line)
  unreachable
}

define internal i32 @nxin_string_len(ptr %s) alwaysinline {
  %lenp = getelementptr inbounds %String, ptr %s, i32 0, i32 1
  %len = load i64, ptr %lenp, !tbaa !1000003, !range !1000007
  %short = trunc i64 %len to i32
  ret i32 %short
}

define internal i32 @nxin_string_byte(ptr %s, i32 %index, i32 %line) alwaysinline {
entry:
  %lenp = getelementptr inbounds %String, ptr %s, i32 0, i32 1
  %len = load i64, ptr %lenp, !tbaa !1000003, !range !1000007
  %short = trunc i64 %len to i32
  %ok = icmp ult i32 %index, %short
  br i1 %ok, label %in, label %out
in:
  %wide = zext i32 %index to i64
  %data = load ptr, ptr %s, !tbaa !1000003
  %at = getelementptr inbounds i8, ptr %data, i64 %wide
  %byte = load i8, ptr %at
  %value = zext i8 %byte to i32
  ret i32 %value
out:
  call void @nxrt_panic(ptr @nxin.string, i32 %line)
  unreachable
}

define internal void @nxin_string_push(ptr %s, i32 %byte, i32 %line) alwaysinline {
entry:
  %small = icmp ult i32 %byte, 256
  %lenp = getelementptr inbounds %String, ptr %s, i32 0, i32 1
  %len = load i64, ptr %lenp, !tbaa !1000003, !range !1000007
  %capp = getelementptr inbounds %String, ptr %s, i32 0, i32 2
  %cap = load i64, ptr %capp, !tbaa !1000003
  %room = icmp slt i64 %len, %cap
  %fast = and i1 %small, %room
  br i1 %fast, label %in, label %slow
in:
  %data = load ptr, ptr %s, !tbaa !1000003
  %at = getelementptr inbounds i8, ptr %data, i64 %len
  %narrow = trunc i32 %byte to i8
  store i8 %narrow, ptr %at
  %next = add i64 %len, 1
  store i64 %next, ptr %lenp, !tbaa !1000003
  ; The 0 byte after the text, which every change of a string keeps
  ; there; the block has one byte more than its capacity for it.
  %after = getelementptr inbounds i8, ptr %data, i64 %next
  store i8 0, ptr %after
  ret void
slow:
  call void @nxrt_string_push(ptr %s, i32 %byte, i32 %line)
  ret void
}

; Adds text whose length the compiler knows. The copy has a constant
; length once this is in place, so that a short one is a few moves.
define internal void @nxin_string_push_text(ptr %s, ptr %text, i64 %count) alwaysinline {
entry:
  %lenp = getelementptr inbounds %String, ptr %s, i32 0, i32 1
  %len = load i64, ptr %lenp, !tbaa !1000003, !range !1000007
  %capp = getelementptr inbounds %String, ptr %s, i32 0, i32 2
  %cap = load i64, ptr %capp, !tbaa !1000003
  %next = add i64 %len, %count
  %room = icmp sle i64 %next, %cap
  br i1 %room, label %in, label %slow
in:
  %data = load ptr, ptr %s, !tbaa !1000003
  %at = getelementptr inbounds i8, ptr %data, i64 %len
  call void @llvm.memcpy.p0.p0.i64(ptr %at, ptr %text, i64 %count, i1 false)
  store i64 %next, ptr %lenp, !tbaa !1000003
  %after = getelementptr inbounds i8, ptr %data, i64 %next
  store i8 0, ptr %after
  ret void
slow:
  call void @nxrt_string_push_bytes(ptr %s, ptr %text, i64 %count)
  ret void
}

; The value of a handle, or null if it is not in the arena. A slot is a
; generation and a link, 4 bytes each, and then the value.
define internal ptr @nxin_arena_slot(ptr %arena, i64 %handle, i64 %size) alwaysinline {
entry:
  %index = trunc i64 %handle to i32
  %high = lshr i64 %handle, 32
  %generation = trunc i64 %high to i32
  %lenp = getelementptr inbounds %Arena, ptr %arena, i32 0, i32 1
  %len = load i32, ptr %lenp, !tbaa !1000003, !range !1000008
  %inside = icmp ult i32 %index, %len
  br i1 %inside, label %look, label %none
look:
  %data = load ptr, ptr %arena, !tbaa !1000003
  %padded = add i64 %size, 15
  %stride = and i64 %padded, -8
  %wide = zext i32 %index to i64
  %offset = mul i64 %wide, %stride
  %slot = getelementptr inbounds i8, ptr %data, i64 %offset
  %found = load i32, ptr %slot, !tbaa !1000006
  %linkp = getelementptr inbounds i8, ptr %slot, i64 4
  %link = load i32, ptr %linkp, !tbaa !1000006
  %same = icmp eq i32 %found, %generation
  %full = icmp eq i32 %link, -2
  %ok = and i1 %same, %full
  %value = getelementptr inbounds i8, ptr %slot, i64 8
  %result = select i1 %ok, ptr %value, ptr null
  ret ptr %result
none:
  ret ptr null
}

define internal ptr @nxin_arena_at(ptr %arena, i64 %handle, i64 %size, i32 %line) alwaysinline {
entry:
  %value = call ptr @nxin_arena_slot(ptr %arena, i64 %handle, i64 %size)
  %missing = icmp eq ptr %value, null
  br i1 %missing, label %out, label %in
in:
  ret ptr %value
out:
  call void @nxrt_panic(ptr @nxin.handle, i32 %line)
  unreachable
}

define internal zeroext i1 @nxin_arena_has(ptr %arena, i64 %handle, i64 %size) alwaysinline {
  %value = call ptr @nxin_arena_slot(ptr %arena, i64 %handle, i64 %size)
  %present = icmp ne ptr %value, null
  ret i1 %present
}

define internal i64 @nxin_arena_add(ptr %arena, ptr %value, ptr %spare, i64 %size) alwaysinline {
entry:
  %freep = getelementptr inbounds %Arena, ptr %arena, i32 0, i32 3
  %free = load i32, ptr %freep, !tbaa !1000003
  %lenp = getelementptr inbounds %Arena, ptr %arena, i32 0, i32 1
  %len = load i32, ptr %lenp, !tbaa !1000003, !range !1000008
  %capp = getelementptr inbounds %Arena, ptr %arena, i32 0, i32 2
  %cap = load i32, ptr %capp, !tbaa !1000003
  %countp = getelementptr inbounds %Arena, ptr %arena, i32 0, i32 4
  %padded = add i64 %size, 15
  %stride = and i64 %padded, -8
  %nofree = icmp slt i32 %free, 0
  br i1 %nofree, label %end, label %again
end:
  %room = icmp slt i32 %len, %cap
  br i1 %room, label %in, label %slow
in:
  ; A slot that was never used, at the end: generation 1, marked full.
  %data = load ptr, ptr %arena, !tbaa !1000003
  %wide = zext i32 %len to i64
  %offset = mul i64 %wide, %stride
  %slot = getelementptr inbounds i8, ptr %data, i64 %offset
  store i32 1, ptr %slot, !tbaa !1000006
  %linkp = getelementptr inbounds i8, ptr %slot, i64 4
  store i32 -2, ptr %linkp, !tbaa !1000006
  %at = getelementptr inbounds i8, ptr %slot, i64 8
  call void @llvm.memcpy.p0.p0.i64(ptr %at, ptr %value, i64 %size, i1 false)
  %next = add i32 %len, 1
  store i32 %next, ptr %lenp, !tbaa !1000003
  %count = load i32, ptr %countp, !tbaa !1000003, !range !1000008
  %more = add i32 %count, 1
  store i32 %more, ptr %countp, !tbaa !1000003
  %handle = or i64 %wide, 4294967296
  ret i64 %handle
again:
  ; The first slot of the list of free ones: it keeps the generation
  ; that it was given when its value was removed.
  %adata = load ptr, ptr %arena, !tbaa !1000003
  %awide = zext i32 %free to i64
  %aoffset = mul i64 %awide, %stride
  %aslot = getelementptr inbounds i8, ptr %adata, i64 %aoffset
  %ageneration = load i32, ptr %aslot, !tbaa !1000006
  %alinkp = getelementptr inbounds i8, ptr %aslot, i64 4
  %afollowing = load i32, ptr %alinkp, !tbaa !1000006
  store i32 %afollowing, ptr %freep, !tbaa !1000003
  store i32 -2, ptr %alinkp, !tbaa !1000006
  %aat = getelementptr inbounds i8, ptr %aslot, i64 8
  call void @llvm.memcpy.p0.p0.i64(ptr %aat, ptr %value, i64 %size, i1 false)
  %acount = load i32, ptr %countp, !tbaa !1000003, !range !1000008
  %amore = add i32 %acount, 1
  store i32 %amore, ptr %countp, !tbaa !1000003
  %ahigh = zext i32 %ageneration to i64
  %ashifted = shl i64 %ahigh, 32
  %ahandle = or i64 %ashifted, %awide
  ret i64 %ahandle
slow:
  ; No room: the runtime makes the arena larger.
  call void @llvm.memcpy.p0.p0.i64(ptr %spare, ptr %value, i64 %size, i1 false)
  %result = call i64 @nxrt_arena_add(ptr %arena, ptr %spare, i64 %size)
  ret i64 %result
}

; Takes the value of a handle out of an arena, into `out`. The slot gets
; the next generation, so that the handle names nothing from now on, and
; becomes the first of the list of free slots.
define internal void @nxin_arena_remove(ptr %arena, ptr %out, i64 %handle, i64 %size, i32 %line) alwaysinline {
entry:
  %value = call ptr @nxin_arena_at(ptr %arena, i64 %handle, i64 %size, i32 %line)
  call void @llvm.memcpy.p0.p0.i64(ptr %out, ptr %value, i64 %size, i1 false)
  %slot = getelementptr inbounds i8, ptr %value, i64 -8
  %generation = load i32, ptr %slot, !tbaa !1000006
  %later = add i32 %generation, 1
  store i32 %later, ptr %slot, !tbaa !1000006
  %freep = getelementptr inbounds %Arena, ptr %arena, i32 0, i32 3
  %free = load i32, ptr %freep, !tbaa !1000003
  %linkp = getelementptr inbounds i8, ptr %value, i64 -4
  store i32 %free, ptr %linkp, !tbaa !1000006
  %index = trunc i64 %handle to i32
  store i32 %index, ptr %freep, !tbaa !1000003
  %countp = getelementptr inbounds %Arena, ptr %arena, i32 0, i32 4
  %count = load i32, ptr %countp, !tbaa !1000003, !range !1000008
  %fewer = add i32 %count, -1
  store i32 %fewer, ptr %countp, !tbaa !1000003
  ret void
}

define internal i32 @nxin_arena_len(ptr %arena) alwaysinline {
  %countp = getelementptr inbounds %Arena, ptr %arena, i32 0, i32 4
  %count = load i32, ptr %countp, !tbaa !1000003, !range !1000008
  ret i32 %count
}


; What the optimizer may assume about memory. The words of a list, a
; string, or an arena (address, length, capacity) and the two words in
; front of each value of an arena are read and written only by the
; functions above and by the runtime; a number, a truth value, or a
; handle that the program reads or writes through a place is never one
; of those words. So after the program writes such a value, the length
; of a list or the generation of a slot that was read before is still
; good, and a second check of the same index or handle can go. An
; access without a mark, such as a copy of a whole value, may be either.
; The numbers are far from those of the C code that is added to a module.
!1000000 = !{!"NEXUS"}
!1000001 = !{!"header", !1000000, i64 0}
!1000002 = !{!"value", !1000000, i64 0}
!1000003 = !{!1000001, !1000001, i64 0}
!1000004 = !{!1000002, !1000002, i64 0}
; The two words in front of a value of an arena, which are not those of the
; arena itself: a slot that is given back does not move the arena.
!1000005 = !{!"slot", !1000000, i64 0}
!1000006 = !{!1000005, !1000005, i64 0}
; A length is from 0 to 2147483647: the runtime ends a program that goes
; over it (`MOST` in `runtime.c`). With this, a comparison with the length
; that the program does before an index takes the place of the check of the
; index, and an index that was checked can be counted up without another
; check. A capacity can be below 0, which marks a part of a string.
!1000007 = !{i64 0, i64 2147483648}
!1000008 = !{i32 0, i32 -2147483648}
; A branch that is hardly ever taken.
!1000009 = !{!"branch_weights", i32 1, i32 2000}
"#;

/// Functions of `RUNTIME_FNS` that have a version in `INLINE`.
const INLINED_FNS: [&str; 3] = ["string_len", "string_byte", "string_push"];

/// Built-in functions implemented by the C runtime as `nxrt_<name>`. A
/// `String` result is written through an extra first pointer argument.
const RUNTIME_FNS: [&str; 34] = [
    "str_len",
    "str_byte",
    "string_new",
    "string_from",
    "string_clone",
    "string_len",
    "string_byte",
    "string_is_char_start",
    "string_eq",
    "string_push",
    "string_push_str",
    "string_append",
    "string_slice",
    "string_push_int",
    "string_push_float",
    "ptr_null",
    "ptr_is_null",
    "string_ptr",
    "string_spare",
    "string_added",
    "string_from_ptr",
    "string_from_bytes",
    "string_cstr",
    "ptr_offset",
    "ptr_read_i8",
    "ptr_read_u8",
    "ptr_read_i16",
    "ptr_read_u16",
    "ptr_read_u32",
    "ptr_read_f32",
    "ptr_write_i8",
    "ptr_write_i16",
    "ptr_write_u32",
    "ptr_write_f32",
];

/// Runtime functions that can trap take the source line as a last argument.
fn takes_line(name: &str) -> bool {
    matches!(name, "str_byte" | "string_byte" | "string_is_char_start" | "string_push" | "string_slice" | "string_spare" | "string_added" | "string_from_ptr" | "string_from_bytes" | "string_cstr")
}

/// LLVM return type of a runtime function, or `None` if it returns nothing
/// directly.
fn runtime_ret(ret: &Ty) -> Option<String> {
    match ret {
        Ty::String | Ty::Unit => None,
        Ty::Bool => Some("zeroext i1".into()),
        other => Some(ll(other)),
    }
}

/// Turns the name of an instance of a generic declaration, such as
/// `Pair<i32, String>`, into a name that LLVM accepts.
fn sym(name: &str) -> String {
    // The type of a function value, as in `List<fn(&i32) -> bool>`.
    let name = name.replace(" -> ", "$T").replace("&mut ", "$M").replace('&', "$B").replace('(', "$P").replace(')', "$Q");
    name.replace('<', "$L").replace('>', "$R").replace(", ", "$C")
}

/// Name of the function that destroys a value of the given type.
fn drop_fn(types: &Types, ty: &Ty) -> String {
    match ty {
        Ty::String => "@nxrt_string_drop".into(),
        Ty::List(element) if types.needs_drop(element) => format!("@nxdrop.L.{}", sym(&element.to_string())),
        Ty::List(_) => "@nxrt_list_free".into(),
        Ty::Arena(element) => format!("@nxdrop.A.{}", sym(&element.to_string())),
        Ty::Shared(element) => format!("@nxdrop.R.{}", sym(&element.to_string())),
        Ty::Bound(_) => "@nxrt_bound_drop".into(),
        Ty::Struct(name) => format!("@nxdrop.S.{}", sym(name)),
        Ty::Enum(name) => format!("@nxdrop.E.{}", sym(name)),
        other => unreachable!("`{other}` owns nothing"),
    }
}

/// Size of a value in bytes, as LLVM lays it out.
fn size_of(ty: &Ty) -> String {
    format!("ptrtoint (ptr getelementptr ({}, ptr null, i32 1) to i64)", ll(ty))
}

/// The built-in list function that `name` is an instance of, if any.
fn list_fn(name: &str) -> Option<&str> {
    name.split_once('<').map(|(base, _)| base).filter(|base| LIST_FNS.contains(base))
}

/// The built-in arena function that `name` is an instance of, if any.
fn arena_fn(name: &str) -> Option<&str> {
    name.split_once('<').map(|(base, _)| base).filter(|base| ARENA_FNS.contains(base))
}

/// The built-in function on values of any type that `name` is an
/// instance of, if any.
fn value_fn(name: &str) -> Option<&str> {
    name.split_once('<').map(|(base, _)| base).filter(|base| VALUE_FNS.contains(base))
}

/// True for a type whose comparison and hash are functions of their own.
fn has_value_glue(ty: &Ty) -> bool {
    matches!(ty, Ty::List(_) | Ty::Arena(_) | Ty::Shared(_) | Ty::Struct(_) | Ty::Enum(_))
}

/// Appends code that compares the values at `a` and `b`, and returns the
/// name of the `i1` result. `id` keeps the names it defines apart.
fn eq_code(ty: &Ty, a: &str, b: &str, id: &str, out: &mut String) -> String {
    let result = format!("%{id}.eq");
    match ty {
        Ty::String => writeln!(out, "  {result} = call zeroext i1 @nxrt_string_eq(ptr {a}, ptr {b})").unwrap(),
        ty if has_value_glue(ty) => {
            writeln!(out, "  {result} = call i1 @nxeq.{}(ptr {a}, ptr {b})", sym(&ty.to_string())).unwrap()
        }
        _ => {
            let ll = ll(ty);
            writeln!(out, "  %{id}.a = load {ll}, ptr {a}\n  %{id}.b = load {ll}, ptr {b}").unwrap();
            match ty {
                Ty::F64 => writeln!(out, "  {result} = fcmp oeq double %{id}.a, %{id}.b").unwrap(),
                Ty::Str => writeln!(out, "  {result} = call zeroext i1 @nxrt_str_eq(ptr %{id}.a, ptr %{id}.b)").unwrap(),
                _ => writeln!(out, "  {result} = icmp eq {ll} %{id}.a, %{id}.b").unwrap(),
            }
        }
    }
    result
}

/// Appends code that hashes the value at `p`, and returns the name of the
/// `i64` result.
fn hash_code(ty: &Ty, p: &str, id: &str, out: &mut String) -> String {
    let result = format!("%{id}.hash");
    match ty {
        Ty::String => writeln!(out, "  {result} = call i64 @nxrt_string_hash(ptr {p})").unwrap(),
        ty if has_value_glue(ty) => writeln!(out, "  {result} = call i64 @nxhash.{}(ptr {p})", sym(&ty.to_string())).unwrap(),
        _ => {
            writeln!(out, "  %{id}.v = load {}, ptr {p}", ll(ty)).unwrap();
            match ty {
                Ty::I32 => writeln!(out, "  {result} = sext i32 %{id}.v to i64").unwrap(),
                Ty::Bool => writeln!(out, "  {result} = zext i1 %{id}.v to i64").unwrap(),
                // Adding zero turns -0.0 into 0.0, which it is equal to.
                Ty::F64 => writeln!(
                    out,
                    "  %{id}.z = fadd double %{id}.v, 0.0\n  {result} = bitcast double %{id}.z to i64"
                )
                .unwrap(),
                Ty::Str => writeln!(out, "  {result} = call i64 @nxrt_str_hash(ptr %{id}.v)").unwrap(),
                Ty::Ptr | Ty::Fn(..) | Ty::Bound(_) => writeln!(out, "  {result} = ptrtoint ptr %{id}.v to i64").unwrap(),
                _ => writeln!(out, "  {result} = add i64 %{id}.v, 0").unwrap(),
            }
        }
    }
    result
}

/// Appends code that mixes `part` into the hash `h`; returns the new hash.
fn mix(h: &str, part: &str, id: &str, out: &mut String) -> String {
    writeln!(out, "  %{id}.x = xor i64 {h}, {part}\n  %{id}.m = mul i64 %{id}.x, 1099511628211").unwrap();
    format!("%{id}.m")
}

const HASH_SEED: &str = "-3750763034362895579";

/// Comparison and hash functions for every struct, enum and list type.
/// LLVM removes the ones that the program does not use.
fn value_glue(types: &Types) -> String {
    let mut out = String::new();
    // Shared values are compared and hashed as the values they hold.
    for element in types.shareds.values() {
        let name = sym(&Ty::Shared(Box::new(element.clone())).to_string());
        writeln!(out, "define internal i1 @nxeq.{name}(ptr %a, ptr %b) {{").unwrap();
        out.push_str("  %pa = load ptr, ptr %a\n  %pb = load ptr, ptr %b\n");
        out.push_str("  %va = getelementptr inbounds i8, ptr %pa, i64 8\n  %vb = getelementptr inbounds i8, ptr %pb, i64 8\n");
        let equal = eq_code(element, "%va", "%vb", "e", &mut out);
        writeln!(out, "  ret i1 {equal}\n}}\n").unwrap();
        writeln!(out, "define internal i64 @nxhash.{name}(ptr %p) {{").unwrap();
        out.push_str("  %block = load ptr, ptr %p\n  %value = getelementptr inbounds i8, ptr %block, i64 8\n");
        let hash = hash_code(element, "%value", "e", &mut out);
        writeln!(out, "  ret i64 {hash}\n}}\n").unwrap();
    }
    // Two arenas are equal if `compare` finds no difference. Equal arenas
    // hold the same number of values, which is their hash.
    for element in types.arenas.values() {
        let name = sym(&Ty::Arena(Box::new(element.clone())).to_string());
        writeln!(out, "define internal i1 @nxeq.{name}(ptr %a, ptr %b) {{").unwrap();
        writeln!(out, "  %order = call i32 @nxrt_compare(ptr @nxty.{name}, ptr %a, ptr %b)").unwrap();
        out.push_str("  %same = icmp eq i32 %order, 0\n  ret i1 %same\n}\n\n");
        writeln!(out, "define internal i64 @nxhash.{name}(ptr %p) {{").unwrap();
        out.push_str("  %count = call i32 @nxrt_arena_len(ptr %p)\n  %wide = sext i32 %count to i64\n  ret i64 %wide\n}\n\n");
    }
    for element in types.lists.values() {
        let name = sym(&Ty::List(Box::new(element.clone())).to_string());
        let ll = ll(element);
        writeln!(out, "define internal i1 @nxeq.{name}(ptr %a, ptr %b) {{\nentry:").unwrap();
        out.push_str("  %da = load ptr, ptr %a\n  %db = load ptr, ptr %b\n");
        out.push_str("  %lap = getelementptr inbounds %List, ptr %a, i32 0, i32 1\n  %la = load i64, ptr %lap\n");
        out.push_str("  %lbp = getelementptr inbounds %List, ptr %b, i32 0, i32 1\n  %lb = load i64, ptr %lbp\n");
        out.push_str("  %same = icmp eq i64 %la, %lb\n  br i1 %same, label %head, label %no\nhead:\n");
        out.push_str("  %i = phi i64 [ 0, %entry ], [ %next, %cont ]\n");
        out.push_str("  %more = icmp slt i64 %i, %la\n  br i1 %more, label %body, label %yes\nbody:\n");
        writeln!(out, "  %ea = getelementptr inbounds {ll}, ptr %da, i64 %i").unwrap();
        writeln!(out, "  %eb = getelementptr inbounds {ll}, ptr %db, i64 %i").unwrap();
        let equal = eq_code(element, "%ea", "%eb", "e", &mut out);
        writeln!(out, "  br i1 {equal}, label %cont, label %no\ncont:").unwrap();
        out.push_str("  %next = add i64 %i, 1\n  br label %head\nyes:\n  ret i1 true\nno:\n  ret i1 false\n}\n\n");

        writeln!(out, "define internal i64 @nxhash.{name}(ptr %p) {{\nentry:").unwrap();
        out.push_str("  %data = load ptr, ptr %p\n");
        out.push_str("  %lenp = getelementptr inbounds %List, ptr %p, i32 0, i32 1\n  %len = load i64, ptr %lenp\n");
        let start = mix(HASH_SEED, "%len", "s", &mut out);
        out.push_str("  br label %head\nhead:\n");
        writeln!(out, "  %i = phi i64 [ 0, %entry ], [ %next, %body ]").unwrap();
        writeln!(out, "  %h = phi i64 [ {start}, %entry ], [ %e.m, %body ]").unwrap();
        out.push_str("  %more = icmp slt i64 %i, %len\n  br i1 %more, label %body, label %done\nbody:\n");
        writeln!(out, "  %element = getelementptr inbounds {ll}, ptr %data, i64 %i").unwrap();
        let part = hash_code(element, "%element", "p", &mut out);
        mix("%h", &part, "e", &mut out);
        out.push_str("  %next = add i64 %i, 1\n  br label %head\ndone:\n  ret i64 %h\n}\n\n");
    }
    for (name, info) in &types.structs {
        let name = sym(name);
        writeln!(out, "define internal i1 @nxeq.{name}(ptr %a, ptr %b) {{").unwrap();
        let mut all = "true".to_string();
        for (i, (_, ty)) in info.fields.iter().enumerate() {
            writeln!(out, "  %a{i} = getelementptr inbounds %S.{name}, ptr %a, i32 0, i32 {i}").unwrap();
            writeln!(out, "  %b{i} = getelementptr inbounds %S.{name}, ptr %b, i32 0, i32 {i}").unwrap();
            let equal = eq_code(ty, &format!("%a{i}"), &format!("%b{i}"), &format!("f{i}"), &mut out);
            writeln!(out, "  %all{i} = and i1 {all}, {equal}").unwrap();
            all = format!("%all{i}");
        }
        writeln!(out, "  ret i1 {all}\n}}\n").unwrap();

        writeln!(out, "define internal i64 @nxhash.{name}(ptr %p) {{").unwrap();
        let mut h = HASH_SEED.to_string();
        for (i, (_, ty)) in info.fields.iter().enumerate() {
            writeln!(out, "  %p{i} = getelementptr inbounds %S.{name}, ptr %p, i32 0, i32 {i}").unwrap();
            let part = hash_code(ty, &format!("%p{i}"), &format!("f{i}"), &mut out);
            h = mix(&h, &part, &format!("m{i}"), &mut out);
        }
        writeln!(out, "  ret i64 {h}\n}}\n").unwrap();
    }
    for (name, info) in &types.enums {
        let name = sym(name);
        let cases: Vec<String> = (0..info.variants.len()).map(|v| format!("i32 {v}, label %v{v}")).collect();
        let cases = cases.join(" ");

        writeln!(out, "define internal i1 @nxeq.{name}(ptr %a, ptr %b) {{").unwrap();
        writeln!(out, "  %ta = load i32, ptr %a\n  %tb = load i32, ptr %b").unwrap();
        writeln!(out, "  %basea = getelementptr inbounds %E.{name}, ptr %a, i32 0, i32 1").unwrap();
        writeln!(out, "  %baseb = getelementptr inbounds %E.{name}, ptr %b, i32 0, i32 1").unwrap();
        out.push_str("  %same = icmp eq i32 %ta, %tb\n  br i1 %same, label %pick, label %no\npick:\n");
        writeln!(out, "  switch i32 %ta, label %no [ {cases} ]").unwrap();
        for (v, (_, payload)) in info.variants.iter().enumerate() {
            writeln!(out, "v{v}:").unwrap();
            let mut all = "true".to_string();
            for (i, ty) in payload.iter().enumerate() {
                let shape = payload_ll(payload);
                writeln!(out, "  %a{v}.{i} = getelementptr inbounds {shape}, ptr %basea, i32 0, i32 {i}").unwrap();
                writeln!(out, "  %b{v}.{i} = getelementptr inbounds {shape}, ptr %baseb, i32 0, i32 {i}").unwrap();
                let equal = eq_code(ty, &format!("%a{v}.{i}"), &format!("%b{v}.{i}"), &format!("f{v}.{i}"), &mut out);
                writeln!(out, "  %all{v}.{i} = and i1 {all}, {equal}").unwrap();
                all = format!("%all{v}.{i}");
            }
            writeln!(out, "  ret i1 {all}").unwrap();
        }
        out.push_str("no:\n  ret i1 false\n}\n\n");

        writeln!(out, "define internal i64 @nxhash.{name}(ptr %p) {{").unwrap();
        writeln!(out, "  %tag = load i32, ptr %p\n  %wide = sext i32 %tag to i64").unwrap();
        writeln!(out, "  %base = getelementptr inbounds %E.{name}, ptr %p, i32 0, i32 1").unwrap();
        let start = mix(HASH_SEED, "%wide", "s", &mut out);
        writeln!(out, "  switch i32 %tag, label %other [ {cases} ]").unwrap();
        for (v, (_, payload)) in info.variants.iter().enumerate() {
            writeln!(out, "v{v}:").unwrap();
            let mut h = start.clone();
            for (i, ty) in payload.iter().enumerate() {
                writeln!(out, "  %p{v}.{i} = getelementptr inbounds {}, ptr %base, i32 0, i32 {i}", payload_ll(payload)).unwrap();
                let part = hash_code(ty, &format!("%p{v}.{i}"), &format!("f{v}.{i}"), &mut out);
                h = mix(&h, &part, &format!("m{v}.{i}"), &mut out);
            }
            writeln!(out, "  ret i64 {h}").unwrap();
        }
        writeln!(out, "other:\n  ret i64 {start}\n}}\n").unwrap();
    }
    out
}

/// Destructors for the structs, enums and lists that own memory.
fn drop_glue(types: &Types) -> String {
    let mut out = String::new();
    // An owner of a shared value takes itself off the count. The last
    // one destroys the value and releases the block.
    for element in types.shareds.values() {
        writeln!(out, "define internal void @nxdrop.R.{}(ptr %p) {{\nentry:", sym(&element.to_string())).unwrap();
        // The count is atomic, so that owners may be in different threads.
        out.push_str("  %block = load ptr, ptr %p\n  %count = atomicrmw sub ptr %block, i64 1 seq_cst\n");
        out.push_str("  %last = icmp eq i64 %count, 1\n  br i1 %last, label %free, label %done\nfree:\n");
        let drop = if types.needs_drop(element) { drop_fn(types, element) } else { "null".to_string() };
        writeln!(out, "  call void @nxrt_shared_release(ptr %block, ptr {drop})").unwrap();
        out.push_str("  br label %done\ndone:\n  ret void\n}\n\n");
    }
    // An arena destroys the values that are still in it.
    for element in types.arenas.values() {
        let drop = if types.needs_drop(element) { drop_fn(types, element) } else { "null".to_string() };
        writeln!(out, "define internal void @nxdrop.A.{}(ptr %p) {{", sym(&element.to_string())).unwrap();
        writeln!(out, "  call void @nxrt_arena_free(ptr %p, i64 {}, ptr {drop})\n  ret void\n}}\n", size_of(element)).unwrap();
    }
    // A list destroys its elements, then releases its buffer.
    for element in types.lists.values() {
        if !types.needs_drop(element) {
            continue;
        }
        let (name, drop) = (sym(&element.to_string()), drop_fn(types, element));
        writeln!(out, "define internal void @nxdrop.L.{name}(ptr %p) {{\nentry:").unwrap();
        out.push_str("  %data = load ptr, ptr %p\n");
        out.push_str("  %lenp = getelementptr inbounds %List, ptr %p, i32 0, i32 1\n");
        out.push_str("  %len = load i64, ptr %lenp\n  br label %head\nhead:\n");
        out.push_str("  %i = phi i64 [ 0, %entry ], [ %next, %body ]\n");
        out.push_str("  %more = icmp slt i64 %i, %len\n  br i1 %more, label %body, label %done\nbody:\n");
        writeln!(out, "  %element = getelementptr inbounds {}, ptr %data, i64 %i", ll(element)).unwrap();
        writeln!(out, "  call void {drop}(ptr %element)").unwrap();
        out.push_str("  %next = add i64 %i, 1\n  br label %head\ndone:\n");
        out.push_str("  call void @nxrt_list_free(ptr %p)\n  ret void\n}\n\n");
    }
    for (name, info) in &types.structs {
        if !types.needs_drop(&Ty::Struct(name.clone())) {
            continue;
        }
        let destructor = types.has_destructor(name).then(|| sym(&Types::destructor_fn(name)));
        let name = sym(name);
        let personality = if destructor.is_some() { PERSONALITY } else { "" };
        writeln!(out, "define internal void @nxdrop.S.{name}(ptr %p){personality} {{").unwrap();
        // What the program wrote for the end of the value runs first,
        // while every field is still there.
        if let Some(destructor) = destructor {
            out.push_str(&barred(&format!("  call void @nx.{destructor}(ptr %p)")));
        }
        for (i, (_, ty)) in info.fields.iter().enumerate() {
            if types.needs_drop(ty) {
                writeln!(out, "  %f{i} = getelementptr inbounds %S.{name}, ptr %p, i32 0, i32 {i}").unwrap();
                writeln!(out, "  call void {}(ptr %f{i})", drop_fn(types, ty)).unwrap();
            }
        }
        out.push_str("  ret void\n}\n\n");
    }
    for (name, info) in &types.enums {
        if !types.needs_drop(&Ty::Enum(name.clone())) {
            continue;
        }
        let owning: Vec<usize> =
            (0..info.variants.len()).filter(|&v| info.variants[v].1.iter().any(|ty| types.needs_drop(ty))).collect();
        let name = sym(name);
        writeln!(out, "define internal void @nxdrop.E.{name}(ptr %p) {{").unwrap();
        writeln!(out, "  %tagp = getelementptr inbounds %E.{name}, ptr %p, i32 0, i32 0").unwrap();
        out.push_str("  %tag = load i32, ptr %tagp\n");
        writeln!(out, "  %base = getelementptr inbounds %E.{name}, ptr %p, i32 0, i32 1").unwrap();
        let cases: Vec<String> = owning.iter().map(|v| format!("i32 {v}, label %v{v}")).collect();
        writeln!(out, "  switch i32 %tag, label %done [ {} ]", cases.join(" ")).unwrap();
        for v in owning {
            let payload = &info.variants[v].1;
            writeln!(out, "v{v}:").unwrap();
            for (i, ty) in payload.iter().enumerate() {
                if types.needs_drop(ty) {
                    writeln!(out, "  %v{v}.{i} = getelementptr inbounds {}, ptr %base, i32 0, i32 {i}", payload_ll(payload)).unwrap();
                    writeln!(out, "  call void {}(ptr %v{v}.{i})", drop_fn(types, ty)).unwrap();
                }
            }
            out.push_str("  br label %done\n");
        }
        out.push_str("done:\n  ret void\n}\n\n");
    }
    out
}

fn ll(ty: &Ty) -> String {
    match ty {
        Ty::I32 => "i32".into(),
        Ty::I64 => "i64".into(),
        Ty::F64 => "double".into(),
        Ty::Bool => "i1".into(),
        Ty::Str => "ptr".into(),
        Ty::String => "%String".into(),
        Ty::List(_) => "%List".into(),
        Ty::Arena(_) => "%Arena".into(),
        Ty::Handle(_) => "i64".into(),
        Ty::Shared(_) | Ty::Bound(_) | Ty::Ptr | Ty::Fn(..) => "ptr".into(),
        Ty::Struct(name) => format!("%S.{}", sym(name)),
        Ty::Enum(name) => format!("%E.{}", sym(name)),
        Ty::Unit | Ty::Never | Ty::Unknown | Ty::Param(_) => unreachable!("the verifier rejects values without storage"),
    }
}

/// The mark on a read or a write of a number, a truth value, or a
/// handle through a place: it is never a word of a list, a string, or
/// an arena, nor one of the two words in front of a value of an arena.
/// The marks are defined at the end of `INLINE`.
fn value_mark(ty: &Ty) -> &'static str {
    match ty {
        Ty::I32 | Ty::I64 | Ty::F64 | Ty::Bool | Ty::Handle(_) => ", !tbaa !1000004",
        _ => "",
    }
}

fn payload_ll(payload: &[Ty]) -> String {
    let fields: Vec<String> = payload.iter().map(ll).collect();
    format!("{{ {} }}", fields.join(", "))
}

struct Gen<'a> {
    types: &'a Types,
    /// What the names of the texts in `globals` start with.
    prefix: &'static str,
    globals: String,
    strings: HashMap<String, String>,
    body: String,
    /// Slots that the function being generated needs besides its locals.
    allocas: String,
    /// Those of them that `spare` made, by the type of their value.
    spares: HashMap<String, String>,
    counter: usize,
    /// Source line of the statement being generated, for run-time traps.
    line: usize,
    /// True if the functions can be called from other LLVM modules.
    external: bool,
    /// What is held at the statement being generated, as sets of
    /// `Cleanups`: while its operands are worked out, and while a NEXUS
    /// function that it calls runs.
    held: (usize, usize),
    /// The sets that a call of the function being generated drops if it
    /// fails.
    pads: BTreeSet<usize>,
    /// The functions that `catch_call` and `catch_call_with` run inside a
    /// boundary, one for each type of result and number of arguments.
    trampolines: BTreeMap<String, String>,
}

/// Whether a call is one of the built-ins that run a function inside a
/// boundary.
fn catches(name: &str) -> bool {
    ["catch_call<", "catch_call_with<", "catch_call_both<"].iter().any(|start| name.starts_with(start))
}

impl<'a> Gen<'a> {
    fn new(types: &'a Types, prefix: &'static str, external: bool) -> Gen<'a> {
        Gen {
            types,
            prefix,
            globals: String::new(),
            strings: HashMap::new(),
            body: String::new(),
            allocas: String::new(),
            spares: HashMap::new(),
            counter: 0,
            line: 0,
            external,
            held: (0, 0),
            pads: BTreeSet::new(),
            trampolines: BTreeMap::new(),
        }
    }

    /// A description of every type, for the runtime functions that go
    /// through a value part by part: `compare`, `clone` and `to_string`.
    fn descriptors(&mut self) -> String {
        let types = self.types;
        let of = |ty: &Ty| format!("@nxty.{}", sym(&ty.to_string()));
        let offset = |shape: &str, index: usize| format!("ptrtoint (ptr getelementptr ({shape}, ptr null, i32 0, i32 {index}) to i64)");
        let mut out = String::from(
            "%NxField = type { ptr, i64, ptr }\n%NxVariant = type { ptr, i32, ptr }\n%NxType = type { i32, i64, ptr, i32, ptr, ptr }\n",
        );
        let describe = |out: &mut String, ty: &Ty, kind: u32, name: &str, count: usize, parts: &str, element: &str| {
            writeln!(
                out,
                "{} = internal constant %NxType {{ i32 {kind}, i64 {}, ptr {name}, i32 {count}, ptr {parts}, ptr {element} }}",
                of(ty),
                size_of(ty)
            )
            .unwrap();
        };
        for (kind, ty) in [Ty::I32, Ty::I64, Ty::F64, Ty::Bool, Ty::Str, Ty::String].iter().enumerate() {
            describe(&mut out, ty, kind as u32, "null", 0, "null", "null");
        }
        for element in types.lists.values() {
            describe(&mut out, &Ty::List(Box::new(element.clone())), 6, "null", 0, "null", &of(element));
        }
        for element in types.arenas.values() {
            describe(&mut out, &Ty::Arena(Box::new(element.clone())), 9, "null", 0, "null", &of(element));
        }
        describe(&mut out, &Ty::Ptr, 12, "null", 0, "null", "null");
        // A function value is an address too.
        for ty in types.fn_types.values() {
            let label = self.cstr(&ty.to_string());
            describe(&mut out, ty, 12, &label, 0, "null", "null");
        }
        for element in types.shareds.values() {
            describe(&mut out, &Ty::Shared(Box::new(element.clone())), 11, "null", 0, "null", &of(element));
        }
        // A function with its state is shown as its type.
        for ty in types.bound_types.values() {
            let label = self.cstr(&ty.to_string());
            describe(&mut out, ty, 13, &label, 0, "null", "null");
        }
        for element in types.handles.values() {
            describe(&mut out, &Ty::Handle(Box::new(element.clone())), 10, "null", 0, "null", "null");
        }
        let fields = |gen: &mut Gen, out: &mut String, global: &str, shape: &str, base: Option<String>, parts: &[(String, Ty)]| {
            let entries: Vec<String> = parts
                .iter()
                .enumerate()
                .map(|(i, (name, ty))| {
                    let at = match &base {
                        Some(base) => format!("add (i64 {base}, i64 {})", offset(shape, i)),
                        None => offset(shape, i),
                    };
                    format!("%NxField {{ ptr {}, i64 {at}, ptr {} }}", gen.cstr(name), of(ty))
                })
                .collect();
            writeln!(out, "{global} = internal constant [{} x %NxField] [{}]", parts.len(), entries.join(", ")).unwrap();
        };
        for (name, info) in &types.structs {
            let ty = Ty::Struct(name.clone());
            let global = format!("@nxty.fields.{}", sym(name));
            fields(self, &mut out, &global, &ll(&ty), None, &info.fields);
            // Shown as it is written in source: without type arguments.
            let label = self.cstr(name.split('<').next().unwrap_or(name));
            describe(&mut out, &ty, 7, &label, info.fields.len(), &global, "null");
        }
        for (name, info) in &types.enums {
            let ty = Ty::Enum(name.clone());
            let base = offset(&ll(&ty), 1);
            let mut variants = Vec::new();
            for (v, (variant, payload)) in info.variants.iter().enumerate() {
                let global = format!("@nxty.payload.{}.{v}", sym(name));
                let parts: Vec<(String, Ty)> = payload.iter().map(|ty| (String::new(), ty.clone())).collect();
                fields(self, &mut out, &global, &payload_ll(payload), Some(base.clone()), &parts);
                variants.push(format!("%NxVariant {{ ptr {}, i32 {}, ptr {global} }}", self.cstr(variant), payload.len()));
            }
            let global = format!("@nxty.variants.{}", sym(name));
            writeln!(out, "{global} = internal constant [{} x %NxVariant] [{}]", variants.len(), variants.join(", ")).unwrap();
            // Shown as it is written in source: without type arguments.
            let label = self.cstr(name.split('<').next().unwrap_or(name));
            describe(&mut out, &ty, 8, &label, info.variants.len(), &global, "null");
        }
        out
    }

    fn fresh(&mut self, hint: &str) -> String {
        self.counter += 1;
        format!("{hint}{}", self.counter)
    }

    fn tmp(&mut self) -> String {
        format!("%{}", self.fresh("t"))
    }

    fn emit(&mut self, line: String) {
        let line = self.unwinding(&line).unwrap_or(line);
        self.body.push_str("  ");
        self.body.push_str(&line);
        self.body.push('\n');
    }

    /// The `invoke` that a call has to be, if a failure in it has
    /// something to drop on the way out. A call with nothing held stays a
    /// call: the failure passes through the function.
    fn unwinding(&mut self, line: &str) -> Option<String> {
        let at = match line.starts_with("call ") {
            true => 0,
            false => line.find("= call ")? + 2,
        };
        let call = &line[at + "call ".len()..];
        let target = call.split('(').next()?.rsplit(' ').next()?;
        // Another NEXUS function, or the one that a value holds.
        let user = target.starts_with("@nx.") || target.starts_with('%');
        // What never fails: a destructor ends the program if the `Drop`
        // in it does.
        const NEVER: [&str; 7] =
            ["@llvm.", "@nxdrop.", "@nxrt_string_drop", "@nxrt_list_free", "@nxrt_arena_free", "@nxrt_bound_drop", "@nxrt_shared_release"];
        if !(user || target.starts_with('@')) || NEVER.iter().any(|name| target.starts_with(name)) {
            return None;
        }
        // What NEXUS code takes is its own once it runs; anything else
        // that can fail is a check that is made before.
        let set = if user { self.held.1 } else { self.held.0 };
        if set == 0 {
            return None;
        }
        self.pads.insert(set);
        let next = self.fresh("next");
        Some(format!("{}invoke {call} to label %{next} unwind label %pad{set}\n{next}:", &line[..at]))
    }

    /// The landing blocks of the function: for each set a block that the
    /// failing calls go to, and for each value of a set a block that
    /// drops it and goes on to the rest.
    fn landing(&mut self, f: &Function) {
        let exception = self.slot("{ ptr, i32 }");
        let mut wanted = BTreeSet::new();
        for set in std::mem::take(&mut self.pads) {
            writeln!(self.body, "pad{set}:").unwrap();
            let landed = self.tmp();
            self.emit(format!("{landed} = landingpad {{ ptr, i32 }} cleanup"));
            self.emit(format!("store {{ ptr, i32 }} {landed}, ptr {exception}"));
            self.emit(format!("br label %clean{set}"));
            let mut rest = set;
            while rest != 0 && wanted.insert(rest) {
                rest = f.cleanups.nodes[rest - 1].1;
            }
        }
        for set in wanted {
            let (place, rest) = &f.cleanups.nodes[set - 1];
            writeln!(self.body, "clean{set}:").unwrap();
            let (ptr, ty) = self.place(f, place);
            self.emit(format!("call void {}(ptr {ptr})", drop_fn(self.types, &ty)));
            self.emit(format!("br label %clean{rest}"));
        }
        writeln!(self.body, "clean0:").unwrap();
        let landed = self.tmp();
        self.emit(format!("{landed} = load {{ ptr, i32 }}, ptr {exception}"));
        self.emit(format!("resume {{ ptr, i32 }} {landed}"));
    }

    /// The function that calls `work` for `catch_call` and the others
    /// of `TRY_FNS`. `context` holds the addresses of `work`, of the
    /// result, and of the `borrowed` arguments that `work` takes.
    fn trampoline(&mut self, returns: &Ty, borrowed: usize) -> String {
        let name = format!("@nxtry{borrowed}.{}", sym(&returns.to_string()));
        let result = ll(returns);
        self.trampolines.entry(name.clone()).or_insert_with(|| {
            let mut body = format!("define internal void {name}(ptr %context) {{\n  %work = load ptr, ptr %context\n");
            let mut passed = Vec::new();
            for field in 1..borrowed + 2 {
                let part = if field == 1 { "out".to_string() } else { format!("arg{}", field - 2) };
                write!(
                    body,
                    "  %at.{part} = getelementptr inbounds ptr, ptr %context, i32 {field}\n  %{part} = load ptr, ptr %at.{part}\n"
                )
                .unwrap();
                if field > 1 {
                    passed.push(format!("ptr %{part}"));
                }
            }
            write!(body, "  %result = call {result} %work({})\n  store {result} %result, ptr %out\n  ret void\n}}\n\n", passed.join(", ")).unwrap();
            body
        });
        name
    }

    /// Returns a global holding `text` as a NUL-terminated string.
    fn cstr(&mut self, text: &str) -> String {
        if let Some(name) = self.strings.get(text) {
            return name.clone();
        }
        let name = format!("{}.{}", self.prefix, self.strings.len());
        let mut encoded = String::new();
        for &byte in text.as_bytes() {
            if byte.is_ascii_graphic() && byte != b'"' && byte != b'\\' || byte == b' ' {
                encoded.push(byte as char);
            } else {
                write!(encoded, "\\{byte:02X}").unwrap();
            }
        }
        writeln!(
            self.globals,
            "{name} = private unnamed_addr constant [{} x i8] c\"{encoded}\\00\"",
            text.len() + 1
        )
        .unwrap();
        self.strings.insert(text.to_string(), name.clone());
        name
    }

    /// A slot of the function being generated, for a value that is
    /// passed by its address.
    fn slot(&mut self, ty: &str) -> String {
        let name = format!("%{}", self.fresh("slot"));
        writeln!(self.allocas, "  {name} = alloca {ty}").unwrap();
        name
    }

    /// The one slot of the function being generated that a value of this
    /// type is copied to when a list or an arena has no room for it.
    fn spare(&mut self, ty: &Ty) -> String {
        let ty = ll(ty);
        if let Some(name) = self.spares.get(&ty) {
            return name.clone();
        }
        let name = self.slot(&ty);
        self.spares.insert(ty, name.clone());
        name
    }

    fn trap_if(&mut self, cond: &str, message: &str, line: usize) {
        let msg = self.cstr(message);
        let (trap, ok) = (self.fresh("trap"), self.fresh("ok"));
        self.emit(format!("br i1 {cond}, label %{trap}, label %{ok}"));
        writeln!(self.body, "{trap}:").unwrap();
        self.emit(format!("call void @nxrt_panic(ptr {msg}, i32 {line})"));
        self.emit("unreachable".into());
        writeln!(self.body, "{ok}:").unwrap();
    }

    fn function(&mut self, f: &Function) -> String {
        self.body.clear();
        self.allocas.clear();
        self.spares.clear();
        self.counter = 0;
        self.held = (0, 0);
        self.pads.clear();

        let mut header = String::new();
        // A by-reference parameter is a pointer to the caller's value.
        let slot_ty = |local: &Local| if local.by_ref { "ptr".to_string() } else { ll(&local.ty) };
        for (i, local) in f.locals.iter().enumerate() {
            writeln!(header, "  %l{i} = alloca {}", slot_ty(local)).unwrap();
        }
        for (i, local) in f.locals.iter().take(f.params).enumerate() {
            writeln!(header, "  store {} %arg{i}, ptr %l{i}", slot_ty(local)).unwrap();
        }

        for (i, block) in f.blocks.iter().enumerate() {
            writeln!(self.body, "bb{i}:").unwrap();
            for (j, stmt) in block.stmts.iter().enumerate() {
                let held = f.cleanups.stmts.get(i).and_then(|stmts| stmts.get(j));
                self.held = held.map_or((0, 0), |held| (held.before, held.during));
                self.stmt(f, stmt);
            }
            let held = f.cleanups.terms.get(i).copied().unwrap_or(0);
            self.held = (held, held);
            self.terminator(f, &block.term);
        }
        self.held = (0, 0);
        let mut personality = "";
        if !self.pads.is_empty() {
            personality = PERSONALITY;
            self.landing(f);
        }

        let (ret, params) = signature(f, true);
        let linkage = if self.external { "" } else { "internal " };
        header.push_str(&self.allocas);
        format!("define {linkage}{ret} @nx.{}({params}){personality} {{\nentry:\n{header}  br label %bb0\n{}}}\n\n", sym(&f.name), self.body)
    }

    /// Address and type of a place.
    fn place(&mut self, f: &Function, place: &Place) -> (String, Ty) {
        let mut ptr = format!("%l{}", place.local);
        let mut ty = f.locals[place.local].ty.clone();
        if f.locals[place.local].by_ref {
            let target = self.tmp();
            self.emit(format!("{target} = load ptr, ptr {ptr}"));
            ptr = target;
        }
        for proj in &place.path {
            match (proj, &ty) {
                (Proj::Field(index), Ty::Struct(name)) => {
                    let out = self.tmp();
                    self.emit(format!("{out} = getelementptr inbounds {}, ptr {ptr}, i32 0, i32 {index}", ll(&ty)));
                    ptr = out;
                    ty = self.types.structs[name].fields[*index].1.clone();
                }
                (Proj::Payload { variant, index }, Ty::Enum(name)) => {
                    let payload = &self.types.enums[name].variants[*variant].1;
                    let (base, out) = (self.tmp(), self.tmp());
                    self.emit(format!("{base} = getelementptr inbounds {}, ptr {ptr}, i32 0, i32 1", ll(&ty)));
                    self.emit(format!("{out} = getelementptr inbounds {}, ptr {base}, i32 0, i32 {index}", payload_ll(payload)));
                    ptr = out;
                    ty = payload[*index].clone();
                }
                (Proj::Index(index), Ty::List(element)) => {
                    // The runtime checks the index and returns the element's address.
                    let (value, out) = (self.tmp(), self.tmp());
                    self.emit(format!("{value} = load i32, ptr %l{index}"));
                    let (size, line) = (size_of(element), self.line);
                    self.emit(format!("{out} = call ptr @nxin_list_at(ptr {ptr}, i32 {value}, i64 {size}, i32 {line})"));
                    ptr = out;
                    ty = (**element).clone();
                }
                (Proj::Deref, Ty::Shared(element)) => {
                    // The value comes after the count of owners.
                    let (block, out) = (self.tmp(), self.tmp());
                    self.emit(format!("{block} = load ptr, ptr {ptr}"));
                    self.emit(format!("{out} = getelementptr inbounds i8, ptr {block}, i64 8"));
                    ptr = out;
                    ty = (**element).clone();
                }
                (Proj::Range(start, end), Ty::String | Ty::Str | Ty::List(_)) => {
                    // A part is a value of its own that owns nothing: the
                    // address of its first byte or element, its length,
                    // and a capacity below zero, which marks it as a part.
                    let (data, len) = (self.tmp(), self.tmp());
                    let (shape, stride, what) = match &ty {
                        Ty::List(element) => ("%List", size_of(element), "list"),
                        _ => ("%String", "1".to_string(), "string"),
                    };
                    if ty == Ty::Str {
                        // A `str` is the address of bytes that end with a 0 byte.
                        let short = self.tmp();
                        self.emit(format!("{data} = load ptr, ptr {ptr}"));
                        self.emit(format!("{short} = call i32 @nxrt_str_len(ptr {data})"));
                        self.emit(format!("{len} = sext i32 {short} to i64"));
                    } else {
                        let len_at = self.tmp();
                        self.emit(format!("{data} = load ptr, ptr {ptr}"));
                        self.emit(format!("{len_at} = getelementptr inbounds {shape}, ptr {ptr}, i32 0, i32 1"));
                        self.emit(format!("{len} = load i64, ptr {len_at}"));
                    }
                    let (first, from) = (self.tmp(), self.tmp());
                    self.emit(format!("{first} = load i32, ptr %l{start}"));
                    self.emit(format!("{from} = sext i32 {first} to i64"));
                    let to = match end {
                        Some(end) => {
                            let (last, to) = (self.tmp(), self.tmp());
                            self.emit(format!("{last} = load i32, ptr %l{end}"));
                            self.emit(format!("{to} = sext i32 {last} to i64"));
                            to
                        }
                        None => len.clone(),
                    };
                    let (low, back, high, either, bad) = (self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.tmp());
                    self.emit(format!("{low} = icmp slt i64 {from}, 0"));
                    self.emit(format!("{back} = icmp slt i64 {to}, {from}"));
                    self.emit(format!("{high} = icmp sgt i64 {to}, {len}"));
                    self.emit(format!("{either} = or i1 {low}, {back}"));
                    self.emit(format!("{bad} = or i1 {either}, {high}"));
                    let line = self.line;
                    self.trap_if(&bad, &format!("{what} slice out of range"), line);
                    let view = self.slot(shape);
                    let (offset, bytes, count, count_at, cap_at) = (self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.tmp());
                    self.emit(format!("{offset} = mul i64 {from}, {stride}"));
                    self.emit(format!("{bytes} = getelementptr inbounds i8, ptr {data}, i64 {offset}"));
                    self.emit(format!("{count} = sub i64 {to}, {from}"));
                    self.emit(format!("store ptr {bytes}, ptr {view}"));
                    self.emit(format!("{count_at} = getelementptr inbounds {shape}, ptr {view}, i32 0, i32 1"));
                    self.emit(format!("store i64 {count}, ptr {count_at}"));
                    self.emit(format!("{cap_at} = getelementptr inbounds {shape}, ptr {view}, i32 0, i32 2"));
                    self.emit(format!("store i64 -1, ptr {cap_at}"));
                    ptr = view;
                    if ty == Ty::Str {
                        ty = Ty::String;
                    }
                }
                (Proj::Index(index), Ty::Arena(element)) => {
                    // The runtime checks the handle and returns the value's address.
                    let (value, out) = (self.tmp(), self.tmp());
                    self.emit(format!("{value} = load i64, ptr %l{index}"));
                    let (size, line) = (size_of(element), self.line);
                    self.emit(format!("{out} = call ptr @nxin_arena_at(ptr {ptr}, i64 {value}, i64 {size}, i32 {line})"));
                    ptr = out;
                    ty = (**element).clone();
                }
                _ => unreachable!("the verifier rejects invalid projections"),
            }
        }
        (ptr, ty)
    }

    /// LLVM operand and type of a NIR operand.
    fn operand(&mut self, f: &Function, operand: &Operand) -> (String, Ty) {
        match operand {
            Operand::Borrow(..) => unreachable!("a borrow is only a call or print operand"),
            Operand::Copy(place) | Operand::Move(place) => {
                let (ptr, ty) = self.place(f, place);
                let out = self.tmp();
                self.emit(format!("{out} = load {}, ptr {ptr}{}", ll(&ty), value_mark(&ty)));
                (out, ty)
            }
            Operand::Fn(name) => {
                let ty = f.operand_ty(self.types, operand).expect("the verifier checks that the function exists");
                (format!("@nx.{}", sym(name)), ty)
            }
            Operand::Int(value, ty) => (value.to_string(), ty.clone()),
            Operand::Float(value) => (format!("0x{:016X}", value.to_bits()), Ty::F64),
            Operand::Bool(value) => (value.to_string(), Ty::Bool),
            Operand::Str(text) => (self.cstr(text), Ty::Str),
        }
    }

    /// A call of the function with state whose owner is in `slot`. The
    /// block has the number of owners, the function, what destroys the
    /// state, whether there is no state, and then the state.
    fn call_bound(&mut self, slot: &str, operands: Vec<String>, returns: &Ty) -> Option<String> {
        let (block, code_at, code, plain_at, plain, state, stateless) =
            (self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.tmp());
        self.emit(format!("{block} = load ptr, ptr {slot}"));
        self.emit(format!("{code_at} = getelementptr inbounds i8, ptr {block}, i64 8"));
        self.emit(format!("{code} = load ptr, ptr {code_at}"));
        self.emit(format!("{plain_at} = getelementptr inbounds i8, ptr {block}, i64 24"));
        self.emit(format!("{plain} = load i64, ptr {plain_at}"));
        self.emit(format!("{state} = getelementptr inbounds i8, ptr {block}, i64 32"));
        self.emit(format!("{stateless} = icmp ne i64 {plain}, 0"));
        let with_state: Vec<String> = std::iter::once(format!("ptr {state}")).chain(operands.iter().cloned()).collect();
        let ret = if returns.has_value() { ll(returns) } else { "void".to_string() };
        let out = if returns.has_value() { Some(self.slot(&ret)) } else { None };
        let (without, with, done) = (self.fresh("plain"), self.fresh("state"), self.fresh("called"));
        self.emit(format!("br i1 {stateless}, label %{without}, label %{with}"));
        for (label, operands) in [(&without, &operands), (&with, &with_state)] {
            writeln!(self.body, "{label}:").unwrap();
            match &out {
                Some(out) => {
                    let value = self.tmp();
                    self.emit(format!("{value} = call {ret} {code}({})", operands.join(", ")));
                    self.emit(format!("store {ret} {value}, ptr {out}"));
                }
                None => self.emit(format!("call void {code}({})", operands.join(", "))),
            }
            self.emit(format!("br label %{done}"));
        }
        writeln!(self.body, "{done}:").unwrap();
        out.map(|out| {
            let value = self.tmp();
            self.emit(format!("{value} = load {ret}, ptr {out}"));
            value
        })
    }

    /// Emits a call and returns its result value, if it has one. `out` is
    /// the address that receives the `String` result of a runtime function.
    fn call(&mut self, f: &Function, name: &str, args: &[Operand], line: usize, out: Option<&str>) -> Option<String> {
        let sig = &self.types.fns[name];
        if let Some(base) = list_fn(name) {
            // The list is the first parameter. Only `list_new` has none,
            // and what it returns is the list: a function that takes a
            // list of lists returns a list too, which is an element.
            let (element, plain) = match (sig.params.first(), &sig.ret) {
                (Some(Ty::List(element)), _) | (None, Ty::List(element)) => (size_of(element), plain(self.types, element)),
                _ => unreachable!("every list function takes or returns a list"),
            };
            let list = match args.first() {
                Some(Operand::Borrow(place, _)) => self.place(f, place).0,
                _ => String::new(),
            };
            let out = out.unwrap_or_default();
            match base {
                "list_new" => self.emit(format!("call void @nxrt_list_new(ptr {out})")),
                "list_push" => {
                    let (Operand::Copy(value) | Operand::Move(value)) = &args[1] else {
                        unreachable!("lowering stores the new element in a local")
                    };
                    let (value, _) = self.place(f, value);
                    let Some(Ty::List(ty)) = sig.params.first() else { unreachable!("`list_push` takes a list") };
                    let spare = self.spare(ty);
                    self.emit(format!("call void @nxin_list_push{plain}(ptr {list}, ptr {value}, ptr {spare}, i64 {element})"));
                }
                "list_pop" => self.emit(format!("call void @nxin_list_pop{plain}(ptr {list}, ptr {out}, i64 {element}, i32 {line})")),
                "list_remove" => {
                    let (index, _) = self.operand(f, &args[1]);
                    self.emit(format!("call void @nxrt_list_remove(ptr {list}, ptr {out}, i32 {index}, i64 {element}, i32 {line})"));
                }
                "list_len" => {
                    let result = self.tmp();
                    self.emit(format!("{result} = call i32 @nxin_list_len(ptr {list})"));
                    return Some(result);
                }
                _ => {
                    let (a, _) = self.operand(f, &args[1]);
                    let (b, _) = self.operand(f, &args[2]);
                    // Both indexes are checked, then the two elements change places.
                    let Some(Ty::List(ty)) = sig.params.first() else { unreachable!("`list_swap` takes a list") };
                    let (ty, mark) = (ll(ty), if plain.is_empty() { "" } else { ", !tbaa !1000004" });
                    let (first, second, x, y) = (self.tmp(), self.tmp(), self.tmp(), self.tmp());
                    self.emit(format!("{first} = call ptr @nxin_list_at(ptr {list}, i32 {a}, i64 {element}, i32 {line})"));
                    self.emit(format!("{second} = call ptr @nxin_list_at(ptr {list}, i32 {b}, i64 {element}, i32 {line})"));
                    self.emit(format!("{x} = load {ty}, ptr {first}{mark}"));
                    self.emit(format!("{y} = load {ty}, ptr {second}{mark}"));
                    self.emit(format!("store {ty} {y}, ptr {first}{mark}"));
                    self.emit(format!("store {ty} {x}, ptr {second}{mark}"));
                }
            }
            return None;
        }
        if let Some((base, _)) = name.split_once('<').filter(|(base, _)| SHARED_FNS.contains(base)) {
            let result = self.tmp();
            if base == "shared_unique" {
                let Some(Operand::Borrow(place, _)) = args.first() else { unreachable!("the shared value is borrowed") };
                let (shared, ty) = self.place(f, place);
                let Ty::Shared(value) = ty else { unreachable!("`shared_unique` takes a `Shared`") };
                let drop = if self.types.needs_drop(&value) { drop_fn(self.types, &value) } else { "null".to_string() };
                self.emit(format!("call void @nxrt_shared_unique(ptr {shared}, ptr @nxty.{}, ptr {drop})", sym(&value.to_string())));
                return None;
            }
            if base == "shared_new" {
                let (Operand::Copy(value) | Operand::Move(value)) = &args[0] else {
                    unreachable!("lowering stores the new value in a local")
                };
                let (value, ty) = self.place(f, value);
                self.emit(format!("{result} = call ptr @nxrt_shared_new(ptr {value}, i64 {})", size_of(&ty)));
            } else {
                let Some(Operand::Borrow(place, _)) = args.first() else { unreachable!("the shared value is borrowed") };
                let (shared, _) = self.place(f, place);
                let (block, count) = (self.tmp(), self.tmp());
                self.emit(format!("{block} = load ptr, ptr {shared}"));
                self.emit(format!("{count} = load atomic i64, ptr {block} seq_cst, align 8"));
                self.emit(format!("{result} = trunc i64 {count} to i32"));
            }
            return Some(result);
        }
        if let Some(base) = arena_fn(name) {
            let (element, plain) = match (&sig.ret, sig.params.first()) {
                (Ty::Arena(element), _) | (_, Some(Ty::Arena(element))) => (size_of(element), plain(self.types, element)),
                _ => unreachable!("every arena function takes or returns an arena"),
            };
            let arena = match args.first() {
                Some(Operand::Borrow(place, _)) => self.place(f, place).0,
                _ => String::new(),
            };
            let out = out.unwrap_or_default();
            let result = self.tmp();
            match base {
                "arena_new" => self.emit(format!("call void @nxrt_arena_new(ptr {out})")),
                "arena_add" => {
                    let (Operand::Copy(value) | Operand::Move(value)) = &args[1] else {
                        unreachable!("lowering stores the new value in a local")
                    };
                    let (value, _) = self.place(f, value);
                    let Some(Ty::Arena(ty)) = sig.params.first() else { unreachable!("`arena_add` takes an arena") };
                    let spare = self.spare(ty);
                    self.emit(format!("{result} = call i64 @nxin_arena_add{plain}(ptr {arena}, ptr {value}, ptr {spare}, i64 {element})"));
                    return Some(result);
                }
                "arena_remove" => {
                    let (handle, _) = self.operand(f, &args[1]);
                    self.emit(format!("call void @nxin_arena_remove{plain}(ptr {arena}, ptr {out}, i64 {handle}, i64 {element}, i32 {line})"));
                }
                "arena_has" => {
                    let (handle, _) = self.operand(f, &args[1]);
                    self.emit(format!("{result} = call zeroext i1 @nxin_arena_has(ptr {arena}, i64 {handle}, i64 {element})"));
                    return Some(result);
                }
                "arena_len" => {
                    self.emit(format!("{result} = call i32 @nxin_arena_len(ptr {arena})"));
                    return Some(result);
                }
                _ => self.emit(format!("call void @nxrt_arena_handles(ptr {out}, ptr {arena}, i64 {element})")),
            }
            return None;
        }
        if let Some(base) = value_fn(name) {
            let ty = sig.params[0].clone();
            let pointers: Vec<String> = args
                .iter()
                .filter_map(|arg| match arg {
                    Operand::Borrow(place, _) => Some(self.place(f, place).0),
                    _ => None,
                })
                .collect();
            if matches!(base, "compare" | "clone" | "to_string") {
                // The runtime does these from a description of the type.
                let descriptor = format!("@nxty.{}", sym(&ty.to_string()));
                if base == "compare" {
                    let result = self.tmp();
                    self.emit(format!("{result} = call i32 @nxrt_compare(ptr {descriptor}, ptr {}, ptr {})", pointers[0], pointers[1]));
                    return Some(result);
                }
                self.emit(format!("call void @nxrt_{base}(ptr {descriptor}, ptr {}, ptr {})", out.unwrap_or_default(), pointers[0]));
                return None;
            }
            if base == "exchange" {
                // Take the old value out, then put the new one in.
                let (value, _) = self.operand(f, &args[1]);
                let old = self.tmp();
                self.emit(format!("{old} = load {}, ptr {}", ll(&ty), pointers[0]));
                self.emit(format!("store {} {value}, ptr {}", ll(&ty), pointers[0]));
                return Some(old);
            }
            let id = self.fresh("v");
            let mut code = String::new();
            let result = if base == "equal" {
                eq_code(&ty, &pointers[0], &pointers[1], &id, &mut code)
            } else {
                // Clear the sign bit, so that the hash can be used with `%`.
                let hash = hash_code(&ty, &pointers[0], &id, &mut code);
                writeln!(code, "  %{id}.pos = and i64 {hash}, 9223372036854775807").unwrap();
                format!("%{id}.pos")
            };
            self.body.push_str(&code);
            return Some(result);
        }
        if name == "string_to_float" || name == "string_to_int" {
            // The runtime writes the number into the payload of the
            // `Option`; the tag says whether the text was a number.
            let Ty::Enum(option) = &sig.ret else { unreachable!("the conversions return an Option") };
            let (out, option) = (out.unwrap_or_default(), sym(option));
            let Some(Operand::Borrow(place, _)) = args.first() else { unreachable!("the text is borrowed") };
            let (text, _) = self.place(f, place);
            let (payload, ok, tag) = (self.tmp(), self.tmp(), self.tmp());
            self.emit(format!("{payload} = getelementptr inbounds %E.{option}, ptr {out}, i32 0, i32 1"));
            self.emit(format!("{ok} = call zeroext i1 @nxrt_{name}(ptr {text}, ptr {payload})"));
            self.emit(format!("{tag} = select i1 {ok}, i32 0, i32 1"));
            self.emit(format!("store i32 {tag}, ptr {out}"));
            return None;
        }
        if name == "fn_ptr" {
            // The address of a function, for C code to call.
            let Some(Operand::Str(target)) = args.first() else { unreachable!("the checker puts the name of the function here") };
            return Some(match self.types.externs.get(target) {
                Some(decl) => format!("@{}", decl.symbol),
                None if cshim::struct_callback(self.types, target) => format!("@nxcb_{}", cshim::c_name(target)),
                None => format!("@nxcb.{}", sym(target)),
            });
        }
        if let Some((base, _)) = name.split_once('<').filter(|(base, _)| PTR_FNS.contains(base)) {
            return match base {
                "ptr_to" | "ptr_to_mut" => {
                    let Some(Operand::Borrow(place, _)) = args.first() else { unreachable!("the value is borrowed") };
                    Some(self.place(f, place).0)
                }
                "list_ptr" => {
                    let Some(Operand::Borrow(place, _)) = args.first() else { unreachable!("the list is borrowed") };
                    let (list, _) = self.place(f, place);
                    let result = self.tmp();
                    self.emit(format!("{result} = load ptr, ptr {list}"));
                    Some(result)
                }
                // C code may give an address that is not aligned.
                "ptr_get" => {
                    let (from, _) = self.operand(f, &args[0]);
                    let result = self.tmp();
                    self.emit(format!("{result} = load {}, ptr {from}, align 1", ll(&sig.ret)));
                    Some(result)
                }
                _ => {
                    let (to, _) = self.operand(f, &args[0]);
                    let (value, ty) = self.operand(f, &args[1]);
                    self.emit(format!("store {} {value}, ptr {to}, align 1", ll(&ty)));
                    None
                }
            };
        }
        if name.starts_with("bind<") || name.starts_with("bound<") {
            // A block that holds the function and, after it, the state.
            let result = self.tmp();
            if let [state, function] = args {
                let (Operand::Copy(state) | Operand::Move(state)) = state else {
                    unreachable!("lowering stores the state in a local")
                };
                let (value, ty) = self.place(f, state);
                let (code, _) = self.operand(f, function);
                let drop = if self.types.needs_drop(&ty) { drop_fn(self.types, &ty) } else { "null".to_string() };
                let size = size_of(&ty);
                self.emit(format!("{result} = call ptr @nxrt_bound_new(ptr {value}, i64 {size}, ptr {code}, ptr {drop}, i64 0)"));
            } else {
                let (code, _) = self.operand(f, &args[0]);
                self.emit(format!("{result} = call ptr @nxrt_bound_new(ptr null, i64 0, ptr {code}, ptr null, i64 1)"));
            }
            return Some(result);
        }
        if name.starts_with("bound_to_ptr<") {
            let Operand::Borrow(owner, _) = &args[0] else { unreachable!("a function with state is borrowed here") };
            let (slot, _) = self.place(f, owner);
            let result = self.tmp();
            self.emit(format!("{result} = load ptr, ptr {slot}"));
            return Some(result);
        }
        if name.starts_with("bound_into_ptr<") || name.starts_with("ptr_into_bound<") {
            // The owner goes into the address or comes out of it: the
            // count of owners stays as it is.
            let (address, _) = self.operand(f, &args[0]);
            return Some(address);
        }
        if name.starts_with("ptr_to_bound<") {
            let (address, _) = self.operand(f, &args[0]);
            let result = self.tmp();
            self.emit(format!("{result} = call ptr @nxrt_bound_share(ptr {address})"));
            return Some(result);
        }
        if name.starts_with("list_data<") {
            let Some(Operand::Borrow(place, _)) = args.first() else { unreachable!("the list is borrowed") };
            let (list, _) = self.place(f, place);
            let result = self.tmp();
            self.emit(format!("{result} = load ptr, ptr {list}"));
            return Some(result);
        }
        if catches(name) {
            // The borrowed arguments, then the function, then the list.
            let borrowed = args.len() - 2;
            let Some(Ty::Fn(_, returns)) = sig.params.get(borrowed) else { unreachable!("the work is a function") };
            let returns = (**returns).clone();
            let Operand::Borrow(list, _) = &args[borrowed + 1] else { unreachable!("the list is borrowed") };
            let mut addresses = Vec::new();
            for arg in &args[..borrowed] {
                let Operand::Borrow(place, _) = arg else { unreachable!("what `work` takes is borrowed") };
                addresses.push(self.place(f, place).0);
            }
            let (work, _) = self.operand(f, &args[borrowed]);
            let (list, _) = self.place(f, list);
            let trampoline = self.trampoline(&returns, borrowed);
            let context = self.slot(&format!("[{} x ptr]", borrowed + 2));
            let result = self.slot(&ll(&returns));
            for (i, value) in [work, result.clone()].into_iter().chain(addresses).enumerate() {
                let field = self.tmp();
                self.emit(format!("{field} = getelementptr inbounds ptr, ptr {context}, i32 {i}"));
                self.emit(format!("store ptr {value}, ptr {field}"));
            }
            let failure = out.expect("the string is written to the destination");
            let (returned, keep, done) = (self.tmp(), self.fresh("keep"), self.fresh("caught"));
            self.emit(format!("{returned} = call zeroext i1 @nxrt_attempt(ptr {trampoline}, ptr {context}, ptr {failure})"));
            self.emit(format!("br i1 {returned}, label %{keep}, label %{done}"));
            writeln!(self.body, "{keep}:").unwrap();
            let spare = self.spare(&returns);
            self.emit(format!("call void @nxin_list_push(ptr {list}, ptr {result}, ptr {spare}, i64 {})", size_of(&returns)));
            self.emit(format!("br label %{done}"));
            writeln!(self.body, "{done}:").unwrap();
            return None;
        }
        if name.starts_with("list_lend<") {
            // The element is lent where it is: the function gets the
            // address that a borrow of it would be.
            let (data, _) = self.operand(f, &args[0]);
            let (index, _) = self.operand(f, &args[1]);
            let Ty::Bound(function) = &sig.params[2] else { unreachable!("the work is a function with state") };
            let Ty::Fn(params, _) = &**function else { unreachable!("the work is a function with state") };
            let (wide, element) = (self.tmp(), self.tmp());
            self.emit(format!("{wide} = sext i32 {index} to i64"));
            self.emit(format!("{element} = getelementptr inbounds {}, ptr {data}, i64 {wide}", ll(&params[0].1)));
            let Operand::Borrow(owner, _) = &args[2] else { unreachable!("a function with state is borrowed for the call") };
            let (slot, _) = self.place(f, owner);
            return self.call_bound(&slot, vec![format!("ptr {element}")], &Ty::Unit);
        }
        if name.starts_with("call ") && matches!(sig.params[0], Ty::Bound(_)) {
            let Operand::Borrow(owner, _) = &args[0] else { unreachable!("a function with state is borrowed for the call") };
            let (slot, _) = self.place(f, owner);
            let mut operands = Vec::new();
            for arg in &args[1..] {
                if let Operand::Borrow(place, _) = arg {
                    let (ptr, _) = self.place(f, place);
                    operands.push(format!("ptr {ptr}"));
                } else {
                    let (value, ty) = self.operand(f, arg);
                    operands.push(format!("{} {value}", ll(&ty)));
                }
            }
            return self.call_bound(&slot, operands, &sig.ret);
        }
        if name.starts_with("call ") {
            // A call of a function value: the address comes first.
            let (target, _) = self.operand(f, &args[0]);
            let mut operands = Vec::new();
            for arg in &args[1..] {
                if let Operand::Borrow(place, _) = arg {
                    let (ptr, _) = self.place(f, place);
                    operands.push(format!("ptr {ptr}"));
                } else {
                    let (value, ty) = self.operand(f, arg);
                    operands.push(format!("{} {value}", ll(&ty)));
                }
            }
            if !sig.ret.has_value() {
                self.emit(format!("call void {target}({})", operands.join(", ")));
                return None;
            }
            let result = self.tmp();
            self.emit(format!("{result} = call {} {target}({})", ll(&sig.ret), operands.join(", ")));
            return Some(result);
        }
        if let Some(decl) = self.types.externs.get(name) {
            // A C function: the values are passed the way C expects them.
            let fixed = decl.params.len();
            // Called directly, a function with `...` gets what follows
            // its declared parameters the way C passes it there.
            let direct = decl.variadic && !self.types.wrapped(decl);
            let mut operands = Vec::new();
            for (index, arg) in args.iter().enumerate() {
                let (value, ty) = self.operand(f, arg);
                operands.push(match ty {
                    Ty::Struct(_) => {
                        let slot = self.slot(&ll(&ty));
                        self.emit(format!("store {} {value}, ptr {slot}", ll(&ty)));
                        format!("ptr {slot}")
                    }
                    // After the declared parameters, C takes a `bool` as an `int`.
                    Ty::Bool if direct && index >= fixed => {
                        let wide = self.tmp();
                        self.emit(format!("{wide} = zext i1 {value} to i32"));
                        format!("i32 {wide}")
                    }
                    other => format!("{} {value}", c_param(&other)),
                });
            }
            let target = cshim::target(self.types, name, decl);
            let shape = if direct {
                let declared: Vec<String> = sig.params.iter().take(fixed).map(c_param).chain(["...".to_string()]).collect();
                format!(" ({})", declared.join(", "))
            } else {
                String::new()
            };
            if let Ty::Struct(_) = &sig.ret {
                let slot = self.slot(&ll(&sig.ret));
                operands.push(format!("ptr {slot}"));
                self.emit(format!("call void @{target}({})", operands.join(", ")));
                let result = self.tmp();
                self.emit(format!("{result} = load {}, ptr {slot}", ll(&sig.ret)));
                return Some(result);
            }
            if !sig.ret.has_value() {
                self.emit(format!("call void{shape} @{target}({})", operands.join(", ")));
                return None;
            }
            let result = self.tmp();
            self.emit(format!("{result} = call {}{shape} @{target}({})", c_ret(&sig.ret), operands.join(", ")));
            return Some(result);
        }
        // Text that stands in the program: its length is not counted when
        // the program runs. An empty one has no block to be written to,
        // and C ends a text at its first 0 byte.
        if let ("string_push_str", [Operand::Borrow(place, _), Operand::Str(text)]) = (name, args) {
            if !text.is_empty() && !text.contains('\0') {
                let (ptr, _) = self.place(f, place);
                let bytes = self.cstr(text);
                self.emit(format!("call void @nxin_string_push_text(ptr {ptr}, ptr {bytes}, i64 {})", text.len()));
                return None;
            }
        }
        if let ("string_from", [Operand::Str(text)], Some(out)) = (name, args, &out) {
            if !text.contains('\0') {
                let bytes = self.cstr(text);
                self.emit(format!("call void @nxrt_string_from_bytes(ptr {out}, ptr {bytes}, i32 {}, i32 {line})", text.len()));
                return None;
            }
        }
        let runtime = RUNTIME_FNS.contains(&name);
        let mut operands = Vec::new();
        if let Some(out) = out {
            operands.push(format!("ptr {out}"));
        }
        for arg in args {
            if let Operand::Borrow(place, _) = arg {
                let (ptr, _) = self.place(f, place);
                operands.push(format!("ptr {ptr}"));
            } else {
                let (value, ty) = self.operand(f, arg);
                operands.push(format!("{} {value}", ll(&ty)));
            }
        }
        if runtime && takes_line(name) {
            operands.push(format!("i32 {line}"));
        }
        if !runtime && sig.part_slot() {
            let slot = self.slot(&ll(&sig.ret));
            operands.push(format!("ptr {slot}"));
        }
        let target = if INLINED_FNS.contains(&name) {
            format!("@nxin_{name}")
        } else if runtime {
            format!("@nxrt_{name}")
        } else { format!("@nx.{}", sym(name)) };
        let ret = match runtime {
            true => runtime_ret(&sig.ret),
            false if sig.ret_mode != Mode::Own => Some("ptr".to_string()),
            false if sig.ret.has_value() => Some(ll(&sig.ret)),
            false => None,
        };
        match ret {
            Some(ret) => {
                let result = self.tmp();
                self.emit(format!("{result} = call {ret} {target}({})", operands.join(", ")));
                Some(result)
            }
            None => {
                self.emit(format!("call void {target}({})", operands.join(", ")));
                None
            }
        }
    }

    fn stmt(&mut self, f: &Function, stmt: &Stmt) {
        let line = stmt.line;
        self.line = line;
        match &stmt.kind {
            StmtKind::Assign(place, rvalue) => self.assign(f, place, rvalue, line),
            StmtKind::Call(name, args) if name == "assert" => {
                let (cond, _) = self.operand(f, &args[0]);
                let failed = self.tmp();
                self.emit(format!("{failed} = xor i1 {cond}, true"));
                self.trap_if(&failed, "assertion failed", line);
            }
            StmtKind::Call(name, args) if name == DISTINCT => {
                let (first, ty) = self.operand(f, &args[0]);
                let (second, _) = self.operand(f, &args[1]);
                let same = self.tmp();
                self.emit(format!("{same} = icmp eq {} {first}, {second}", ll(&ty)));
                let what = if ty == Ty::I32 { "list element" } else { "value of an arena" };
                self.trap_if(&same, &format!("two arguments of a call are the same {what}"), line);
            }
            StmtKind::Call(name, args) => {
                self.call(f, name, args, line, None);
            }
            StmtKind::Drop(place) => {
                let (ptr, ty) = self.place(f, place);
                self.emit(format!("call void {}(ptr {ptr})", drop_fn(self.types, &ty)));
            }
            StmtKind::MarkMoved(_) => {}
            StmtKind::Print(Operand::Borrow(place, _)) => {
                let (ptr, _) = self.place(f, place);
                self.emit(format!("call void @nxrt_string_print(ptr {ptr})"));
            }
            StmtKind::Print(operand) => {
                let (value, ty) = self.operand(f, operand);
                let (format, operand) = match ty {
                    Ty::I32 => ("%d\n", format!("i32 {value}")),
                    Ty::I64 => ("%lld\n", format!("i64 {value}")),
                    Ty::F64 => ("%g\n", format!("double {value}")),
                    Ty::Bool => {
                        let (yes, no) = (self.cstr("true"), self.cstr("false"));
                        let text = self.tmp();
                        self.emit(format!("{text} = select i1 {value}, ptr {yes}, ptr {no}"));
                        ("%s\n", format!("ptr {text}"))
                    }
                    _ => ("%s\n", format!("ptr {value}")),
                };
                let format = self.cstr(format);
                let out = self.tmp();
                self.emit(format!("{out} = call i32 (ptr, ...) @printf(ptr {format}, {operand})"));
            }
        }
    }

    fn assign(&mut self, f: &Function, place: &Place, rvalue: &Rvalue, line: usize) {
        // The borrow that a call returns: the local holds the address.
        if let Rvalue::Call(name, args) = rvalue {
            if self.types.fns[name].ret_mode != Mode::Own {
                let address = self.call(f, name, args, line, None).expect("a function that returns a borrow returns an address");
                self.emit(format!("store ptr {address}, ptr %l{}", place.local));
                return;
            }
        }
        // Operands are read before the destination is written, so a value
        // may be built from parts of the place it is assigned to.
        let value = match rvalue {
            Rvalue::Use(operand) => self.operand(f, operand).0,
            Rvalue::Unary(op, operand) => {
                let (value, ty) = self.operand(f, operand);
                match (op, &ty) {
                    (UnOp::Not, _) => {
                        let out = self.tmp();
                        self.emit(format!("{out} = xor i1 {value}, true"));
                        out
                    }
                    (UnOp::Neg, Ty::F64) => {
                        let out = self.tmp();
                        self.emit(format!("{out} = fneg double {value}"));
                        out
                    }
                    (UnOp::Neg, _) => self.checked("ssub", &ll(&ty), "0", &value, line),
                }
            }
            Rvalue::Binary(op, a, b) => {
                let (left, ty) = self.operand(f, a);
                let (right, _) = self.operand(f, b);
                if op.is_arith() {
                    self.arith(*op, &ty, &left, &right, line)
                } else {
                    self.compare(*op, &ty, &left, &right)
                }
            }
            Rvalue::Cast(operand, to) => {
                let (value, from) = self.operand(f, operand);
                self.cast(&value, &from, to, line)
            }
            Rvalue::Present(local) => {
                let (address, absent, tag) = (self.tmp(), self.tmp(), self.tmp());
                self.emit(format!("{address} = load ptr, ptr %l{local}"));
                self.emit(format!("{absent} = icmp eq ptr {address}, null"));
                self.emit(format!("{tag} = zext i1 {absent} to i32"));
                tag
            }
            Rvalue::Tag(source) => {
                let (ptr, ty) = self.place(f, source);
                let (tag_ptr, tag) = (self.tmp(), self.tmp());
                self.emit(format!("{tag_ptr} = getelementptr inbounds {}, ptr {ptr}, i32 0, i32 0", ll(&ty)));
                self.emit(format!("{tag} = load i32, ptr {tag_ptr}"));
                tag
            }
            Rvalue::Call(name, args) => {
                let returns_string = RUNTIME_FNS.contains(&name.as_str()) && self.types.fns[name].ret == Ty::String;
let converts = matches!(name.as_str(), "string_to_float" | "string_to_int")
                    || matches!(value_fn(name), Some("clone" | "to_string"))
                    || catches(name);
                if returns_string || converts || matches!(list_fn(name), Some("list_new" | "list_pop" | "list_remove"))
                    || matches!(arena_fn(name), Some("arena_new" | "arena_remove" | "arena_handles"))
                {
                    // The runtime writes the new string straight into the destination.
                    let (dest, _) = self.place(f, place);
                    self.call(f, name, args, line, Some(&dest));
                    return;
                }
                self.call(f, name, args, line, None).expect("the verifier checks that the call has a value")
            }
            Rvalue::Struct(_, fields) => {
                let values: Vec<(String, Ty)> = fields.iter().map(|field| self.operand(f, field)).collect();
                let (dest, dest_ty) = self.place(f, place);
                for (i, (value, ty)) in values.iter().enumerate() {
                    let field = self.tmp();
                    self.emit(format!("{field} = getelementptr inbounds {}, ptr {dest}, i32 0, i32 {i}", ll(&dest_ty)));
                    self.emit(format!("store {} {value}, ptr {field}{}", ll(ty), value_mark(ty)));
                }
                return;
            }
            Rvalue::Enum { name, variant, args } => {
                let values: Vec<(String, Ty)> = args.iter().map(|arg| self.operand(f, arg)).collect();
                let (dest, dest_ty) = self.place(f, place);
                let enum_ll = ll(&dest_ty);
                let tag = self.tmp();
                self.emit(format!("{tag} = getelementptr inbounds {enum_ll}, ptr {dest}, i32 0, i32 0"));
                self.emit(format!("store i32 {variant}, ptr {tag}"));
                if !values.is_empty() {
                    let payload = payload_ll(&self.types.enums[name].variants[*variant].1);
                    let base = self.tmp();
                    self.emit(format!("{base} = getelementptr inbounds {enum_ll}, ptr {dest}, i32 0, i32 1"));
                    for (i, (value, ty)) in values.iter().enumerate() {
                        let field = self.tmp();
                        self.emit(format!("{field} = getelementptr inbounds {payload}, ptr {base}, i32 0, i32 {i}"));
                        self.emit(format!("store {} {value}, ptr {field}{}", ll(ty), value_mark(ty)));
                    }
                }
                return;
            }
        };
        let (dest, dest_ty) = self.place(f, place);
        self.emit(format!("store {} {value}, ptr {dest}{}", ll(&dest_ty), value_mark(&dest_ty)));
    }

    fn terminator(&mut self, f: &Function, term: &Terminator) {
        match term {
            Terminator::Goto(target) => self.emit(format!("br label %bb{target}")),
            Terminator::Branch { cond, then, els } => {
                let (cond, _) = self.operand(f, cond);
                self.emit(format!("br i1 {cond}, label %bb{then}, label %bb{els}"));
            }
            Terminator::Switch { value, cases, default } => {
                let (value, ty) = self.operand(f, value);
                let t = ll(&ty);
                let mut arms = String::new();
                for (case, target) in cases {
                    let case = if ty == Ty::Bool { (*case != 0).to_string() } else { case.to_string() };
                    write!(arms, " {t} {case}, label %bb{target}").unwrap();
                }
                self.emit(format!("switch {t} {value}, label %bb{default} [{arms} ]"));
            }
            Terminator::Return(Some(Operand::Borrow(place, _))) => {
                let (address, ty) = self.place(f, place);
                if part_slot(f.ret_mode, &f.ret) {
                    let (shape, header) = (ll(&ty), self.tmp());
                    self.emit(format!("{header} = load {shape}, ptr {address}"));
                    self.emit(format!("store {shape} {header}, ptr %part"));
                    // What the caller gets is a copy of the header, and
                    // the memory must never be made larger through it,
                    // which would leave the value it came from behind.
                    // So it has a capacity below zero: -1 if it is a
                    // part, and -2 if it is a whole string or list.
                    let (cap_at, cap, part, marked) = (self.tmp(), self.tmp(), self.tmp(), self.tmp());
                    self.emit(format!("{cap_at} = getelementptr inbounds {shape}, ptr %part, i32 0, i32 2"));
                    self.emit(format!("{cap} = load i64, ptr {cap_at}"));
                    self.emit(format!("{part} = icmp slt i64 {cap}, 0"));
                    self.emit(format!("{marked} = select i1 {part}, i64 {cap}, i64 -2"));
                    self.emit(format!("store i64 {marked}, ptr {cap_at}"));
                    self.emit("ret ptr %part".into());
                } else {
                    self.emit(format!("ret ptr {address}"));
                }
            }
            Terminator::Return(Some(value)) => {
                let (value, ty) = self.operand(f, value);
                self.emit(format!("ret {} {value}", ll(&ty)));
            }
            // No borrow: `Option.None` of a function that returns `Option<&T>`.
            Terminator::Return(None) if f.ret_mode != Mode::Own => self.emit("ret ptr null".into()),
            Terminator::Return(None) => self.emit("ret void".into()),
            Terminator::Unreachable => self.emit("unreachable".into()),
        }
    }

    fn compare(&mut self, op: BinOp, ty: &Ty, a: &str, b: &str) -> String {
        let instruction = if *ty == Ty::F64 {
            let cond = match op {
                BinOp::Eq => "oeq",
                BinOp::Ne => "une",
                BinOp::Lt => "olt",
                BinOp::Le => "ole",
                BinOp::Gt => "ogt",
                _ => "oge",
            };
            format!("fcmp {cond}")
        } else {
            let cond = match op {
                BinOp::Eq => "eq",
                BinOp::Ne => "ne",
                BinOp::Lt => "slt",
                BinOp::Le => "sle",
                BinOp::Gt => "sgt",
                _ => "sge",
            };
            format!("icmp {cond}")
        };
        let out = self.tmp();
        self.emit(format!("{out} = {instruction} {} {a}, {b}", ll(ty)));
        out
    }

    /// `x * factor` for a constant factor, trapping on overflow: `x` is
    /// tested against the smallest and the largest value whose product
    /// fits. `None` if the factor does not make this simpler.
    fn times_constant(&mut self, t: &str, x: &str, factor: i128, line: usize) -> Option<String> {
        let bits = match t {
            "i32" => 32,
            "i64" => 64,
            _ => return None,
        };
        if factor == 0 || factor == 1 {
            return None;
        }
        let (min, max) = (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1);
        // The values of `x` with `min <= x * factor <= max`.
        let floor = |a: i128, b: i128| {
            let quotient = a / b;
            if a % b != 0 && (a < 0) != (b < 0) { quotient - 1 } else { quotient }
        };
        let (from, to) = if factor > 0 { (min, max) } else { (max, min) };
        let lowest = (-floor(-from, factor)).max(min);
        let highest = floor(to, factor).min(max);
        if factor > 0 {
            // Most numbers are from 0 to `highest`, which is one comparison
            // as unsigned numbers. The others are looked at again.
            let (big, low, positive, outside, value) = (self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.tmp());
            let (far, near) = (self.fresh("far"), self.fresh("near"));
            self.emit(format!("{big} = icmp ugt {t} {x}, {highest}"));
            self.emit(format!("br i1 {big}, label %{far}, label %{near}, !prof !1000009"));
            writeln!(self.body, "{far}:").unwrap();
            self.emit(format!("{low} = icmp slt {t} {x}, {lowest}"));
            self.emit(format!("{positive} = icmp sgt {t} {x}, -1"));
            self.emit(format!("{outside} = or i1 {low}, {positive}"));
            self.trap_if(&outside, "integer overflow", line);
            self.emit(format!("br label %{near}"));
            writeln!(self.body, "{near}:").unwrap();
            self.emit(format!("{value} = mul nsw {t} {x}, {factor}"));
            return Some(value);
        }
        // `x - lowest`, as an unsigned number, is at most `highest - lowest`.
        // A constant is written as the signed number with the same bits.
        let signed = |value: i128| if value > max { value - (1i128 << bits) } else { value };
        let (moved, outside, value) = (self.tmp(), self.tmp(), self.tmp());
        self.emit(format!("{moved} = sub {t} {x}, {}", signed(lowest)));
        self.emit(format!("{outside} = icmp ugt {t} {moved}, {}", signed(highest - lowest)));
        self.trap_if(&outside, "integer overflow", line);
        self.emit(format!("{value} = mul nsw {t} {x}, {factor}"));
        Some(value)
    }

    /// Integer add, subtract or multiply that traps on overflow.
    fn checked(&mut self, op: &str, t: &str, a: &str, b: &str, line: usize) -> String {
        if op == "smul" {
            // A product with a constant overflows exactly when the other
            // side is outside a range that is known here, which is one
            // comparison where the general test is a second multiply.
            let constant = |text: &str| text.parse::<i128>().ok();
            let known = match (constant(a), constant(b)) {
                (None, Some(factor)) => Some((a, factor)),
                (Some(factor), None) => Some((b, factor)),
                _ => None,
            };
            if let Some((x, factor)) = known {
                if let Some(value) = self.times_constant(t, x, factor, line) {
                    return value;
                }
            }
        }
        let (pair, value, overflow) = (self.tmp(), self.tmp(), self.tmp());
        self.emit(format!("{pair} = call {{ {t}, i1 }} @llvm.{op}.with.overflow.{t}({t} {a}, {t} {b})"));
        self.emit(format!("{value} = extractvalue {{ {t}, i1 }} {pair}, 0"));
        self.emit(format!("{overflow} = extractvalue {{ {t}, i1 }} {pair}, 1"));
        self.trap_if(&overflow, "integer overflow", line);
        value
    }

    fn arith(&mut self, op: BinOp, ty: &Ty, a: &str, b: &str, line: usize) -> String {
        let t = ll(ty);
        if *ty == Ty::F64 {
            let instruction = match op {
                BinOp::Add => "fadd",
                BinOp::Sub => "fsub",
                BinOp::Mul => "fmul",
                BinOp::Div => "fdiv",
                _ => "frem",
            };
            let out = self.tmp();
            self.emit(format!("{out} = {instruction} double {a}, {b}"));
            return out;
        }
        match op {
            BinOp::Add => self.checked("sadd", &t, a, b, line),
            BinOp::Sub => self.checked("ssub", &t, a, b, line),
            BinOp::Mul => self.checked("smul", &t, a, b, line),
            BinOp::WrapAdd | BinOp::WrapSub | BinOp::WrapMul | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => {
                let instruction = match op {
                    BinOp::WrapAdd => "add",
                    BinOp::WrapSub => "sub",
                    BinOp::WrapMul => "mul",
                    BinOp::BitAnd => "and",
                    BinOp::BitOr => "or",
                    _ => "xor",
                };
                let out = self.tmp();
                self.emit(format!("{out} = {instruction} {t} {a}, {b}"));
                out
            }
            BinOp::Shl | BinOp::Shr | BinOp::Ushr => {
                // A shift by the width or more has no meaning to the
                // processor, so it stops the program like an overflow.
                let width = if *ty == Ty::I64 { 64 } else { 32 };
                let bad = self.tmp();
                self.emit(format!("{bad} = icmp uge {t} {b}, {width}"));
                self.trap_if(&bad, "shift by a negative amount or by the width of the type or more", line);
                let instruction = match op {
                    BinOp::Shl => "shl",
                    BinOp::Shr => "ashr",
                    _ => "lshr",
                };
                let out = self.tmp();
                self.emit(format!("{out} = {instruction} {t} {a}, {b}"));
                out
            }
            _ => {
                let zero = self.tmp();
                self.emit(format!("{zero} = icmp eq {t} {b}, 0"));
                self.trap_if(&zero, "division by zero", line);
                // The most negative value divided by -1 does not fit.
                let min = if *ty == Ty::I64 { i64::MIN as i128 } else { i32::MIN as i128 };
                let (is_min, is_neg_one, overflow) = (self.tmp(), self.tmp(), self.tmp());
                self.emit(format!("{is_min} = icmp eq {t} {a}, {min}"));
                self.emit(format!("{is_neg_one} = icmp eq {t} {b}, -1"));
                self.emit(format!("{overflow} = and i1 {is_min}, {is_neg_one}"));
                self.trap_if(&overflow, "integer overflow", line);
                let out = self.tmp();
                let instruction = if op == BinOp::Div { "sdiv" } else { "srem" };
                self.emit(format!("{out} = {instruction} {t} {a}, {b}"));
                out
            }
        }
    }

    fn cast(&mut self, v: &str, from: &Ty, to: &Ty, line: usize) -> String {
        let instruction = match (from, to) {
            (from, to) if from == to => return v.to_string(),
            (Ty::I32, Ty::I64) => format!("sext i32 {v} to i64"),
            (Ty::I64, Ty::I32) => {
                let (low, high, bad) = (self.tmp(), self.tmp(), self.tmp());
                self.emit(format!("{low} = icmp slt i64 {v}, {}", i32::MIN));
                self.emit(format!("{high} = icmp sgt i64 {v}, {}", i32::MAX));
                self.emit(format!("{bad} = or i1 {low}, {high}"));
                self.trap_if(&bad, "value does not fit in i32", line);
                format!("trunc i64 {v} to i32")
            }
            (Ty::I32 | Ty::I64, Ty::F64) => format!("sitofp {} {v} to double", ll(from)),
            (Ty::F64, Ty::I32 | Ty::I64) => {
                let t = ll(to);
                format!("call {t} @llvm.fptosi.sat.{t}.f64(double {v})")
            }
            // A function value and a `Ptr` are the same address.
            (Ty::Ptr | Ty::Fn(..), Ty::Ptr | Ty::Fn(..)) => return v.to_string(),
            _ => unreachable!("the verifier rejects other casts"),
        };
        let out = self.tmp();
        self.emit(format!("{out} = {instruction}"));
        out
    }
}
