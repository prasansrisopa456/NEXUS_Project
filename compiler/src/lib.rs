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

pub struct Output {
    /// NEXUS IR in text form.
    pub nir: String,
    /// LLVM IR in text form.
    pub llvm: String,
    /// Names of the test functions, when compiled as a test file.
    pub tests: Vec<String>,
}

/// C source of the runtime library, compiled together with every program.
pub const RUNTIME_C: &str = include_str!("runtime.c");

/// Compiles NEXUS source, or returns rendered diagnostics. With `tests`
/// set, the result runs the `test_` functions instead of `main`.
pub fn compile(file: &str, src: &str, tests: bool) -> Result<Output, String> {
    let render = |diags: &[diag::Diag]| diags.iter().map(|d| diag::render(d, file, src)).collect::<Vec<_>>().join("\n");

    let tokens = lexer::lex(src).map_err(|d| render(&[d]))?;
    let mut program = parser::parse(tokens).map_err(|d| render(&[d]))?;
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
        module.functions.iter().map(|f| f.name.clone()).filter(|name| name.starts_with("test_")).collect()
    } else {
        Vec::new()
    };
    let entry = if tests { llvm::Entry::Tests(&test_names) } else { llvm::Entry::Program };
    let llvm = llvm::generate(&module, &types, entry);
    Ok(Output { nir: module.to_string(), llvm, tests: test_names })
}
