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
            link(&output, &path);
        }
        "run" => {
            let exe = temp_exe();
            link(&output, &exe);
            let status = Command::new(&exe).status();
            let _ = std::fs::remove_file(&exe);
            match status {
                Ok(status) => match status.code() {
                    Some(code) => exit(code),
                    None => {
                        eprintln!("error: the program was stopped by the system ({status}); this is a compiler bug");
                        exit(1);
                    }
                },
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
    link(output, &exe);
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

/// The directory that keeps what clang has built, so that a file that
/// has not changed is not compiled again. With the environment variable
/// `NEXUS_NO_CACHE` set, it is a directory of this run only.
fn cache_dir() -> PathBuf {
    match std::env::var_os("NEXUS_NO_CACHE") {
        Some(_) => std::env::temp_dir().join(format!("nexus-build-{}", std::process::id())),
        None => std::env::temp_dir().join("nexus-cache"),
    }
}

/// Where the result of compiling `text` is kept. The name is made of the
/// length and a hash of everything clang would read.
fn cached(text: &[&str], extension: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (text, env!("CARGO_PKG_VERSION")).hash(&mut hasher);
    let length: usize = text.iter().map(|part| part.len()).sum();
    cache_dir().join(format!("{length:x}-{:016x}.{extension}", hasher.finish()))
}

fn clang(args: &[&std::ffi::OsStr]) {
    match Command::new("clang").args(["-O2", "-Wno-override-module"]).args(args).status() {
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

/// Writes `text` to a file of the build directory, unless it is there.
fn source_file(text: &str, extension: &str) -> PathBuf {
    let path = cached(&[text], extension);
    if !path.exists() {
        if let Err(error) = std::fs::write(&path, text) {
            eprintln!("error: cannot write `{}`: {error}", path.display());
            exit(1);
        }
    }
    path
}

/// The object file of one source text: the one built earlier from the
/// same text, or a new one from clang.
fn object(text: &str, extension: &str) -> PathBuf {
    let path = cached(&[text], "o");
    if !path.exists() {
        // Built under another name first, so that a build running at the
        // same time never sees half a file.
        let partial = path.with_extension(format!("{}.o", std::process::id()));
        let source = source_file(text, extension);
        clang(&["-c".as_ref(), source.as_os_str(), "-o".as_ref(), partial.as_os_str()]);
        let _ = std::fs::rename(&partial, &path);
    }
    path
}

/// Produces an executable. Every source file of the program is its own
/// LLVM module. Only the modules whose text has changed since an earlier
/// build are compiled; the rest, and the runtime, are taken as they were
/// built then. A program that has not changed at all is only copied.
fn link(output: &nexus::Output, path: &Path) {
    let dir = cache_dir();
    if let Err(error) = std::fs::create_dir_all(&dir) {
        eprintln!("error: cannot create `{}`: {error}", dir.display());
        exit(1);
    }
    let units: Vec<&str> = output.units.iter().map(String::as_str).collect();
    let whole = cached(&[units.as_slice(), &[nexus::RUNTIME_C]].concat(), "exe");
    if std::fs::copy(&whole, path).is_err() {
        let runtime = object(nexus::RUNTIME_C, "c");
        let mut inputs: Vec<PathBuf> = match units.as_slice() {
            // One file: clang compiles and links it in one step.
            [only] => vec![source_file(only, "ll")],
            many => many.iter().map(|unit| object(unit, "ll")).collect(),
        };
        inputs.push(runtime);
        let partial = whole.with_extension(format!("{}.exe", std::process::id()));
        let mut args: Vec<&std::ffi::OsStr> = inputs.iter().map(|input| input.as_os_str()).collect();
        args.extend(["-o".as_ref(), partial.as_os_str()]);
        clang(&args);
        let _ = std::fs::rename(&partial, &whole);
        if let Err(error) = std::fs::copy(&whole, path) {
            eprintln!("error: cannot write `{}`: {error}", path.display());
            exit(1);
        }
    }
    if std::env::var_os("NEXUS_NO_CACHE").is_some() {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

