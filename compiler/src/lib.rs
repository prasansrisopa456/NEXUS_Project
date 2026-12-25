//! NEXUS bootstrap compiler: source text to LLVM IR.

pub mod ast;
pub mod check;
pub mod codegen;
pub mod diag;
pub mod lexer;
pub mod parser;

/// Compiles NEXUS source to textual LLVM IR, or returns rendered diagnostics.
pub fn compile(file: &str, src: &str) -> Result<String, String> {
    let render = |diags: &[diag::Diag]| diags.iter().map(|d| diag::render(d, file, src)).collect::<Vec<_>>().join("\n");

    let tokens = lexer::lex(src).map_err(|d| render(&[d]))?;
    let mut program = parser::parse(tokens).map_err(|d| render(&[d]))?;
    let types = check::check(&mut program).map_err(|diags| render(&diags))?;
    Ok(codegen::generate(&program, &types, src))
}
