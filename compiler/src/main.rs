//! Command-line driver for the NEXUS bootstrap compiler.

use std::path::{Path, PathBuf};
use std::process::{exit, Command};

const USAGE: &str = "\
NEXUS bootstrap compiler 0.2-dev

Usage:
  nexus build <file.nx> [-o <output>]   compile to a native executable
  nexus run <file.nx>                   compile and run
  nexus test <file.nx>                  run every function named `test_...`
  nexus check <file.nx>                 type-check only
  nexus emit-ir <file.nx>               print the NEXUS IR
  nexus emit-llvm <file.nx>             print the generated LLVM IR
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(command), Some(file)) = (args.first(), args.get(1)) else {
        eprint!("{USAGE}");
        exit(2);
    };
    if !matches!(command.as_str(), "build" | "run" | "test" | "check" | "emit-ir" | "emit-llvm") {
        eprintln!("error: unknown command `{command}`\n\n{USAGE}");
        exit(2);
    }

    let src = match std::fs::read_to_string(file) {
        Ok(src) => src,
        Err(error) => {
            eprintln!("error: cannot read `{file}`: {error}");
            exit(1);
        }
    };
    let output = match nexus::compile(file, &src, command == "test") {
        Ok(output) => output,
        Err(diagnostics) => {
            eprint!("{diagnostics}");
            exit(1);
        }
    };

    match command.as_str() {
        "check" => {}
        "emit-ir" => print!("{}", output.nir),
        "emit-llvm" => print!("{}", output.llvm),
        "build" => {
            let path = match args.get(2).map(String::as_str) {
                Some("-o") => match args.get(3) {
                    Some(path) => PathBuf::from(path),
                    None => {
                        eprintln!("error: `-o` needs a path");
                        exit(2);
                    }
                },
                _ => PathBuf::from(Path::new(file).file_stem().unwrap_or_default()),
            };
            link(&output.llvm, &path);
        }
        "run" => {
            let exe = temp_exe();
            link(&output.llvm, &exe);
            let status = Command::new(&exe).status();
            let _ = std::fs::remove_file(&exe);
            match status {
                Ok(status) => exit(status.code().unwrap_or(1)),
                Err(error) => {
                    eprintln!("error: cannot run the compiled program: {error}");
                    exit(1);
                }
            }
        }
        _ => run_tests(&output),
    }
}

/// Runs each test in its own process, so that one failure does not stop
/// the others.
fn run_tests(output: &nexus::Output) {
    let exe = temp_exe();
    link(&output.llvm, &exe);
    let count = output.tests.len();
    println!("running {count} test{}", if count == 1 { "" } else { "s" });

    let mut failed = 0;
    for (index, name) in output.tests.iter().enumerate() {
        let result = Command::new(&exe).arg(index.to_string()).output();
        let passed = matches!(&result, Ok(run) if run.status.success());
        println!("test {name} ... {}", if passed { "ok" } else { "FAILED" });
        if !passed {
            failed += 1;
            match result {
                Ok(run) => {
                    let text = [run.stdout, run.stderr].concat();
                    for line in String::from_utf8_lossy(&text).lines() {
                        println!("    {line}");
                    }
                }
                Err(error) => println!("    cannot run the test: {error}"),
            }
        }
    }
    let _ = std::fs::remove_file(&exe);
    println!("\ntest result: {} passed, {failed} failed", count - failed);
    exit(if failed == 0 { 0 } else { 1 });
}

fn temp_exe() -> PathBuf {
    std::env::temp_dir().join(format!("nexus-run-{}", std::process::id()))
}

/// Writes the IR to a temporary file and has clang produce an executable.
fn link(ir: &str, output: &Path) {
    let ir_path = std::env::temp_dir().join(format!("nexus-{}.ll", std::process::id()));
    if let Err(error) = std::fs::write(&ir_path, ir) {
        eprintln!("error: cannot write `{}`: {error}", ir_path.display());
        exit(1);
    }
    let runtime_path = std::env::temp_dir().join(format!("nexus-runtime-{}.c", std::process::id()));
    if let Err(error) = std::fs::write(&runtime_path, nexus::RUNTIME_C) {
        eprintln!("error: cannot write `{}`: {error}", runtime_path.display());
        exit(1);
    }
    let result = Command::new("clang")
        .args(["-O1", "-Wno-override-module"])
        .arg(&ir_path)
        .arg(&runtime_path)
        .arg("-o")
        .arg(output)
        .status();
    let _ = std::fs::remove_file(&ir_path);
    let _ = std::fs::remove_file(&runtime_path);
    match result {
        Ok(status) if status.success() => {}
        Ok(_) => {
            eprintln!("error: clang rejected the generated code; this is a compiler bug");
            exit(1);
        }
        Err(error) => {
            eprintln!("error: cannot run `clang`: {error}");
            exit(1);
        }
    }
}
