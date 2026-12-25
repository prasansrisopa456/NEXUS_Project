//! NEXUS bootstrap compiler.
//!
//! Pipeline: source text -> tokens -> syntax tree -> checked syntax tree
//! -> NIR -> ownership analysis -> LLVM IR. The NIR is verified before and
//! after the ownership analysis.

pub mod ast;
pub mod check;
pub mod diag;
pub mod lexer;
pub mod llvm;
pub mod lower;
pub mod nir;
pub mod own;
pub mod parser;
pub mod verify;

use std::path::Path;

pub struct Output {
    /// NEXUS IR in text form.
    pub nir: String,
    /// LLVM IR in text form.
    pub llvm: String,
    /// The same program as one LLVM module per source file, main file
    /// first. A build compiles each one on its own.
    pub units: Vec<String>,
    /// Names of the test functions, when compiled as a test file.
    pub tests: Vec<String>,
}

/// C source of the runtime library, compiled together with every program.
pub const RUNTIME_C: &str = include_str!("runtime.c");

/// The main file and every module it imports, parsed into one program.
struct Sources {
    program: ast::Program,
    /// File names, main file first.
    files: Vec<String>,
    /// The text of every file, joined by `diag::FILE_SEPARATOR`. Spans
    /// are offsets into it.
    text: String,
}

/// Parses the main file and loads its imports. `import a.b` names the
/// file `a/b.nx` in the directory of the main file.
fn load(file: &str, src: &str) -> Result<Sources, String> {
    let dir = Path::new(file).parent().unwrap_or(Path::new("")).to_path_buf();
    let canonical = |path: &Path| std::fs::canonicalize(path).unwrap_or(path.to_path_buf());
    let mut sources = Sources { program: ast::Program::default(), files: vec![file.to_string()], text: src.to_string() };
    let mut paths = vec![canonical(Path::new(file))];
    sources.program.modules.push(ast::Module::default());

    let mut index = 0;
    let mut start = 0;
    while index < sources.files.len() {
        let end = sources.text[start..].find(diag::FILE_SEPARATOR).map_or(sources.text.len(), |i| start + i);
        let shift = |d: diag::Diag| diag::Diag { msg: d.msg, span: diag::Span::new(d.span.start + start, d.span.end + start) };
        let parsed = lexer::lex(&sources.text[start..end]).map_err(shift).and_then(|mut tokens| {
            for token in &mut tokens {
                token.span = diag::Span::new(token.span.start + start, token.span.end + start);
            }
            parser::parse(tokens)
        });
        let mut parsed = parsed.map_err(|d| diag::render(&d, &sources.files, &sources.text))?;

        for import in &parsed.imports {
            let path = dir.join(format!("{}.nx", import.path.replace('.', "/")));
            let position = match paths.iter().position(|known| *known == canonical(&path)) {
                Some(position) => position,
                None => {
                    let fail = |msg: String| diag::render(&diag::Diag { msg, span: import.span }, &sources.files, &sources.text);
                    let text = std::fs::read_to_string(&path)
                        .map_err(|_| fail(format!("cannot find module `{}`: there is no file `{}`", import.path, path.display())))?;
                    if text.contains(diag::FILE_SEPARATOR) {
                        return Err(fail(format!("module `{}` is not a text file", import.path)));
                    }
                    sources.text.push(diag::FILE_SEPARATOR);
                    sources.text.push_str(&text);
                    sources.files.push(path.display().to_string());
                    sources.program.modules.push(ast::Module { name: import.path.clone(), imports: Vec::new() });
                    paths.push(canonical(&path));
                    paths.len() - 1
                }
            };
            if position == 0 {
                let msg = format!("`{}` is the program's main file and cannot be imported", import.path);
                return Err(diag::render(&diag::Diag { msg, span: import.span }, &sources.files, &sources.text));
            }
            let last = import.path.rsplit('.').next().unwrap_or(&import.path).to_string();
            let qualifier = import.alias.clone().unwrap_or(last);
            let import = ast::ImportRef { module: position, qualifier, public: import.public, span: import.span };
            sources.program.modules[index].imports.push(import);
        }
        for item in &mut parsed.items {
            match item {
                ast::Item::Fn(decl) => decl.module = index,
                ast::Item::Struct(decl) => decl.module = index,
                ast::Item::Enum(decl) => decl.module = index,
                ast::Item::Trait(decl) => decl.module = index,
                ast::Item::Impl(decl) => {
                    decl.module = index;
                    decl.methods.iter_mut().for_each(|method| method.module = index);
                }
            }
        }
        sources.program.items.append(&mut parsed.items);
        start = end + 1;
        index += 1;
    }
    Ok(sources)
}

/// Compiles the NEXUS program whose main file is `file`, with the text
/// `src`, or returns rendered diagnostics. Imported modules are read from disk. With `tests`
/// set, the result runs the `test_` functions instead of `main`.
pub fn compile(file: &str, src: &str, tests: bool) -> Result<Output, String> {
    let Sources { mut program, files, text } = load(file, src)?;
    let module_names: Vec<String> = program.modules.iter().map(|module| module.name.clone()).collect();
    let src = text.as_str();
    let render = |diags: &[diag::Diag]| diags.iter().map(|d| diag::render(d, &files, src)).collect::<Vec<_>>().join("\n");

    let checked = check::check(&mut program, tests).map_err(|diags| render(&diags))?;
    let types = checked.types;

    // Generic functions are analysed once with their type parameters left
    // open, where a parameter counts as a type that owns memory. A generic
    // function that passes is safe for every type it is used with.
    let (generic_program, generic_types) = checked.generic;
    let (mut generic_module, diags) = lower::lower(&generic_program, &generic_types, src);
    if !diags.is_empty() {
        return Err(render(&diags));
    }
    let diags = own::analyze(&mut generic_module, &generic_types, src);
    if !diags.is_empty() {
        return Err(render(&diags));
    }

    let internal_error = |problems: Vec<String>| {
        format!("internal compiler error: the generated IR is invalid. Please report this.\n  {}\n", problems.join("\n  "))
    };

    let (mut module, diags) = lower::lower(&program, &types, src);
    if !diags.is_empty() {
        return Err(render(&diags));
    }
    let problems = verify::verify(&module, &types);
    if !problems.is_empty() {
        return Err(internal_error(problems));
    }

    let diags = own::analyze(&mut module, &types, src);
    if !diags.is_empty() {
        return Err(render(&diags));
    }
    let problems = verify::verify(&module, &types);
    if !problems.is_empty() {
        return Err(internal_error(problems));
    }

    let test_names: Vec<String> = if tests {
        module.functions.iter().map(|f| f.name.clone()).filter(|name| check::is_test_name(name)).collect()
    } else {
        Vec::new()
    };
    let entry = if tests { llvm::Entry::Tests(&test_names) } else { llvm::Entry::Program };
    let llvm = llvm::generate(&module, &types, entry, &files);
    let entry = if tests { llvm::Entry::Tests(&test_names) } else { llvm::Entry::Program };
    let units = llvm::generate_units(&module, &types, entry, &files, &module_names);
    Ok(Output { nir: module.to_string(), llvm, units, tests: test_names })
}
