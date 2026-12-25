//! Command-line driver for the NEXUS bootstrap compiler.

use std::path::{Path, PathBuf};
use std::process::{exit, Command};

const USAGE: &str = "\
NEXUS bootstrap compiler 0.1

Usage:
  nexus build <file.nx> [-o <output>]   compile to a native executable
  nexus run <file.nx>                   compile and run
  nexus check <file.nx>                 type-check only
  nexus emit-ir <file.nx>               print the generated LLVM IR
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(command), Some(file)) = (args.first(), args.get(1)) else {
        eprint!("{USAGE}");
        exit(2);
    };

    let src = match std::fs::read_to_string(file) {
        Ok(src) => src,
        Err(error) => {
            eprintln!("error: cannot read `{file}`: {error}");
            exit(1);
        }
    };
    let ir = match nexus::compile(file, &src) {
        Ok(ir) => ir,
        Err(diagnostics) => {
            eprint!("{diagnostics}");
            exit(1);
        }
    };

    match command.as_str() {
        "check" => {}
        "emit-ir" => print!("{ir}"),
        "build" => {
            let output = match args.get(2).map(String::as_str) {
                Some("-o") => match args.get(3) {
                    Some(path) => PathBuf::from(path),
                    None => {
                        eprintln!("error: `-o` needs a path");
                        exit(2);
                    }
                },
                _ => PathBuf::from(Path::new(file).file_stem().unwrap_or_default()),
            };
            link(&ir, &output);
        }
        "run" => {
            let output = std::env::temp_dir().join(format!("nexus-run-{}", std::process::id()));
            link(&ir, &output);
            let status = Command::new(&output).status();
            let _ = std::fs::remove_file(&output);
            match status {
                Ok(status) => exit(status.code().unwrap_or(1)),
                Err(error) => {
                    eprintln!("error: cannot run the compiled program: {error}");
                    exit(1);
                }
            }
        }
        other => {
            eprintln!("error: unknown command `{other}`\n\n{USAGE}");
            exit(2);
        }
    }
}

/// Writes the IR to a temporary file and has clang produce an executable.
fn link(ir: &str, output: &Path) {
    let ir_path = std::env::temp_dir().join(format!("nexus-{}.ll", std::process::id()));
    if let Err(error) = std::fs::write(&ir_path, ir) {
        eprintln!("error: cannot write `{}`: {error}", ir_path.display());
        exit(1);
    }
    let result = Command::new("clang")
        .args(["-O1", "-Wno-override-module", "-x", "ir"])
        .arg(&ir_path)
        .arg("-o")
        .arg(output)
        .status();
    let _ = std::fs::remove_file(&ir_path);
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
