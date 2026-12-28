//! Command-line driver for the NEXUS bootstrap compiler.

use std::path::{Path, PathBuf};
use std::io::Read;
use std::process::{exit, Command, ExitStatus, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const USAGE: &str = concat!(
    "NEXUS bootstrap compiler ",
    env!("CARGO_PKG_VERSION"),
    "

Usage:
  nexus build [file.nx] [-o <output>]   compile to a native executable
  nexus run [file.nx]                   compile and run
  nexus test [file.nx] [--timeout <s>]  run every function named `test_...`
  nexus check [file.nx]                 type-check only
  nexus emit-ir [file.nx]               print the NEXUS IR
  nexus emit-llvm [file.nx]             print the generated LLVM IR
  nexus new <name>                      make a directory with a new package
  nexus get [path[@v1.2.0]]             fetch a package, or all that `nexus.mod` requires
  nexus list                            the packages of the program and their `unsafe` code
  nexus doc [file.nx | path] [-o file]  what a package declares with `pub`, as Markdown
  nexus serve [--addr host:port]        a site with the documentation of packages, and a proxy

`NEXUS_PROXY=https://host` makes `nexus get` ask a `nexus serve` there; add `,direct`
to ask the repository after it.

Without a file, the program is the package of this directory: the
nearest `nexus.mod` here or above, which names the main file.

Options for programs that call C, after the file:
  -L <dir>    look for the libraries of `extern \"name\" fn` in <dir> too
  -I <dir>    look for the headers of `extern \"name.h\" fn` in <dir> too

A test of `nexus test` that runs for longer than 10 minutes, or than the
seconds after `--timeout`, is ended and counts as failed.
"
);

/// What the command line says about building.
#[derive(Default)]
struct Options {
    output: Option<PathBuf>,
    library_dirs: Vec<String>,
    include_dirs: Vec<String>,
    /// How long one test may run.
    timeout: Option<Duration>,
}

/// Reads the options that follow the file name.
fn options(args: &[String]) -> Options {
    let mut options = Options::default();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if arg == "--timeout" {
            let seconds = rest.next().and_then(|value| value.parse::<u64>().ok()).filter(|seconds| *seconds > 0);
            let Some(seconds) = seconds else {
                eprintln!("error: `--timeout` needs a number of seconds above 0");
                exit(2);
            };
            options.timeout = Some(Duration::from_secs(seconds));
            continue;
        }
        let (flag, joined) = match arg.get(..2) {
            Some(flag @ ("-o" | "-L" | "-I")) => (flag, &arg[2..]),
            _ => {
                eprintln!("error: unknown option `{arg}`\n\n{USAGE}");
                exit(2);
            }
        };
        // `-L dir` and `-Ldir` are the same.
        let value = match (joined.is_empty(), rest.next()) {
            (false, _) => joined.to_string(),
            (true, Some(value)) => value.clone(),
            (true, None) => {
                eprintln!("error: `{flag}` needs a path");
                exit(2);
            }
        };
        match flag {
            "-o" => options.output = Some(PathBuf::from(value)),
            "-L" => options.library_dirs.push(value),
            _ => options.include_dirs.push(value),
        }
    }
    options
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        eprint!("{USAGE}");
        exit(2);
    };
    if command == "new" {
        new_package(args.get(1));
        return;
    }
    if command == "serve" {
        // `nexus serve [--addr host:port] [--hosts a,b | any]
        // [--max-mb n] [--max-files n] [--fetches n] [--fetches-each n]
        // [--behind-proxy]`.
        let (mut address, mut hosts) = ("127.0.0.1:8080".to_string(), nexus::serve::HOSTS.to_string());
        let mut limits = nexus::serve::Limits::default();
        let fail = || -> ! {
            eprintln!("error: after `nexus serve` come `--addr <host:port>`, `--hosts <a,b>` or `--hosts any`, `--max-mb <n>`, `--max-files <n>`, `--fetches <n>`, `--fetches-each <n>`, and `--behind-proxy`\n\n{USAGE}");
            exit(2)
        };
        let mut rest = args[1..].iter();
        while let Some(flag) = rest.next() {
            if flag == "--behind-proxy" {
                limits.forwarded = true;
                continue;
            }
            let Some(value) = rest.next() else { fail() };
            let number = || value.parse::<u64>().ok().filter(|number| *number > 0).unwrap_or_else(|| fail());
            match flag.as_str() {
                "--addr" => address = value.clone(),
                "--hosts" => hosts = value.clone(),
                "--max-mb" => limits.bytes = number() * 1024 * 1024,
                "--max-files" => limits.files = number() as usize,
                "--fetches" => limits.fetches = number() as usize,
                "--fetches-each" => limits.fetches_of_one = number() as usize,
                _ => fail(),
            }
        }
        let mut server = nexus::serve::Server::new(&hosts);
        server.limits = limits;
        if let Err(message) = server.run(&address) {
            eprint!("{message}");
            exit(1);
        }
        return;
    }
    if command == "doc" {
        if let Err(message) = write_doc(&args[1..]) {
            eprint!("{message}");
            exit(1);
        }
        return;
    }
    if command == "get" || command == "list" {
        let package = match nexus::package::Package::find(Path::new(".")) {
            Some(Ok(package)) => package,
            Some(Err(message)) => {
                eprint!("{message}");
                exit(1);
            }
            None => {
                eprintln!("error: `nexus {command}` works in a package: there is no `nexus.mod` in this directory or above it");
                exit(1);
            }
        };
        let done = match command.as_str() {
            "get" => get_packages(&package, args.get(1)),
            _ => list_packages(&package),
        };
        if let Err(message) = done {
            eprint!("{message}");
            exit(1);
        }
        return;
    }
    if !matches!(command.as_str(), "build" | "run" | "test" | "check" | "emit-ir" | "emit-llvm") {
        eprintln!("error: unknown command `{command}`\n\n{USAGE}");
        exit(2);
    }
    // Without a file, the program is the package that this directory is
    // in, and starts at the file that its `nexus.mod` names.
    let named = args.get(1).filter(|arg| !arg.starts_with('-'));
    let mut program_name = None;
    let (file, rest) = match named {
        Some(file) => (file.clone(), &args[2..]),
        None => match nexus::package::Package::find(Path::new(".")) {
            Some(Ok(package)) => {
                program_name = Some(package.program_name());
                (package.dir.join(&package.main).display().to_string(), &args[1..])
            }
            Some(Err(message)) => {
                eprint!("{message}");
                exit(1);
            }
            None => {
                eprintln!("error: no file was named, and there is no `nexus.mod` in this directory or above it\n\n{USAGE}");
                exit(2);
            }
        },
    };
    let file = &file;

    let src = match std::fs::read_to_string(file) {
        Ok(src) => src,
        Err(error) => {
            eprintln!("error: cannot read `{file}`: {error}");
            exit(1);
        }
    };
    let options = options(rest);
    let output = match nexus::compile(file, &src, command == "test") {
        Ok(output) => output,
        Err(diagnostics) => {
            eprint!("{diagnostics}");
            exit(1);
        }
    };

    match command.as_str() {
        // The C compiler checks the calls of the C functions that a
        // header declares.
        "check" => check_declarations(&output, &options),
        "emit-ir" => print!("{}", output.nir),
        "emit-llvm" => print!("{}", output.llvm),
        "build" => {
            let default = || match &program_name {
                Some(name) => PathBuf::from(name),
                None => PathBuf::from(Path::new(file).file_stem().unwrap_or_default()),
            };
            let path = options.output.clone().unwrap_or_else(default);
            link(&output, &path, &options);
        }
        "run" => {
            let exe = temp_exe();
            link(&output, &exe, &options);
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
        _ => run_tests(&output, &options),
    }
}

/// `nexus get [path[@version]]`: fetches what the package requires, and
/// says of each package what in it the compiler does not check.
fn get_packages(package: &nexus::package::Package, target: Option<&String>) -> Result<(), String> {
    let fetched = nexus::fetch::get(package, target.map(|target| target.as_str()))?;
    if fetched.is_empty() {
        println!("`{}` requires no package with a version", package.path);
    }
    for one in &fetched {
        let state = if one.new { "fetched" } else { "have   " };
        println!("{state} {} {}: {}", one.path, one.version, one.unsafe_code.describe());
    }
    Ok(())
}

/// `nexus list`: the packages of the program, where each is, and what
/// in it the compiler does not check.
fn list_packages(root: &nexus::package::Package) -> Result<(), String> {
    let mut seen: Vec<std::path::PathBuf> = Vec::new();
    let mut todo = vec![(root.clone(), "this package".to_string())];
    while let Some((package, version)) = todo.pop() {
        let dir = std::fs::canonicalize(&package.dir).unwrap_or(package.dir.clone());
        if seen.contains(&dir) {
            continue;
        }
        seen.push(dir.clone());
        println!("{} ({version})\n    {}\n    {}", package.path, dir.display(), nexus::fetch::unsafe_in(&dir).describe());
        for require in &package.requires {
            let version = require.version.clone().unwrap_or("a directory".to_string());
            if !require.dir.join(nexus::package::FILE).is_file() {
                println!("{} ({version})\n    not on this machine; run `nexus get`", require.path);
                continue;
            }
            todo.push((nexus::package::Package::read(&require.dir)?, version));
        }
    }
    Ok(())
}

/// `nexus doc [file.nx | path of a required package] [-o file]`.
fn write_doc(args: &[String]) -> Result<(), String> {
    let target = args.first().filter(|arg| !arg.starts_with('-'));
    let rest = if target.is_some() { &args[1..] } else { args };
    let output = match rest {
        [] => None,
        [flag, file] if flag == "-o" => Some(file),
        _ => return Err(format!("error: after `nexus doc` comes a file or the path of a package, and `-o <file>`\n\n{USAGE}")),
    };
    let here = || match nexus::package::Package::find(Path::new(".")) {
        Some(found) => found,
        None => Err("error: `nexus doc` works in a package, or on a file: there is no `nexus.mod` in this directory or above it\n".to_string()),
    };
    let text = match target {
        None => nexus::doc::of_package(&here()?)?,
        Some(file) if file.ends_with(".nx") => nexus::doc::of_file(Path::new(file))?,
        Some(path) => {
            let package = here()?;
            let Some(require) = package.requires.iter().find(|require| require.path == *path) else {
                return Err(format!("error: `{}` does not require `{path}`\n", package.dir.join(nexus::package::FILE).display()));
            };
            if !require.dir.join(nexus::package::FILE).is_file() {
                return Err(format!("error: `{path}` is not on this machine; run `nexus get`\n"));
            }
            nexus::doc::of_package(&nexus::package::Package::read(&require.dir)?)?
        }
    };
    match output {
        Some(file) => std::fs::write(file, text).map_err(|error| format!("error: cannot write `{file}`: {error}\n")),
        None => {
            print!("{text}");
            Ok(())
        }
    }
}

/// `nexus new <name>`: a directory with a `nexus.mod` and a main file.
fn new_package(name: Option<&String>) {
    let Some(name) = name else {
        eprintln!("error: `nexus new` needs a name, as in `nexus new shop`");
        exit(2);
    };
    let dir = Path::new(name);
    let module = dir.file_name().map(|last| last.to_string_lossy().to_string()).unwrap_or_default();
    if module.is_empty() || !module.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) {
        eprintln!("error: `{name}` cannot be the name of a package; use letters, digits, `-`, and `_`");
        exit(2);
    }
    if dir.exists() {
        eprintln!("error: `{name}` already exists");
        exit(1);
    }
    let main = "fn main() {\n    print(\"Hello, NEXUS\")\n}\n";
    let written = std::fs::create_dir_all(dir)
        .and_then(|_| std::fs::write(dir.join(nexus::package::FILE), format!("module {module}\n")))
        .and_then(|_| std::fs::write(dir.join("main.nx"), main));
    if let Err(error) = written {
        eprintln!("error: cannot write `{name}`: {error}");
        exit(1);
    }
    println!("created `{name}`: run it with `cd {name}` and `nexus run`");
}

/// Runs each test in its own process, so that one failure does not stop
/// the others.
fn run_tests(output: &nexus::Output, options: &Options) {
    let exe = temp_exe();
    link(output, &exe, options);
    let count = output.tests.len();
    println!("running {count} test{}", if count == 1 { "" } else { "s" });

    let limit = options.timeout.unwrap_or(Duration::from_secs(600));
    let mut failed = 0;
    for (index, name) in output.tests.iter().enumerate() {
        let result = run_test(&exe, index, limit);
        let passed = matches!(&result, Ok((Some(status), _)) if status.success());
        println!("test {name} ... {}", if passed { "ok" } else { "FAILED" });
        if !passed {
            failed += 1;
            match result {
                Ok((status, text)) => {
                    for line in String::from_utf8_lossy(&text).lines() {
                        println!("    {line}");
                    }
                    if status.is_none() {
                        println!("    ran for longer than {} seconds and was ended", limit.as_secs());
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

/// Runs one test and gives what it printed, with what it ended with, or
/// nothing for one that was ended for running longer than `limit`.
fn run_test(exe: &Path, index: usize, limit: Duration) -> std::io::Result<(Option<ExitStatus>, Vec<u8>)> {
    let mut child = Command::new(exe).arg(index.to_string()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    // Read while it runs: a pipe that is full would stop the test.
    let (ended, ends) = mpsc::channel();
    fn drain(pipe: Option<impl Read + Send + 'static>, ended: mpsc::Sender<()>) -> Arc<Mutex<Vec<u8>>> {
        let text = Arc::new(Mutex::new(Vec::new()));
        let into = text.clone();
        std::thread::spawn(move || {
            if let Some(mut pipe) = pipe {
                let mut bytes = [0; 4096];
                while let Ok(count @ 1..) = pipe.read(&mut bytes) {
                    into.lock().unwrap().extend_from_slice(&bytes[..count]);
                }
            }
            let _ = ended.send(());
        });
        text
    }
    let readers = [drain(child.stdout.take(), ended.clone()), drain(child.stderr.take(), ended)];
    let began = Instant::now();
    let mut pause = Duration::from_micros(200);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break Some(status);
        }
        if began.elapsed() >= limit {
            child.kill()?;
            child.wait()?;
            break None;
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(10));
    };
    // A program that the test started holds the pipes open for as long
    // as it runs, which the test's end does not change: what is there
    // after a moment is what is shown.
    let until = Instant::now() + Duration::from_secs(1);
    for _ in &readers {
        if ends.recv_timeout(until.saturating_duration_since(Instant::now())).is_err() {
            break;
        }
    }
    let text = readers.map(|text| text.lock().unwrap().clone()).concat();
    Ok((status, text))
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

/// What every function of the generated code carries: a frame touches
/// each page of the stack on its way down. Without this, a frame larger
/// than the guard below a stack steps over it, and writes into the
/// stack of another task in place of stopping the program.
const PROBE: &str = if cfg!(target_os = "macos") { " \"probe-stack\"=\"__chkstk_darwin\"" } else { " \"probe-stack\"=\"inline-asm\"" };

/// The same for C files. `clang` on macOS does it without being asked.
const C_PROBE: &[&str] = if cfg!(target_os = "linux") { &["-fstack-clash-protection"] } else { &[] };

/// Where the result of compiling `text` is kept. The name is made of the
/// length and a hash of everything clang would read.
fn cached(text: &[&str], extension: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (text, env!("CARGO_PKG_VERSION"), extra_flags(), C_PROBE).hash(&mut hasher);
    let length: usize = text.iter().map(|part| part.len()).sum();
    cache_dir().join(format!("{length:x}-{:016x}.{extension}", hasher.finish()))
}

/// Options for every run of clang that compiles or links, from the
/// environment variable `NEXUS_CLANG_FLAGS`: for a build with a
/// sanitizer, such as `-fsanitize=thread`.
fn extra_flags() -> Vec<String> {
    match std::env::var("NEXUS_CLANG_FLAGS") {
        Ok(flags) => flags.split_whitespace().map(str::to_string).collect(),
        Err(_) => Vec::new(),
    }
}

/// Gives each function of an LLVM file the attributes that clang adds
/// when it compiles C and nothing adds to the generated code: `PROBE`,
/// and the one of each sanitizer asked for, without which
/// `-fsanitize=address` watches the runtime and the C files and not the
/// program.
fn mark_functions(unit: String, flags: &[String]) -> String {
    let asked: Vec<&str> = flags.iter().filter_map(|flag| flag.strip_prefix("-fsanitize=")).flat_map(|list| list.split(',')).collect();
    let sanitizers: String = [("address", " sanitize_address"), ("thread", " sanitize_thread"), ("memory", " sanitize_memory")]
        .iter()
        .filter(|(name, _)| asked.contains(name))
        .map(|(_, attribute)| *attribute)
        .collect();
    let attributes = format!("{sanitizers}{PROBE}");
    let mut marked = String::with_capacity(unit.len());
    for line in unit.lines() {
        match line.strip_suffix(" {") {
            Some(signature) if line.starts_with("define ") => {
                // Attributes come before the personality routine.
                let (signature, personality) = match signature.find(" personality ") {
                    Some(at) => signature.split_at(at),
                    None => (signature, ""),
                };
                marked.push_str(signature);
                marked.push_str(&attributes);
                marked.push_str(personality);
                marked.push_str(" {");
            }
            _ => marked.push_str(line),
        }
        marked.push('\n');
    }
    marked
}

fn clang(args: &[&std::ffi::OsStr]) {
    clang_for(args, "clang rejected the generated code; this is a compiler bug");
}

/// Runs clang, and stops with `failure` if it does not succeed.
fn clang_for(args: &[&std::ffi::OsStr], failure: &str) {
    match Command::new("clang").args(["-O2", "-Wno-override-module"]).args(C_PROBE).args(extra_flags()).args(args).status() {
        Ok(status) if status.success() => {}
        Ok(_) => {
            eprintln!("error: {failure}");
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

/// The text of a C file after the preprocessor, so that a change in a
/// file it includes is seen too.
fn preprocessed(path: &str, flags: &[String], failure: &str) -> String {
    match Command::new("clang").arg("-E").args(flags).arg(path).output() {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout).into_owned(),
        Ok(output) => {
            eprint!("{}", String::from_utf8_lossy(&output.stderr));
            eprintln!("error: {failure}");
            exit(1);
        }
        Err(error) => {
            eprintln!("error: cannot run `clang`: {error}");
            exit(1);
        }
    }
}

/// The object file of a C file of the program. It is compiled where it
/// is, so that it finds the files it includes.
fn c_object(path: &str, text: &str, flags: &[String], failure: &str) -> PathBuf {
    let object = cached(&[text, "c file", &flags.join(" ")], "o");
    if !object.exists() {
        let partial = object.with_extension(format!("{}.o", std::process::id()));
        let mut args: Vec<&std::ffi::OsStr> = flags.iter().map(|flag| flag.as_ref()).collect();
        args.extend(["-c".as_ref(), path.as_ref(), "-o".as_ref(), partial.as_os_str()]);
        clang_for(&args, failure);
        let _ = std::fs::rename(&partial, &object);
    }
    object
}

/// What `pkg-config` says for the packages of the program: the options
/// for compiling C code, and the options for linking.
fn package_flags(packages: &[String]) -> (Vec<String>, Vec<String>) {
    let ask = |kind: &str| {
        if packages.is_empty() {
            return Vec::new();
        }
        match Command::new("pkg-config").arg(kind).args(packages).output() {
            Ok(output) if output.status.success() => {
                String::from_utf8_lossy(&output.stdout).split_whitespace().map(str::to_string).collect()
            }
            Ok(output) => {
                eprint!("{}", String::from_utf8_lossy(&output.stderr));
                eprintln!("error: `pkg-config` does not know the package `{}`, which an `extern` declaration names", packages.join("`, `"));
                exit(1);
            }
            Err(error) => {
                eprintln!("error: cannot run `pkg-config`, which `extern \"pkg:...\"` needs: {error}");
                exit(1);
            }
        }
    };
    (ask("--cflags"), ask("--libs"))
}

/// Produces an executable. Every source file of the program is its own
/// LLVM module. Only the modules whose text has changed since an earlier
/// build are compiled; the rest, and the runtime, are taken as they were
/// built then. A program that has not changed at all is only copied.
/// What clang says when the code written to call C functions through
/// their headers is not accepted.
const WRONG_DECLARATION: &str = "a C function is not what its `extern` declaration says; compare the declaration with the header it names";

/// The options for the code written to call C functions.
fn shim_flags(c_flags: &[String]) -> Vec<String> {
    let mut flags = c_flags.to_vec();
    flags.extend(["-Werror=int-conversion", "-Werror=incompatible-pointer-types", "-fno-caret-diagnostics", "-fno-show-column"].map(String::from));
    flags
}

/// The name of the function that a `declare` or `define` line of LLVM
/// IR is about.
fn ir_name(line: &str) -> Option<&str> {
    if !line.starts_with("declare ") && !line.starts_with("define ") {
        return None;
    }
    let rest = &line[line.find('@')? + 1..];
    let end = match rest.strip_prefix('"') {
        Some(quoted) => quoted.find('"')? + 2,
        None => rest.find('(')?,
    };
    Some(&rest[..end])
}

/// The C code written for the program, as LLVM IR that can be put into
/// each module of the program: the C compiler has compiled it, so the
/// calls are checked and the values are passed the way C passes them,
/// and the small functions are local to the module, so that they are
/// put inline where they are called.
fn shim_ir(shim: &str, c_flags: &[String]) -> String {
    let source = source_file(shim, "c");
    let flags = shim_flags(c_flags);
    let output = Command::new("clang").args(["-O2", "-S", "-emit-llvm", "-o", "-"]).args(&flags).arg(&source).output();
    let text = match output {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout).into_owned(),
        Ok(output) => {
            eprint!("{}", String::from_utf8_lossy(&output.stderr));
            eprintln!("error: {WRONG_DECLARATION}");
            exit(1);
        }
        Err(error) => {
            eprintln!("error: cannot run `clang`: {error}");
            exit(1);
        }
    };
    let mut ir = String::new();
    for line in text.lines() {
        if ["; ModuleID", "source_filename", "target datalayout", "target triple"].iter().any(|start| line.starts_with(start)) {
            continue;
        }
        let written = ir_name(line).is_some_and(|name| name.starts_with("nxffi_") || name.starts_with("nxcb_"));
        match line.strip_prefix("define ") {
            Some(rest) if written => {
                ir.push_str("define internal ");
                ir.push_str(rest.strip_prefix("dso_local ").unwrap_or(rest));
            }
            _ => ir.push_str(line),
        }
        ir.push('\n');
    }
    ir
}

/// One module of the program with the C code written for it. A function
/// that both declare is declared once, and one that either defines is
/// not declared by the other.
fn with_shim(unit: &str, shim: &str) -> String {
    use std::collections::HashSet;
    let shim_names: HashSet<&str> = shim.lines().filter_map(ir_name).collect();
    let defined: HashSet<&str> = unit.lines().filter(|line| line.starts_with("define ")).filter_map(ir_name).collect();
    let mut out = String::with_capacity(unit.len() + shim.len());
    let is_declare = |line: &str| line.starts_with("declare ");
    for line in unit.lines().filter(|line| !(is_declare(line) && ir_name(line).is_some_and(|name| shim_names.contains(name)))) {
        out.push_str(line);
        out.push('\n');
    }
    out.push_str("\n; The C code written to call C functions.\n");
    for line in shim.lines().filter(|line| !(is_declare(line) && ir_name(line).is_some_and(|name| defined.contains(name)))) {
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn make_cache_dir() -> PathBuf {
    let dir = cache_dir();
    if let Err(error) = std::fs::create_dir_all(&dir) {
        eprintln!("error: cannot create `{}`: {error}", dir.display());
        exit(1);
    }
    dir
}

/// `nexus check`: has the C compiler read the headers and check the
/// calls written for them, without building anything.
fn check_declarations(output: &nexus::Output, options: &Options) {
    let Some(shim) = &output.shim else { return };
    let dir = make_cache_dir();
    let (package_c, _) = package_flags(&output.packages);
    let mut flags: Vec<String> = output.include_dirs.iter().chain(&options.include_dirs).map(|dir| format!("-I{dir}")).collect();
    flags.extend(package_c);
    let flags = shim_flags(&flags);
    let source = source_file(shim, "c");
    let mut args: Vec<&std::ffi::OsStr> = flags.iter().map(|flag| flag.as_ref()).collect();
    args.extend(["-fsyntax-only".as_ref(), source.as_os_str()]);
    // Before clang runs, since a failure ends the process.
    let cleanup = std::env::var_os("NEXUS_NO_CACHE").is_some();
    let status = Command::new("clang").args(&args).status();
    if cleanup {
        let _ = std::fs::remove_dir_all(&dir);
    }
    match status {
        Ok(status) if status.success() => {}
        Ok(_) => {
            eprintln!("error: {WRONG_DECLARATION}");
            exit(1);
        }
        Err(error) => {
            eprintln!("error: cannot run `clang`: {error}");
            exit(1);
        }
    }
}

fn link(output: &nexus::Output, path: &Path, options: &Options) {
    let dir = make_cache_dir();
    // The C code of the program and the libraries it names are part of
    // what the executable is made of.
    let (package_c, package_link) = package_flags(&output.packages);
    let mut c_flags: Vec<String> = output.include_dirs.iter().chain(&options.include_dirs).map(|dir| format!("-I{dir}")).collect();
    c_flags.extend(package_c);
    // The code written to call C functions goes into every module.
    let merged: Vec<String> = match &output.shim {
        Some(shim) => {
            let ir = shim_ir(shim, &c_flags);
            output.units.iter().map(|unit| with_shim(unit, &ir)).collect()
        }
        None => output.units.clone(),
    };
    let flags = extra_flags();
    let merged: Vec<String> = merged.into_iter().map(|unit| mark_functions(unit, &flags)).collect();
    let units: Vec<&str> = merged.iter().map(String::as_str).collect();
    let mut link_flags: Vec<String> = options.library_dirs.iter().map(|dir| format!("-L{dir}")).collect();
    link_flags.extend(output.link_args.iter().cloned());
    link_flags.extend(package_link);

    // (path, text after the preprocessor, options, what to say if clang rejects it)
    let mut c_files: Vec<(String, String, Vec<String>, String)> = Vec::new();
    for c_path in &output.c_sources {
        let failure = format!("clang rejected the C file `{c_path}`");
        c_files.push((c_path.clone(), preprocessed(c_path, &c_flags, &failure), c_flags.clone(), failure));
    }
    let link_text = link_flags.join(" ");
    let mut parts = units.clone();
    parts.push(nexus::RUNTIME_C);
    parts.push(nexus::TASKS_C);
    parts.extend(c_files.iter().map(|(_, text, _, _)| text.as_str()));
    parts.push(&link_text);
    let whole = cached(&parts, "exe");
    if std::fs::copy(&whole, path).is_err() {
        let runtime = object(nexus::RUNTIME_C, "c");
        let mut inputs: Vec<PathBuf> = match units.as_slice() {
            // One file: clang compiles and links it in one step.
            [only] => vec![source_file(only, "ll")],
            many => many.iter().map(|unit| object(unit, "ll")).collect(),
        };
        inputs.push(runtime);
        inputs.push(object(nexus::TASKS_C, "c"));
        for (c_path, text, flags, failure) in &c_files {
            inputs.push(c_object(c_path, text, flags, failure));
        }
        let partial = whole.with_extension(format!("{}.exe", std::process::id()));
        let mut args: Vec<&std::ffi::OsStr> = inputs.iter().map(|input| input.as_os_str()).collect();
        args.extend(link_flags.iter().map(|flag| flag.as_ref() as &std::ffi::OsStr));
        args.extend(["-o".as_ref(), partial.as_os_str()]);
        if !output.foreign {
            clang(&args);
        } else {
            clang_for(&args, "the program could not be linked; check the C functions and libraries that its `extern` declarations name");
        }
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

