//! Runs every program in `tests/run` and `tests/errors`.
//!
//! Directives are comments inside the test file:
//!   `// expect: text`  one line of expected standard output, in order
//!   `// exit: N`       expected exit code (default 0)
//!   `// panic: text`   the program must panic with this message
//!   `// error: text`   the compiler must reject the file with this message

use std::path::{Path, PathBuf};
use std::process::Command;

fn cases(dir: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join(dir);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", root.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "nx"))
        .collect();
    files.sort();
    files
}

fn directives(src: &str, key: &str) -> Vec<String> {
    let prefix = format!("// {key}:");
    src.lines()
        .filter_map(|line| line.trim_start().strip_prefix(&prefix))
        .map(|rest| rest.strip_prefix(' ').unwrap_or(rest).to_string())
        .collect()
}

fn nexus(command: &str, file: &Path) -> (String, String, i32) {
    // The leak check makes a program fail if it exits with heap memory still allocated.
    let output =
        Command::new(env!("CARGO_BIN_EXE_nexus")).arg(command).arg(file).env("NEXUS_LEAK_CHECK", "1").output().unwrap();
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
        output.status.code().unwrap_or(-1),
    )
}

fn report(kind: &str, total: usize, minimum: usize, failures: Vec<String>) {
    assert!(failures.is_empty(), "{} of {total} {kind} tests failed:\n\n{}", failures.len(), failures.join("\n"));
    assert!(total >= minimum, "expected at least {minimum} {kind} tests, found {total}");
}

/// Applies `check` to every file on a few threads and collects the failures.
fn run_all(files: &[PathBuf], check: fn(&Path) -> Option<String>) -> Vec<String> {
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = files.len().div_ceil(workers).max(1);
    std::thread::scope(|scope| {
        let handles: Vec<_> = files
            .chunks(chunk)
            .map(|group| scope.spawn(move || group.iter().filter_map(|file| check(file)).collect::<Vec<_>>()))
            .collect();
        handles.into_iter().flat_map(|handle| handle.join().unwrap()).collect()
    })
}

fn check_run(file: &Path) -> Option<String> {
    let src = std::fs::read_to_string(file).unwrap();
    let name = file.file_name().unwrap().to_string_lossy();
    let expected: String = directives(&src, "expect").iter().map(|line| format!("{line}\n")).collect();
    let panic = directives(&src, "panic");
    let exit = match directives(&src, "exit").first() {
        Some(code) => code.trim().parse().unwrap(),
        None if panic.is_empty() => 0,
        None => 101,
    };

    let (stdout, stderr, code) = nexus("run", file);
    if stdout != expected {
        Some(format!("{name}: expected output\n{expected}--- got\n{stdout}{stderr}"))
    } else if code != exit {
        Some(format!("{name}: expected exit code {exit}, got {code}\n{stderr}"))
    } else {
        let missing = panic.iter().find(|text| !stderr.contains(text.as_str()))?;
        Some(format!("{name}: expected panic `{missing}`, got\n{stderr}"))
    }
}

fn check_error(file: &Path) -> Option<String> {
    let src = std::fs::read_to_string(file).unwrap();
    let name = file.file_name().unwrap().to_string_lossy();
    let expected = directives(&src, "error");
    if expected.is_empty() {
        return Some(format!("{name} has no `// error:` directive"));
    }
    let (_, stderr, code) = nexus("check", file);
    if code != 1 {
        return Some(format!("{name}: expected a compile error, but the exit code was {code}\n{stderr}"));
    }
    let missing = expected.iter().find(|text| !stderr.contains(text.as_str()))?;
    Some(format!("{name}: expected error `{missing}`, got\n{stderr}"))
}

#[test]
fn programs_run_with_expected_output() {
    let files = cases("tests/run");
    report("run", files.len(), 50, run_all(&files, check_run));
}

#[test]
fn invalid_programs_are_rejected() {
    let files = cases("tests/errors");
    report("error", files.len(), 50, run_all(&files, check_error));
}

#[test]
fn examples_run_with_expected_output() {
    let files = cases("examples");
    report("example", files.len(), 3, run_all(&files, check_run));
}

/// The hash map and the JSON parser written in NEXUS, which v0.2 has to
/// be able to express. The files with expected output are programs; the
/// others are the modules they import.
#[test]
fn json_and_hash_map_programs_run() {
    let files: Vec<PathBuf> = cases("examples/json")
        .into_iter()
        .filter(|file| !directives(&std::fs::read_to_string(file).unwrap(), "expect").is_empty())
        .collect();
    report("JSON and hash map", files.len(), 3, run_all(&files, check_run));
}

/// A program made of several files: `tests/modules/<case>/main.nx` and
/// the modules it imports. A main file with `// error:` directives must
/// be rejected; any other is run.
fn check_module_program(dir: &Path) -> Option<String> {
    let main = dir.join("main.nx");
    let src = std::fs::read_to_string(&main).unwrap_or_else(|e| panic!("cannot read {}: {e}", main.display()));
    let result = if directives(&src, "error").is_empty() { check_run(&main) } else { check_error(&main) };
    result.map(|failure| format!("{}/{failure}", dir.file_name().unwrap().to_string_lossy()))
}

#[test]
fn programs_with_modules_behave() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("tests/modules");
    let mut dirs: Vec<PathBuf> =
        std::fs::read_dir(&root).unwrap().map(|entry| entry.unwrap().path()).filter(|path| path.is_dir()).collect();
    dirs.sort();
    report("module", dirs.len(), 20, run_all(&dirs, check_module_program));
}

/// `nexus test`: every `// expect:` line must appear in the output, and
/// the exit code must match `// exit:` (default 0).
fn check_test_command(file: &Path) -> Option<String> {
    let src = std::fs::read_to_string(file).unwrap();
    let name = file.file_name().unwrap().to_string_lossy();
    let exit: i32 = directives(&src, "exit").first().map_or(0, |code| code.trim().parse().unwrap());
    let (stdout, stderr, code) = nexus("test", file);
    let output = format!("{stdout}{stderr}");
    if code != exit {
        return Some(format!("{name}: expected exit code {exit}, got {code}\n{output}"));
    }
    let missing = directives(&src, "expect").into_iter().find(|text| !output.contains(text.as_str()))?;
    Some(format!("{name}: expected `{missing}` in the output, got\n{output}"))
}

#[test]
fn test_command_reports_results() {
    let mut files = cases("tests/testcmd");
    // A test file with modules: their tests run as well.
    files.push(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("tests/testcmd/with_modules/main.nx"));
    report("test command", files.len(), 5, run_all(&files, check_test_command));
}

/// A build keeps one object file for every source file. After a change
/// to one file, only that file is compiled again.
#[test]
fn changed_file_is_the_only_one_compiled_again() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let work = std::env::temp_dir().join(format!("nexus-incremental-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    let (sources, cache) = (work.join("src"), work.join("tmp"));
    std::fs::create_dir_all(&sources).unwrap();
    std::fs::create_dir_all(&cache).unwrap();
    for name in ["json_demo.nx", "json.nx", "map.nx"] {
        std::fs::copy(root.join("examples/json").join(name), sources.join(name)).unwrap();
    }
    let build = || {
        let status = Command::new(env!("CARGO_BIN_EXE_nexus"))
            .args(["build", "json_demo.nx", "-o", "demo"])
            .current_dir(&sources)
            .env("TMPDIR", &cache)
            .env_remove("NEXUS_NO_CACHE")
            .status()
            .unwrap();
        assert!(status.success(), "the build failed");
        let objects = std::fs::read_dir(cache.join("nexus-cache")).unwrap();
        objects.filter(|entry| entry.as_ref().unwrap().path().extension().is_some_and(|ext| ext == "o")).count()
    };
    // Three source files and the runtime.
    assert_eq!(build(), 4);
    assert_eq!(build(), 4, "a build with no change compiled something");
    let map = sources.join("map.nx");
    let text = std::fs::read_to_string(&map).unwrap();
    std::fs::write(&map, format!("{text}\nfn added_later() -> i32 {{\n    1\n}}\n")).unwrap();
    assert_eq!(build(), 5, "a change to one file must compile exactly that file again");
    let output = Command::new(sources.join("demo")).output().unwrap();
    assert!(output.status.success(), "the program built after the change failed");
    let _ = std::fs::remove_dir_all(&work);
}

/// A library can be found in four ways: by a directory given with `-L`,
/// by the path of its file, by `pkg-config`, and, for its header, by a
/// directory given with `-I`.
#[test]
fn libraries_are_found() {
    use std::os::unix::fs::PermissionsExt;
    let work = std::env::temp_dir().join(format!("nexus-libraries-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    let (sources, native, tools) = (work.join("src"), work.join("src/native"), work.join("tools"));
    std::fs::create_dir_all(&native).unwrap();
    std::fs::create_dir_all(&tools).unwrap();

    // A library `libthing.a` with one function, and its header.
    std::fs::write(native.join("thing.c"), "#include \"thing.h\"\nlong thing_double(short value) { return value * 2L; }\n").unwrap();
    std::fs::write(native.join("thing.h"), "long thing_double(short value);\n").unwrap();
    let run = |program: &str, args: &[&str]| {
        let status = Command::new(program).args(args).current_dir(&native).status().unwrap();
        assert!(status.success(), "`{program}` failed");
    };
    run("clang", &["-c", "thing.c", "-o", "thing.o"]);
    run("ar", &["rcs", "libthing.a", "thing.o"]);

    // A `pkg-config` that knows one package, `thing`.
    let script = format!(
        "#!/bin/sh\ncase \"$1 $2\" in\n  \"--cflags thing\") echo \"-I{0}\" ;;\n  \"--libs thing\") echo \"-L{0} -lthing\" ;;\n  *) exit 1 ;;\nesac\n",
        native.display()
    );
    let pkg_config = tools.join("pkg-config");
    std::fs::write(&pkg_config, script).unwrap();
    std::fs::set_permissions(&pkg_config, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", tools.display(), std::env::var("PATH").unwrap_or_default());

    let program = |declaration: &str| format!("{declaration} fn thing_double(value: i32) -> i64\n\nfn main() {{\n    print(unsafe {{ thing_double(21) }})\n}}\n");
    let build = |name: &str, declaration: &str, options: &[&str]| {
        let file = format!("{name}.nx");
        std::fs::write(sources.join(&file), program(declaration)).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_nexus"))
            .arg("run")
            .arg(&file)
            .args(options)
            .current_dir(&sources)
            .env("PATH", &path)
            .output()
            .unwrap();
        (String::from_utf8_lossy(&output.stdout).into_owned(), String::from_utf8_lossy(&output.stderr).into_owned())
    };

    let native_dir = native.display().to_string();
    assert_eq!(build("by_directory", "extern \"thing\"", &["-L", &native_dir]).0, "42\n");
    assert_eq!(build("by_file", "extern \"native/libthing.a\"", &[]).0, "42\n");
    assert_eq!(build("by_package", "extern \"pkg:thing\" \"thing.h\"", &[]).0, "42\n");
    assert_eq!(build("by_header", "extern \"native/libthing.a\" \"thing.h\"", &[&format!("-I{native_dir}")]).0, "42\n");

    // Without the directory, the library is not found, and the build says so.
    let (stdout, stderr) = build("not_found", "extern \"thing\"", &[]);
    assert_eq!(stdout, "");
    assert!(stderr.contains("the program could not be linked"), "unexpected message:\n{stderr}");
    // A package that `pkg-config` does not know.
    let (_, stderr) = build("no_package", "extern \"pkg:nothing\"", &[]);
    assert!(stderr.contains("`pkg-config` does not know the package `nothing`"), "unexpected message:\n{stderr}");
    let _ = std::fs::remove_dir_all(&work);
}
