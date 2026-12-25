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
    let files = cases("tests/testcmd");
    report("test command", files.len(), 4, run_all(&files, check_test_command));
}
