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
    nexus_with(command, file, &[])
}

fn nexus_with(command: &str, file: &Path, options: &[&str]) -> (String, String, i32) {
    // The leak check makes a program fail if it exits with heap memory still allocated.
    let output =
        Command::new(env!("CARGO_BIN_EXE_nexus")).arg(command).arg(file).args(options).env("NEXUS_LEAK_CHECK", "1").output().unwrap();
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
    check_run_with(file, &[])
}

fn check_quick_run(file: &Path) -> Option<String> {
    check_run_with(file, &["--quick"])
}

fn check_run_with(file: &Path, options: &[&str]) -> Option<String> {
    let src = std::fs::read_to_string(file).unwrap();
    let name = file.file_name().unwrap().to_string_lossy();
    let expected: String = directives(&src, "expect").iter().map(|line| format!("{line}\n")).collect();
    let panic = directives(&src, "panic");
    let exit = match directives(&src, "exit").first() {
        Some(code) => code.trim().parse().unwrap(),
        None if panic.is_empty() => 0,
        None => 101,
    };

    let (stdout, stderr, code) = nexus_with("run", file, options);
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

/// A program built with `--quick`, which leaves the optimization out, does
/// what it does without: it prints the same, fails with the same message,
/// and releases its memory.
#[test]
fn quick_builds_do_the_same() {
    let mut files = cases("tests/run");
    files.extend(cases("examples"));
    report("quick", files.len(), 50, run_all(&files, check_quick_run));
}

/// A file with a very large program is compiled in several parts. What one
/// part has, another uses: functions, values of a struct with a `Drop`,
/// functions as values, and instances of a generic function. The program
/// is the same however many parts are compiled at once.
#[test]
fn a_large_file_is_compiled_in_parts() {
    let work = std::env::temp_dir().join(format!("nexus-large-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    const COUNT: usize = 700;
    let mut program = String::from(
        "struct Held { name: String, n: i64 }\n\nimpl Drop for Held {\n    fn drop(self: &mut Held) {\n        assert(string_len(&self.name) > 0)\n    }\n}\n\nfn twice<T>(value: &T, work: fn(&T) -> i64) -> i64 {\n    work(value) + work(value)\n}\n\n",
    );
    for i in 0..COUNT {
        // Each calls the one that is half the file away, in another part.
        let next = (i + COUNT / 2) % COUNT;
        program.push_str(&format!(
            "fn number{i}(held: &Held) -> i64 {{\n    held.n + {i}\n}}\n\nfn step{i}(held: Held, left: i32) -> List<Held> {{\n    let mut all: List<Held> = list_new()\n    let sum = twice(&held, number{next})\n    if left > 0 {{\n        let mut more = step{next}(Held {{ name: string_from(\"part {i}\"), n: sum }}, left - 1)\n        while list_len(&more) > 0 {{\n            list_push(&mut all, list_pop(&mut more))\n        }}\n    }}\n    list_push(&mut all, held)\n    all\n}}\n\n"
        ));
    }
    program.push_str(&format!(
        "fn fail(list: &List<Held>) -> i64 {{\n    let past = list[list_len(list)].n\n    past\n}}\n\nfn main() {{\n    let all = step0(Held {{ name: string_from(\"first\"), n: 1 }}, 3)\n    let mut sum: i64 = 0\n    for held in &all {{ sum += held.n }}\n    print(list_len(&all))\n    print(sum)\n    print(&all[0].name)\n    fail(&all)\n}}\n"
    ));
    // The values are 1, 2 * (1 + 350), 2 * (702 + 0), and 2 * (1404 + 350).
    let expected = format!("4\n{}\npart 0\n", 1 + 702 + 1404 + 3508);
    let line = program.lines().position(|line| line.contains("list[list_len(list)]")).unwrap() + 1;

    for (jobs, options) in [("1", &[][..]), ("8", &[]), ("8", &["--quick"])] {
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("large.nx"), &program).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_nexus"))
            .args(["run", "large.nx"])
            .args(options)
            .current_dir(&work)
            .env("TMPDIR", &work)
            .env("NEXUS_JOBS", jobs)
            .env_remove("NEXUS_NO_CACHE")
            .output()
            .unwrap();
        let (stdout, stderr) = (String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        assert_eq!(stdout, expected, "{stderr}");
        assert!(output.status.code() == Some(101) && stderr.contains(&format!("list index out of range (line {line})")), "{stderr}");
        let parts = std::fs::read_dir(work.join("nexus-cache")).unwrap().filter(|entry| entry.as_ref().unwrap().path().extension().is_some_and(|end| end == "ll")).count();
        assert!(parts > 1, "the file was compiled in one part");
    }
    std::fs::remove_dir_all(&work).unwrap();
}

/// Tasks have stacks of their own and share as many threads as there are
/// processors (`tasks.c`), unless NEXUS_TASKS is 0. A program that waits in every way the library has
/// prints what it prints with threads, and many tasks that wait are not
/// many threads.
#[test]
fn tasks_that_share_threads_wait_as_threads_do() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let file = root.join("tests/run/tasks_wait_in_every_way.nx");
    let expected: String = directives(&std::fs::read_to_string(&file).unwrap(), "expect").iter().map(|line| format!("{line}\n")).collect();
    // One worker, two, and one for each processor.
    for workers in ["1", "2", ""] {
        let output = Command::new(env!("CARGO_BIN_EXE_nexus")).arg("run").arg(&file).env("NEXUS_LEAK_CHECK", "1").env_remove("NEXUS_TASKS").env("NEXUS_TASK_WORKERS", workers).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), expected, "{}", String::from_utf8_lossy(&output.stderr));
        assert!(output.status.success());
    }

    // 500, so that a mistake that gives each task a thread again does
    // no harm to the machine.
    let scratch = std::env::temp_dir().join(format!("nexus-tasks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    let program = "import \"std/os\"\nimport \"std/task\"\nimport \"std/time\"\n\nfn nap(n: i32) {\n    time.sleep(3 * time.SECOND)\n}\n\nfn main() {\n    let group = task.group()\n    let count = match string_to_int(&os.env_or(\"NAPS\", \"\")) {\n        Option.Some(count) => count as i32,\n        Option.None => 0,\n    }\n    for i in 0..count { assert(task.start_with(&group, i, nap)) }\n    task.wait(&group)\n}\n";
    std::fs::write(scratch.join("many.nx"), program).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_nexus")).args(["build", "many.nx", "-o", "many"]).current_dir(&scratch).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let napping = |tasks: Option<&str>, naps: &str| {
        let mut command = Command::new(scratch.join("many"));
        match tasks {
            Some(tasks) => command.env("NEXUS_TASKS", tasks),
            None => command.env_remove("NEXUS_TASKS"),
        };
        let mut child = command.env("NEXUS_TASK_WORKERS", "4").env("NAPS", naps).spawn().unwrap();
        // All are asleep long before this, and awake again long after.
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let threads = threads_of(child.id());
        assert!(child.wait().unwrap().success());
        threads
    };
    // The first thread, the one that watches, and the workers.
    let threads = napping(None, "500");
    assert!((2..10).contains(&threads), "500 tasks that wait run on {threads} threads");
    // And the way back: each task a thread, and the first.
    let threads = napping(Some("0"), "20");
    assert_eq!(threads, 21, "with NEXUS_TASKS=0, 20 tasks run on {threads} threads");

    // Tasks that compute, or block in C, do not stop the others, and none
    // of many that ask for one lock is forgotten in the line.
    for name in ["compute", "one_lock"] {
        let file = root.join(format!("tests/tasks/{name}.nx"));
        let built = Command::new(env!("CARGO_BIN_EXE_nexus")).arg("build").arg(&file).args(["-o", name]).current_dir(&scratch).output().unwrap();
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        let expected: String = directives(&std::fs::read_to_string(&file).unwrap(), "expect").iter().map(|line| format!("{line}\n")).collect();
        for workers in ["2", ""] {
            let output = Command::new(scratch.join(name)).env("NEXUS_LEAK_CHECK", "1").env_remove("NEXUS_TASKS").env("NEXUS_TASK_WORKERS", workers).output().unwrap();
            assert_eq!(String::from_utf8_lossy(&output.stdout), expected, "{}", String::from_utf8_lossy(&output.stderr));
            assert!(output.status.success());
        }
    }

    // What only tasks that share threads must do for each other, with
    // fewer descriptors allowed than there are tasks on one socket.
    let file = root.join("tests/tasks/take_turns.nx");
    let built = Command::new(env!("CARGO_BIN_EXE_nexus")).arg("build").arg(&file).args(["-o", "turns"]).current_dir(&scratch).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let expected: String = directives(&std::fs::read_to_string(&file).unwrap(), "expect").iter().map(|line| format!("{line}\n")).collect();
    // The order in which tasks were started is that in which they come to
    // a lock, or wake, only if they share one thread.
    let ordered = |line: &&str| !line.contains("order");
    for workers in ["1", "2", ""] {
        let output = Command::new("sh").args(["-c", "ulimit -n 64 && exec ./turns"]).current_dir(&scratch).env("NEXUS_LEAK_CHECK", "1").env_remove("NEXUS_TASKS").env("NEXUS_TASK_WORKERS", workers).output().unwrap();
        let (printed, errors) = (String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        if workers == "1" {
            assert_eq!(printed, expected, "{errors}");
        } else {
            assert_eq!(printed.lines().filter(ordered).collect::<Vec<_>>(), expected.lines().filter(ordered).collect::<Vec<_>>(), "{workers} workers: {errors}");
        }
        assert!(output.status.success());
    }

    // How long letting go of a lock takes with a long line for it. On
    // Linux only: 8,000 threads, which a fault here could make of the
    // tasks, are not to be asked of a Mac. Not with a sanitizer, under
    // which each task costs many times as much.
    let sanitized = std::env::var("NEXUS_CLANG_FLAGS").is_ok_and(|flags| flags.contains("fsanitize"));
    if cfg!(target_os = "linux") && !sanitized {
        let file = root.join("tests/tasks/long_line.nx");
        let built = Command::new(env!("CARGO_BIN_EXE_nexus")).arg("build").arg(&file).args(["-o", "line"]).current_dir(&scratch).output().unwrap();
        assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
        let output = Command::new(scratch.join("line")).env_remove("NEXUS_TASKS").output().unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "the line for the lock emptied at once\n", "{}", String::from_utf8_lossy(&output.stderr));
    }
    std::fs::remove_dir_all(&scratch).unwrap();
}

/// How many threads a process has now.
fn threads_of(process: u32) -> usize {
    if cfg!(target_os = "linux") {
        return std::fs::read_dir(format!("/proc/{process}/task")).unwrap().count();
    }
    let output = Command::new("ps").args(["-M", "-p", &process.to_string()]).output().unwrap();
    // A line of headings, then one for each thread.
    String::from_utf8_lossy(&output.stdout).lines().count().saturating_sub(1)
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

/// Runs the compiler in `dir` with the arguments, and gives its output
/// and exit code.
fn nexus_in(dir: &Path, args: &[&str]) -> (String, i32) {
    let output = Command::new(env!("CARGO_BIN_EXE_nexus")).args(args).current_dir(dir).env("NEXUS_LEAK_CHECK", "1").output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    (text, output.status.code().unwrap_or(-1))
}

/// A sanitizer asked for with `NEXUS_CLANG_FLAGS` checks the code that
/// NEXUS generates, not only the runtime: a read past the end of a list
/// by that code is reported. Needs the runtime of `AddressSanitizer`,
/// which comes with `clang`.
#[test]
fn a_sanitizer_checks_the_generated_code() {
    let scratch = std::env::temp_dir().join(format!("nexus-sanitizer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    let program = "fn main() {\n    let mut all: List<i64> = list_new()\n    list_push(&mut all, 7)\n    let beyond: i64 = unsafe { ptr_get(ptr_offset(list_ptr(&all), 800 * 8)) }\n    print(beyond != 12345)\n}\n";
    std::fs::write(scratch.join("past.nx"), program).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_nexus")).args(["run", "past.nx"]).current_dir(&scratch).env("NEXUS_CLANG_FLAGS", "-fsanitize=address").output().unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success() && said.contains("heap-buffer-overflow"), "the read was not reported: {said}");
    std::fs::remove_dir_all(&scratch).unwrap();
}

/// A task that runs out of stack stops the program. A frame larger than
/// the guard below a stack would step over it into the stack of another
/// task and change what is there, so every function touches each page of
/// its frame on the way down.
#[test]
fn a_large_frame_does_not_step_into_the_stack_of_another_task() {
    let letters = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let each = |text: &dyn Fn(String) -> String| letters.iter().flat_map(|x| letters.iter().map(move |y| format!("{x}.{y}"))).map(text).collect::<String>();
    // 402 values of 512 bytes: a frame of 200 KB.
    let locals = |text: &dyn Fn(usize) -> String| (0..402).map(text).collect::<String>();
    let fields = letters.map(|name| format!("{name}: i64")).join(", ");
    let inner = letters.map(|name| format!("{name}: A")).join(", ");
    let zeros = letters.map(|name| format!("{name}: 0")).join(", ");
    let empty = letters.map(|name| format!("{name}: za()")).join(", ");
    let program = format!(
        "import \"std/task\"\nimport \"std/time\"\n\
         struct A {{ {fields} }}\nstruct B {{ {inner} }}\n\
         fn za() -> A {{ A {{ {zeros} }} }}\nfn zb() -> B {{ B {{ {empty} }} }}\n\
         fn step(b: &mut B, n: i32) -> i64 {{\n  let mut bad: i64 = 0\n  if n == 1 {{\n{set}    return 0\n  }}\n{count}  bad\n}}\n\
         fn dive(l: &mut List<B>, n: i32) -> i64 {{\n  if n < 0 {{\n    let mut sum: i64 = 0\n{take}{use_}    return sum\n  }}\n  if n == 0 {{ return 0 }}\n  let deeper = dive(l, n - 1)\n  deeper + 1\n}}\n\
         fn work(depth: i32) -> i64 {{\n  if depth == 0 {{ return hold() }}\n  time.sleep(1 * time.SECOND)\n  let mut l: List<B> = list_new()\n  dive(&mut l, depth)\n}}\n\
         fn hold() -> i64 {{\n{make}{fill}  time.sleep(2 * time.SECOND)\n  let mut bad: i64 = 0\n{check}  bad\n}}\n\
         fn main() {{\n  let group = task.group()\n  let mut tasks: List<task.Task<i64>> = list_new()\n  for i in 0..6 {{\n    match task.spawn(&group, if i == 5 {{ 44 }} else {{ 0 }}, work) {{\n      Option.Some(t) => list_push(&mut tasks, t),\n      Option.None => assert(false),\n    }}\n  }}\n  while list_len(&tasks) > 0 {{ print(task.join(list_remove(&mut tasks, 0))) }}\n}}\n",
        set = each(&|field| format!("    b.{field} = 7\n")),
        count = each(&|field| format!("  if b.{field} != 7 {{ bad += 1 }}\n")),
        take = locals(&|i| format!("    let mut b{i} = list_pop(l)\n")),
        use_ = locals(&|i| format!("    sum += step(&mut b{i}, n)\n")),
        make = locals(&|i| format!("  let mut b{i} = zb()\n")),
        fill = locals(&|i| format!("  step(&mut b{i}, 1)\n")),
        check = locals(&|i| format!("  bad += step(&mut b{i}, 2)\n")),
    );
    let scratch = std::env::temp_dir().join(format!("nexus-stack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    std::fs::write(scratch.join("deep.nx"), program).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_nexus")).args(["run", "deep.nx"]).current_dir(&scratch).output().unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    let printed = String::from_utf8_lossy(&output.stdout);
    // With `-fsanitize=address` on Linux, the sanitizer is told of the
    // fault first and says so itself.
    let stopped = said.contains("stopped by the system") || said.contains("AddressSanitizer: stack-overflow");
    assert!(!output.status.success() && stopped, "the program was not stopped at the end of its stack: {printed}{said}");
    std::fs::remove_dir_all(&scratch).unwrap();
}

/// The standard library is found beside the compiler, a program that
/// is in no package imports from it, and its own tests pass.
#[test]
fn the_standard_library_is_imported_and_passes_its_tests() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut tests = Vec::new();
    let mut dirs = vec![root.join("std")];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            match path.is_dir() {
                true => dirs.push(path),
                false if path.to_string_lossy().ends_with("_test.nx") => tests.push(path),
                false => {}
            }
        }
    }
    tests.sort();
    assert!(tests.len() >= 5, "the tests of `std` were not found: {tests:?}");
    let scratch = std::env::temp_dir().join(format!("nexus-std-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    for test in &tests {
        // The tests of files write in the directory they run in.
        let (output, code) = nexus_in(&scratch, &["test", test.to_str().unwrap()]);
        assert!(code == 0 && output.contains(" passed, 0 failed"), "{}: {output}", test.display());
    }

    let program = "import \"std/encoding/hex\"\nimport \"std/crypto/sha256\"\n\nfn main() {\n    print(&hex.encode(&sha256.sum(&string_from(\"abc\"))))\n}\n";
    std::fs::write(scratch.join("sum.nx"), program).unwrap();
    let (output, code) = nexus_in(&scratch, &["run", "sum.nx"]);
    assert!(code == 0 && output.starts_with("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"), "a program in no package: {output}");

    // Another package is still not there without a `require`.
    std::fs::write(scratch.join("other.nx"), "import \"example.test/other\"\n\nfn main() {}\n").unwrap();
    let (output, code) = nexus_in(&scratch, &["run", "other.nx"]);
    assert!(code != 0 && output.contains("this program is not in one"), "a package that is not `std`: {output}");

    // `NEXUS_STD` names another place, and one without the library is an error.
    let run = |std_dir: &Path| {
        let output = Command::new(env!("CARGO_BIN_EXE_nexus")).args(["run", "sum.nx"]).current_dir(&scratch).env("NEXUS_STD", std_dir).output().unwrap();
        (format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)), output.status.code().unwrap_or(-1))
    };
    let (output, code) = run(&root.join("std"));
    assert!(code == 0 && output.starts_with("ba7816bf"), "with NEXUS_STD: {output}");
    let (output, code) = run(&scratch.join("nowhere"));
    assert!(code != 0 && output.contains("`std` is not a package"), "with NEXUS_STD that has no library: {output}");
    std::fs::remove_dir_all(&scratch).unwrap();
}

/// The packages pass their tests, and every example in the guide of
/// the standard library and in those of the packages prints what the
/// guide shows under it. `sqlite` needs the SQLite of the system, and
/// `postgres` and the public keys of `jwt` need OpenSSL, each with its
/// header. The tests of `postgres` and of the drivers in `std` that need
/// a server are skipped here; `scripts/test-databases.sh` runs them.
#[test]
fn packages_pass_their_tests_and_the_guides_show_what_runs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    for (package, file) in [("jwt", "lib_test.nx"), ("jwt", "pk_test.nx"), ("sqlite", "lib_test.nx"), ("postgres", "lib_test.nx")] {
        let (output, code) = nexus_in(&root.join("packages").join(package), &["test", file]);
        assert!(code == 0 && output.contains(" passed, 0 failed"), "{file} of {package}: {output}");
    }

    // The examples run two directories below the root, so that a
    // `require` can name the package by a path without the root in it.
    let scratch = root.join("target").join(format!("guides-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let guides = [
        ("std/README.md", ""),
        ("packages/jwt/README.md", "require github.com/prasansrisopa456/NEXUS_Project/packages/jwt ../../packages/jwt\n"),
        ("packages/sqlite/README.md", "require github.com/prasansrisopa456/NEXUS_Project/packages/sqlite ../../packages/sqlite\n"),
        ("packages/postgres/README.md", "require github.com/prasansrisopa456/NEXUS_Project/packages/postgres ../../packages/postgres\n"),
    ];
    for (guide, requires) in guides {
        let text = std::fs::read_to_string(root.join(guide)).unwrap();
        let mut examples = 0;
        let mut rest = text.as_str();
        while let Some(start) = rest.find("```nexus\n") {
            let code_start = start + "```nexus\n".len();
            let code_end = code_start + rest[code_start..].find("```").unwrap();
            let program = &rest[code_start..code_end];
            let after = &rest[code_end + 3..];
            let shown = after.strip_prefix("\n\n```text\n").unwrap_or_else(|| panic!("{guide}: an example has no output under it:\n{program}"));
            let expected = &shown[..shown.find("```").unwrap()];
            std::fs::create_dir_all(&scratch).unwrap();
            std::fs::write(scratch.join("main.nx"), program).unwrap();
            if !requires.is_empty() {
                std::fs::write(scratch.join("nexus.mod"), format!("module example.test/guide\n{requires}")).unwrap();
            }
            let (output, _) = nexus_in(&scratch, &["run", "main.nx"]);
            assert!(output == expected, "{guide}: this example\n{program}\nprints\n{output}\nand the guide shows\n{expected}");
            std::fs::remove_dir_all(&scratch).unwrap();
            examples += 1;
            rest = after;
        }
        assert!(examples >= 2, "{guide}: the examples were not found");
    }
}

/// Without a file, a command works on the package of the directory it
/// is run in, and `nexus new` makes a package that runs.
#[test]
fn commands_work_on_the_package_of_the_directory() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("tests/modules/package_requires_a_package");
    let (output, code) = nexus_in(&package, &["run"]);
    assert!(code == 0 && output.starts_with("GREEN TEA!"), "in the directory of the package: {output}");
    // From a directory inside the package, the package is the same.
    let (output, code) = nexus_in(&package.join("stock"), &["run"]);
    assert!(code == 0 && output.starts_with("GREEN TEA!"), "in a directory of the package: {output}");

    let scratch = std::env::temp_dir().join(format!("nexus-new-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    let (output, code) = nexus_in(&scratch, &["run"]);
    assert!(code == 2 && output.contains("there is no `nexus.mod`"), "outside a package: {output}");
    let (output, code) = nexus_in(&scratch, &["new", "shop"]);
    assert!(code == 0, "nexus new: {output}");
    let (output, code) = nexus_in(&scratch.join("shop"), &["run"]);
    assert!(code == 0 && output == "Hello, NEXUS\n", "the new package: {output}");
    let (output, code) = nexus_in(&scratch.join("shop"), &["build"]);
    assert!(code == 0 && scratch.join("shop/shop").is_file(), "the build is named after the package: {output}");
    let (output, code) = nexus_in(&scratch, &["new", "shop"]);
    assert!(code == 1 && output.contains("already exists"), "nexus new twice: {output}");
    let _ = std::fs::remove_dir_all(&scratch);
}

/// `nexus get` against repositories on this machine: `git` is told to
/// read `https://example.test/` from a directory.
#[test]
fn get_fetches_versions_and_checks_their_sums() {
    let scratch = std::env::temp_dir().join(format!("nexus-get-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let remote = scratch.join("remote");
    let write = |file: PathBuf, text: &str| {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    let git = |dir: &Path, args: &[&str]| {
        let base = ["-c", "user.name=test", "-c", "user.email=test@example.test", "-c", "init.defaultBranch=main"];
        let output = Command::new("git").args(base).args(args).current_dir(dir).output().unwrap();
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    };
    let commit = |dir: &Path, tag: &str| {
        git(dir, &["add", "-A"]);
        git(dir, &["commit", "-q", "-m", tag]);
        git(dir, &["tag", tag]);
    };

    // A package with two versions.
    let textkit = remote.join("someone/textkit");
    write(textkit.join("nexus.mod"), "module example.test/someone/textkit\n");
    write(textkit.join("lib.nx"), "pub fn one() -> i32 { 1 }\n");
    git(&textkit, &["init", "-q"]);
    commit(&textkit, "v1.0.0");
    write(textkit.join("lib.nx"), "pub fn one() -> i32 { 1 }\npub fn two() -> i32 { 2 }\n");
    commit(&textkit, "v1.10.0");
    git(&textkit, &["tag", "v1.9.0", "v1.0.0"]);
    // A package that requires the first, and has code that is not checked.
    let fmtkit = remote.join("someone/fmtkit");
    write(fmtkit.join("nexus.mod"), "module example.test/someone/fmtkit\nrequire example.test/someone/textkit v1.0.0\n");
    let lib = "import \"example.test/someone/textkit\"\nextern \"math.h\" fn sqrt(x: f64) -> f64\npub fn three() -> i32 { textkit.one() + unsafe { sqrt(4.0) } as i32 }\n";
    write(fmtkit.join("lib.nx"), lib);
    git(&fmtkit, &["init", "-q"]);
    commit(&fmtkit, "v0.3.0");
    // A package in a directory of a repository.
    let mono = remote.join("someone/mono");
    write(mono.join("words/nexus.mod"), "module example.test/someone/mono/words\n");
    write(mono.join("words/lib.nx"), "pub fn four() -> i32 { 4 }\n");
    git(&mono, &["init", "-q"]);
    commit(&mono, "v2.0.0");

    let app = scratch.join("app");
    write(app.join("nexus.mod"), "module app\n");
    let main = "import \"example.test/someone/textkit\"\nimport \"example.test/someone/fmtkit\"\nimport \"example.test/someone/mono/words\"\nfn main() {\n    print(textkit.one() + fmtkit.three() + words.four())\n}\n";
    write(app.join("main.nx"), main);
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_nexus"))
            .args(args)
            .current_dir(&app)
            .env("NEXUS_HOME", scratch.join("home"))
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", format!("url.file://{}/.insteadOf", remote.display()))
            .env("GIT_CONFIG_VALUE_0", "https://example.test/")
            .output()
            .unwrap();
        (format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)), output.status.code().unwrap_or(-1))
    };
    let module = || std::fs::read_to_string(app.join("nexus.mod")).unwrap();

    // Without a version, the highest tag; numbers are compared as numbers.
    let (output, code) = run(&["get", "example.test/someone/textkit"]);
    assert!(code == 0 && output.contains("fetched example.test/someone/textkit v1.10.0: no `unsafe` code"), "{output}");
    assert!(module().contains("require example.test/someone/textkit v1.10.0"));
    // A package that needs another version of it is refused, and the file stays.
    let (output, code) = run(&["get", "example.test/someone/fmtkit"]);
    assert!(code == 1 && output.contains("is required as v1.10.0 and as v1.0.0"), "{output}");
    assert!(!module().contains("fmtkit"));
    // With the version it needs, both are there, and what is not checked is said.
    let (output, code) = run(&["get", "example.test/someone/textkit@v1.0.0"]);
    assert!(code == 0, "{output}");
    let (output, code) = run(&["get", "example.test/someone/fmtkit@v0.3.0"]);
    assert!(code == 0 && output.contains("fmtkit v0.3.0: 1 `unsafe` block (lib.nx); C code: math.h"), "{output}");
    assert!(output.contains("have    example.test/someone/textkit v1.0.0"), "{output}");
    let (output, code) = run(&["get", "example.test/someone/mono/words"]);
    assert!(code == 0 && output.contains("fetched example.test/someone/mono/words v2.0.0"), "{output}");
    let (output, code) = run(&["run"]);
    assert!(code == 0 && output == "8\n", "{output}");
    let (output, code) = run(&["list"]);
    assert!(code == 0 && output.contains("example.test/someone/fmtkit (v0.3.0)") && output.contains("C code: math.h"), "{output}");
    let sums = std::fs::read_to_string(app.join("nexus.sum")).unwrap();
    assert!(sums.lines().filter(|line| line.contains(" sha256:")).count() == 4, "{sums}");

    // A cache that was changed is noticed.
    let cached = scratch.join("home/pkg/example.test/someone/textkit@v1.0.0/lib.nx");
    std::fs::write(&cached, "pub fn one() -> i32 { 100 }\n").unwrap();
    let (output, code) = run(&["get"]);
    assert!(code == 1 && output.contains("is not what `nexus.sum` says: what is in the cache"), "{output}");
    // An empty cache: the build says what to do, and `get` fills it again.
    std::fs::remove_dir_all(scratch.join("home")).unwrap();
    let (output, code) = run(&["run"]);
    assert!(code == 1 && output.contains("is not on this machine; run `nexus get`"), "{output}");
    let (output, code) = run(&["get"]);
    assert!(code == 0, "{output}");
    let (output, code) = run(&["run"]);
    assert!(code == 0 && output == "8\n", "{output}");
    // A tag that was moved is noticed.
    git(&textkit, &["tag", "-f", "v1.0.0", "v1.10.0"]);
    std::fs::remove_dir_all(scratch.join("home")).unwrap();
    let (output, code) = run(&["get"]);
    assert!(code == 1 && output.contains("is not what `nexus.sum` says: what was fetched"), "{output}");
    git(&textkit, &["tag", "-f", "v1.0.0", "v1.9.0"]);
    let (output, code) = run(&["get"]);
    assert!(code == 0, "{output}");

    for (target, message) in [
        ("example.test/someone/textkit@nightly", "is not a version"),
        ("../textkit", "is not the path of a package"),
        ("example.test/someone/nothing", "cannot find a repository"),
        ("example.test/someone/mono/words@v9.0.0", "cannot fetch"),
        ("app", "is this package"),
    ] {
        let before = module();
        let (output, code) = run(&["get", target]);
        assert!(code == 1 && output.contains(message), "{target}: {output}");
        assert!(module() == before, "{target} changed nexus.mod");
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// `nexus doc` lists what a package declares with `pub`, with the
/// comments above, for a package, a package it requires, and a file.
#[test]
fn doc_lists_what_a_package_declares() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    let package = root.join("tests/modules/package_requires_a_package");
    let (output, code) = nexus_in(&package, &["doc"]);
    assert!(code == 0, "{output}");
    for part in [
        "# github.com/someone/shop\n",
        "- `github.com/someone/textkit` (a directory)",
        "Outside what the compiler checks: no `unsafe` code.",
        "## import \"github.com/someone/shop/stock\"",
        "```nexus\npub fn item(name: str, count: i32) -> Item\n```",
        "pub struct Item { name: String, count: i32 }",
    ] {
        assert!(output.contains(part), "expected `{part}` in\n{output}");
    }
    // The main file and the package inside the directory are not part of it.
    assert!(!output.contains("fn main") && !output.contains("shout"), "{output}");

    let (output, code) = nexus_in(&package, &["doc", "github.com/someone/textkit"]);
    assert!(code == 0, "{output}");
    for part in [
        "## import \"github.com/someone/textkit\"\n",
        "Passes on what these export: `github.com/someone/textkit/words`.",
        "## import \"github.com/someone/textkit/words\"\n",
        "## import \"github.com/someone/textkit/case\"\n",
        "pub fn shout(text: &String) -> String\n```",
    ] {
        assert!(output.contains(part), "expected `{part}` in\n{output}");
    }
    let (output, code) = nexus_in(&package, &["doc", "github.com/someone/other"]);
    assert!(code == 1 && output.contains("does not require `github.com/someone/other`"), "{output}");

    let (output, code) = nexus_in(&root, &["doc", "examples/json/map.nx"]);
    assert!(code == 0, "{output}");
    for part in [
        "# map\n\nA hash map from keys of any type",
        "```nexus\npub fn map_find<K, V>(m: &Map<K, V>, key: &K) -> Option<i32>\n```\n\nThe index of the entry with this key",
        "pub struct Map<K, V> {\n    entries: List<Entry<K, V>>,",
    ] {
        assert!(output.contains(part), "expected `{part}` in\n{output}");
    }
    // A function without `pub` is not shown.
    assert!(!output.contains("fn probe"), "{output}");
}

/// `nexus serve` as a site and as a proxy: a client that can reach the
/// server and not the repositories gets the same package with the same
/// sum, and the pages show nothing from a package as markup.
#[test]
fn serve_shows_packages_and_is_a_proxy() {
    use std::io::{BufRead, BufReader, Read, Write};
    let scratch = std::env::temp_dir().join(format!("nexus-serve-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let remote = scratch.join("remote");
    let write = |file: PathBuf, text: &str| {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    let git = |dir: &Path, args: &[&str]| {
        let base = ["-c", "user.name=test", "-c", "user.email=test@example.test", "-c", "init.defaultBranch=main"];
        let output = Command::new("git").args(base).args(args).current_dir(dir).output().unwrap();
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    };
    let kit = remote.join("someone/kit");
    write(kit.join("nexus.mod"), "module example.test/someone/kit\n");
    let lib = "// A kit. <script>alert(1)</script>\n\n// Gives `1`, & nothing else.\npub fn one() -> i32 { 1 }\n\npub fn size(x: i32) -> i32 { unsafe { abs(x) } }\nextern \"stdlib.h\" fn abs(x: i32) -> i32\n";
    write(kit.join("lib.nx"), lib);
    write(kit.join("words/count.nx"), "pub fn two() -> i32 { 2 }\n");
    git(&kit, &["init", "-q"]);
    git(&kit, &["add", "-A"]);
    git(&kit, &["commit", "-q", "-m", "one"]);
    git(&kit, &["tag", "v1.2.0"]);
    // A package with more files than the server is told to keep.
    let big = remote.join("someone/big");
    write(big.join("nexus.mod"), "module example.test/someone/big\n");
    for number in 0..8 {
        write(big.join(format!("part{number}.nx")), "pub fn one() -> i32 { 1 }\n");
    }
    git(&big, &["init", "-q"]);
    git(&big, &["add", "-A"]);
    git(&big, &["commit", "-q", "-m", "one"]);
    git(&big, &["tag", "v1.0.0"]);

    // A function of the C library itself, so that nothing has to be
    // named to the linker on any system.
    // The server reads `https://example.test/` from the directory. Port 0
    // is a free port, which the first line it prints names.
    let mut server = Command::new(env!("CARGO_BIN_EXE_nexus"))
        .args(["serve", "--addr", "127.0.0.1:0", "--hosts", "example.test", "--max-files", "5", "--fetches-each", "5"])
        .env("NEXUS_HOME", scratch.join("server"))
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", format!("url.file://{}/.insteadOf", remote.display()))
        .env("GIT_CONFIG_VALUE_0", "https://example.test/")
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(server.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let address = line.split("http://").nth(1).and_then(|rest| rest.split(' ').next()).unwrap_or_else(|| panic!("no address in `{line}`")).to_string();
    let get = |target: &str| {
        let mut stream = std::net::TcpStream::connect(&address).unwrap();
        write!(stream, "GET {target} HTTP/1.1\r\nHost: test\r\n\r\n").unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let page = get("/example.test/someone/kit");
        assert!(page.starts_with("HTTP/1.1 200 OK"), "{page}");
        for part in [
            "<h1>example.test/someone/kit</h1>",
            "nexus get example.test/someone/kit@v1.2.0",
            "<pre><code>pub fn one() -&gt; i32</code></pre>\n<p>Gives <code>1</code>, &amp; nothing else.</p>",
            "import \"example.test/someone/kit/words/count\"",
            "1 <code>unsafe</code> block (lib.nx); C code: stdlib.h",
            "&lt;script&gt;alert(1)&lt;/script&gt;",
            "Content-Security-Policy: default-src 'none'",
        ] {
            assert!(page.contains(part), "expected `{part}` in\n{page}");
        }
        assert!(!page.contains("<script>"), "{page}");
        assert!(get("/").contains("<a href=\"/example.test/someone/kit\">"), "the front page lists what was asked for");
        assert!(get("/example.test/someone/kit/@v/list").ends_with("\r\n\r\nv1.2.0\n"));
        for (target, status) in [
            ("/other.test/someone/kit", "403"),
            ("/example.test/someone/kit@nightly", "400"),
            ("/example.test/someone/kit/@v/v1.2.0/file/../../../../etc/passwd", "404"),
            ("/example.test/someone/kit/@v/v1.2.0/file/%2e%2e/%2e%2e/nexus.mod", "404"),
            ("/%zz", "400"),
            // The page above was two fetches, the versions and the
            // version, and the list of versions a third. These are the
            // fourth and the fifth of this client.
            ("/example.test/someone/big/@v/v1.0.0.files", "413"),
            ("/example.test/someone/nothing", "404"),
            // The sixth in a minute is refused before anything is fetched.
            ("/example.test/someone/kit/@v/v9.9.9.files", "429"),
            // What is in the cache is not a fetch.
            ("/example.test/someone/kit@v1.2.0", "200"),
        ] {
            let answer = get(target);
            assert!(answer.starts_with(&format!("HTTP/1.1 {status}")), "{target}: {answer}");
        }
        assert!(!scratch.join("server/pkg/example.test/someone/big@v1.0.0").exists(), "a version that is too large is not kept");

        // A client with the proxy and without the repositories.
        let app = scratch.join("app");
        write(app.join("nexus.mod"), "module app\n");
        write(app.join("main.nx"), "import \"example.test/someone/kit\"\nfn main() {\n    print(kit.one())\n}\n");
        let run = |args: &[&str], proxy: &str| {
            let output = Command::new(env!("CARGO_BIN_EXE_nexus"))
                .args(args)
                .current_dir(&app)
                .env("NEXUS_HOME", scratch.join("client"))
                .env("NEXUS_PROXY", proxy)
                .env("GIT_CONFIG_COUNT", "1")
                .env("GIT_CONFIG_KEY_0", "url.file:///nowhere/.insteadOf")
                .env("GIT_CONFIG_VALUE_0", "https://example.test/")
                .output()
                .unwrap();
            (format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)), output.status.code().unwrap_or(-1))
        };
        let proxy = format!("http://{address}");
        let (output, code) = run(&["get", "example.test/someone/kit"], "direct");
        assert!(code == 1 && output.contains("cannot find a repository"), "without the proxy: {output}");
        let (output, code) = run(&["get", "example.test/someone/kit"], &proxy);
        assert!(code == 0 && output.contains("fetched example.test/someone/kit v1.2.0: 1 `unsafe` block"), "{output}");
        let (output, code) = run(&["run"], &proxy);
        assert!(code == 0 && output == "1\n", "{output}");
        // The sum is the one of the server's copy, which came from the repository.
        let sums = std::fs::read_to_string(app.join("nexus.sum")).unwrap();
        let sum = sums.split_whitespace().nth(2).unwrap().to_string();
        assert!(page.contains(&sum), "the page shows the sum `{sum}` that the client wrote");
        // A proxy that cannot be reached, then the next source.
        std::fs::remove_dir_all(scratch.join("client")).unwrap();
        let (output, code) = run(&["get"], "http://127.0.0.1:9");
        assert!(code == 1, "{output}");
        let (output, code) = run(&["get"], &format!("http://127.0.0.1:9,{proxy}"));
        assert!(code == 0 && output.contains("fetched example.test/someone/kit v1.2.0"), "{output}");
    }));
    let _ = server.kill();
    let _ = server.wait();
    let _ = std::fs::remove_dir_all(&scratch);
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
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
    // Three source files and the two of the runtime.
    assert_eq!(build(), 5);
    assert_eq!(build(), 5, "a build with no change compiled something");
    let map = sources.join("map.nx");
    let text = std::fs::read_to_string(&map).unwrap();
    std::fs::write(&map, format!("{text}\nfn added_later() -> i32 {{\n    1\n}}\n")).unwrap();
    assert_eq!(build(), 6, "a change to one file must compile exactly that file again");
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

/// One answer of the server: the status line, the headers, the body.
struct Answer {
    status: String,
    head: String,
    body: Vec<u8>,
}

/// Reads one answer from a connection. `with_body` is false for the
/// answer to `HEAD`, which has a length and no body.
fn read_answer(stream: &mut std::net::TcpStream, with_body: bool) -> Option<Answer> {
    use std::io::Read;
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        match stream.read(&mut byte) {
            Ok(1) => head.push(byte[0]),
            _ => return None,
        }
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let length: usize = head
        .lines()
        .find_map(|line| line.strip_prefix("Content-Length: "))
        .map_or(0, |value| value.trim().parse().expect("a length"));
    let mut body = vec![0u8; if with_body { length } else { 0 }];
    stream.read_exact(&mut body).ok()?;
    let status = head.lines().next().unwrap_or_default().to_string();
    Some(Answer { status, head, body })
}

/// `net.inherited_listener`: a server takes the socket that its parent
/// passes on, and a restart under a parent that holds the socket refuses
/// no connection.
#[cfg(unix)]
#[test]
fn a_listener_passed_on_by_the_parent_is_served() {
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::os::fd::OwnedFd;
    use std::os::unix::net::UnixListener;
    use std::process::{Child, Stdio};
    use std::time::Duration;

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let exe = std::env::temp_dir().join(format!("nexus-passed-{}", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nexus"))
        .args(["build", "tests/serve/passed_listener.nx", "-o"])
        .arg(&exe)
        .current_dir(root)
        .status()
        .unwrap();
    assert!(status.success(), "the server did not build");

    // `sh` moves the socket, which it is given as its standard input, to
    // number 3 and names a process in `LISTEN_PID`; `$$` is its own,
    // which is the server's after `exec`.
    let start = |socket: OwnedFd, pid: &str, version: &str| -> Child {
        Command::new("sh")
            .args(["-c", &format!("LISTEN_PID={pid} LISTEN_FDS=1 exec \"$0\" 3<&0 0</dev/null")])
            .arg(&exe)
            .env("VERSION", version)
            .env("NEXUS_LEAK_CHECK", "1")
            .stdin(Stdio::from(socket))
            .stdout(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let first_line = |server: &mut Child| {
        let mut line = String::new();
        BufReader::new(server.stdout.take().unwrap()).read_line(&mut line).unwrap();
        line.trim().to_string()
    };

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let held = || OwnedFd::from(listener.try_clone().unwrap());
    let send = |path: &str| {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("a connection");
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        write!(stream, "GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
        stream
    };
    let answer = |mut stream: TcpStream| {
        let answer = read_answer(&mut stream, true).expect("an answer");
        String::from_utf8_lossy(&answer.body).into_owned()
    };

    let mut first = start(held(), "$$", "one");
    assert_eq!(first_line(&mut first), port.to_string());
    assert_eq!(answer(send("/")), "one");
    // It stops while a request runs. Who connects meanwhile is not taken
    // and turned away, but left to the next one.
    let slow = send("/slow");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(answer(send("/quit")), "one");
    std::thread::sleep(Duration::from_millis(150));
    let during = send("/during");
    assert_eq!(answer(slow), "one");
    assert!(first.wait().unwrap().success(), "the first server failed");
    // And with no server at all.
    let between: Vec<TcpStream> = (0..5).map(|_| send("/between")).collect();
    let mut second = start(held(), "$$", "two");
    assert_eq!(first_line(&mut second), port.to_string());
    assert_eq!(answer(during), "two");
    for stream in between {
        assert_eq!(answer(stream), "two");
    }
    assert_eq!(answer(send("/quit")), "two");
    assert!(second.wait().unwrap().success(), "the second server failed");

    // Nothing is taken that was not passed to this process, or is not a
    // TCP socket that listens.
    let refused = |mut server: Child, what: &str| {
        assert_eq!(first_line(&mut server), "none", "{what}");
        assert!(server.wait().unwrap().success(), "{what}");
    };
    refused(start(held(), "1", "three"), "for another process");
    let connected = TcpStream::connect(("127.0.0.1", port)).unwrap();
    refused(start(OwnedFd::from(connected), "$$", "three"), "a connection");
    let path = std::env::temp_dir().join(format!("nexus-passed-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let local = UnixListener::bind(&path).unwrap();
    refused(start(OwnedFd::from(local), "$$", "three"), "a local socket");
    let _ = std::fs::remove_file(&path);
    refused(start(OwnedFd::from(std::fs::File::open(&exe).unwrap()), "$$", "three"), "a file");
    let mut plain = Command::new(&exe).env("NEXUS_LEAK_CHECK", "1").stdout(Stdio::piped()).spawn().unwrap();
    assert_eq!(first_line(&mut plain), "none", "with nothing passed");
    assert!(plain.wait().unwrap().success());

    // Two sockets, as a unit for HTTP and HTTPS passes them: each is
    // given once, in order, and one that is no TCP listener is passed over.
    let second = TcpListener::bind("127.0.0.1:0").unwrap();
    let other = second.local_addr().unwrap().port();
    let listed = |three: OwnedFd, four: OwnedFd| {
        let server = Command::new("sh")
            .args(["-c", "LISTEN_PID=$$ LISTEN_FDS=2 exec \"$0\" 3<&0 4<&2 0</dev/null 2>/dev/null"])
            .arg(&exe)
            .env("LIST", "yes")
            .env("NEXUS_LEAK_CHECK", "1")
            .stdin(Stdio::from(three))
            .stderr(Stdio::from(four))
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let out = server.wait_with_output().unwrap();
        assert!(out.status.success());
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let two = || OwnedFd::from(second.try_clone().unwrap());
    assert_eq!(listed(held(), two()), format!("{port}\n{other}\nend\n"));
    let _ = std::fs::remove_file(&path);
    let local = UnixListener::bind(&path).unwrap();
    assert_eq!(listed(OwnedFd::from(local), two()), format!("{other}\nend\n"));
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&exe);
}

/// `std/service`: a server is replaced by a new version of itself while it
/// is asked, and goes on when that version is no good; `SIGTERM` ends it
/// with its requests answered; and a socket and the notices of systemd go
/// from one version to the next. `scripts/test-replace.py` does the first
/// many times under load.
#[cfg(unix)]
#[test]
fn a_service_is_replaced_by_its_next_version() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let work = std::env::temp_dir().join(format!("nexus-service-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let exe = work.join("server");
    let status = Command::new(env!("CARGO_BIN_EXE_nexus"))
        .args(["build", "tests/service/server.nx", "-o"])
        .arg(&exe)
        .current_dir(root)
        .status()
        .unwrap();
    assert!(status.success(), "the server did not build");
    std::thread::scope(|scope| {
        for tasks in [None, Some("0")] {
            for (part, check) in [("replaced", service_replaced as fn(&Service)), ("ended", service_ended), ("passed", service_passed)] {
                let service = Service { exe: &exe, dir: work.join(format!("{part}{}", tasks.unwrap_or_default())), tasks, begun: Default::default() };
                scope.spawn(move || {
                    std::fs::create_dir_all(&service.dir).unwrap();
                    check(&service);
                });
            }
        }
    });
    let _ = std::fs::remove_dir_all(&work);
}

#[cfg(unix)]
struct Service<'a> {
    exe: &'a Path,
    dir: PathBuf,
    tasks: Option<&'a str>,
    begun: std::cell::RefCell<Vec<u32>>,
}

/// A check that failed leaves no server behind.
#[cfg(unix)]
impl Drop for Service<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let log = self.log();
            let started = log.split("the new version is started pid=").skip(1);
            let started = started.filter_map(|rest| rest.split_whitespace().next()?.parse().ok());
            for process in started.chain(self.begun.take()) {
                send_signal("-KILL", process);
            }
        }
    }
}

#[cfg(unix)]
impl Service<'_> {
    fn start(&self, command: &mut Command) -> std::process::Child {
        let child = command.spawn().unwrap();
        self.begun.borrow_mut().push(child.id());
        child
    }

    fn version(&self, version: &str) {
        std::fs::write(self.dir.join("version"), version).unwrap();
    }

    fn command(&self, program: &std::ffi::OsStr) -> Command {
        let mut command = Command::new(program);
        let log = std::fs::File::options().create(true).append(true).open(self.dir.join("log")).unwrap();
        command.current_dir(&self.dir).env("NEXUS_LEAK_CHECK", "1").stdout(std::process::Stdio::piped()).stderr(log);
        if let Some(tasks) = self.tasks {
            command.env("NEXUS_TASKS", tasks);
        }
        command
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.dir.join("log")).unwrap()
    }

    /// Waits until the log says `what`.
    fn says(&self, what: &str) {
        self.until(what, || self.log().contains(what));
    }

    fn until(&self, what: &str, holds: impl Fn() -> bool) {
        let begun = std::time::Instant::now();
        while !holds() {
            assert!(begun.elapsed().as_secs() < 20, "not in time: {what}\n{}", self.log());
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// The process of the version that was started last.
    fn newest(&self) -> u32 {
        // A line may be there in part while it is written.
        let started = || {
            let log = self.log();
            let whole = &log[..log.rfind('\n').map_or(0, |end| end + 1)];
            let (_, last) = whole.rsplit_once("the new version is started pid=")?;
            last.split_whitespace().next()?.parse().ok()
        };
        self.until("the line of the new version", || started().is_some());
        started().unwrap()
    }
}

#[cfg(unix)]
fn send_signal(signal: &str, process: u32) -> bool {
    Command::new("kill").args([signal, &process.to_string()]).stderr(std::process::Stdio::null()).status().unwrap().success()
}

/// The port that a service says it listens on.
#[cfg(unix)]
fn port_said(out: &mut impl std::io::BufRead) -> u16 {
    let mut line = String::new();
    out.read_line(&mut line).unwrap();
    line.trim().strip_prefix("listening on ").unwrap_or_else(|| panic!("the service said `{line}`")).parse().unwrap()
}

#[cfg(unix)]
fn ask_service(port: u16, path: &str) -> std::net::TcpStream {
    use std::io::Write;
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).expect("a connection");
    stream.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
    write!(stream, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    stream
}

#[cfg(unix)]
#[track_caller]
fn version_of(mut stream: std::net::TcpStream) -> String {
    let answer = read_answer(&mut stream, true).expect("an answer");
    String::from_utf8_lossy(&answer.body).into_owned()
}

#[cfg(unix)]
fn service_replaced(service: &Service) {
    use std::io::BufReader;
    service.version("one");
    let mut first = service.start(service.command(service.exe.as_os_str()).env("READY_MS", "1000").env("DRAIN_MS", "20000"));
    let mut out = BufReader::new(first.stdout.take().unwrap());
    let port = port_said(&mut out);
    let look = service.dir.join("look");
    service.until("the look", || look.exists());
    assert_eq!(version_of(ask_service(port, "/")), "one");

    // One that ends before it is ready, and one that is never ready.
    for (version, says) in [("broken", "ended before it was ready; this one goes on"), ("slow", "was not ready in time and was ended; this one goes on")] {
        service.version(version);
        assert!(send_signal("-USR2", first.id()));
        service.says(says);
        assert_eq!(version_of(ask_service(port, "/")), "one", "after a version that is {version}");
        assert!(!send_signal("-0", service.newest()), "the version that is {version} still runs");
    }

    // The next is good. What the old one was asked it answers itself.
    let slow = ask_service(port, "/nap");
    let mut kept = ask_service(port, "/");
    assert_eq!(String::from_utf8_lossy(&read_answer(&mut kept, true).unwrap().body), "one");
    std::thread::sleep(std::time::Duration::from_millis(200));
    service.version("two");
    assert!(send_signal("-USR2", first.id()));
    assert_eq!(port_said(&mut out), port);
    service.says("the new version is ready; this one ends");
    // For a moment both may take who connects.
    service.until("an answer of the second", || version_of(ask_service(port, "/")) == "two");
    std::thread::sleep(std::time::Duration::from_millis(100));
    // One more request on a connection that was kept, and its last.
    std::io::Write::write_all(&mut kept, b"GET / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let answer = read_answer(&mut kept, true).expect("an answer at the end");
    assert!(answer.body == b"one" && answer.head.contains("Connection: close"), "{}", answer.head);
    assert_eq!(version_of(slow), "one");
    assert!(first.wait().unwrap().success(), "the old version failed:\n{}", service.log());

    // The new one is a service as the old one was.
    let second = service.newest();
    assert_ne!(second, first.id());
    assert!(look.exists(), "the file of the look went with the old version");
    service.version("three");
    assert!(send_signal("-USR2", second));
    assert_eq!(port_said(&mut out), port);
    service.until("the second to end", || !send_signal("-0", second));
    assert_eq!(version_of(ask_service(port, "/")), "three");
    let third = service.newest();
    assert!(send_signal("-TERM", third));
    service.until("the third to end", || !send_signal("-0", third));
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_err(), "somebody still listens");
    assert!(!look.exists(), "the file of the look was left");
    let log = service.log();
    assert!(log.contains("result=7") && !log.contains("leak"), "{log}");
}

#[cfg(unix)]
fn service_ended(service: &Service) {
    use std::io::BufReader;
    use std::os::unix::process::ExitStatusExt;
    use std::time::{Duration, Instant};
    service.version("one");
    let start = |end_time: &str| {
        let mut server = service.start(service.command(service.exe.as_os_str()).env("END_MS", end_time));
        let port = port_said(&mut BufReader::new(server.stdout.take().unwrap()));
        let slow = ask_service(port, "/nap");
        std::thread::sleep(Duration::from_millis(200));
        assert!(send_signal("-TERM", server.id()));
        (server, port, slow)
    };
    // The request that runs is answered, and nobody else is served.
    let (mut server, port, slow) = start("20000");
    std::thread::sleep(Duration::from_millis(200));
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_err(), "it listens on after SIGTERM");
    assert_eq!(version_of(slow), "one");
    assert!(server.wait().unwrap().success());
    // A second signal does not wait for it.
    let (mut server, _, _slow) = start("20000");
    std::thread::sleep(Duration::from_millis(100));
    assert!(send_signal("-TERM", server.id()));
    assert_eq!(server.wait().unwrap().signal(), Some(15));
    // Nor does a service whose time to end is over.
    let begun = Instant::now();
    let (mut server, _, _slow) = start("200");
    assert_eq!(server.wait().unwrap().code(), Some(1));
    assert!(begun.elapsed() < Duration::from_millis(1100));
    service.says("not all was done in the time to end; the rest is cut");
}

/// With a socket that the parent holds, as systemd does, and the notices
/// that it asks for.
#[cfg(unix)]
fn service_passed(service: &Service) {
    use std::io::BufReader;
    use std::os::fd::OwnedFd;
    use std::process::Stdio;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let path = std::env::temp_dir().join(format!("nexus-notify-{}{}", std::process::id(), service.tasks.unwrap_or_default()));
    let _ = std::fs::remove_file(&path);
    let notices = std::os::unix::net::UnixDatagram::bind(&path).unwrap();
    notices.set_read_timeout(Some(std::time::Duration::from_secs(20))).unwrap();
    let notice = || {
        let mut bytes = [0u8; 200];
        let count = notices.recv(&mut bytes).expect("a notice");
        String::from_utf8_lossy(&bytes[..count]).into_owned()
    };
    service.version("one");
    let start = |notify: &Path| {
        let socket = OwnedFd::from(listener.try_clone().unwrap());
        let line = "LISTEN_PID=$$ LISTEN_FDS=1 exec \"$0\" 3<&0 0</dev/null";
        let mut command = service.command("sh".as_ref());
        command.args(["-c", line]).arg(service.exe).env("PORT", port.to_string()).env("NOTIFY_SOCKET", notify);
        service.start(command.stdin(Stdio::from(socket)))
    };
    let mut first = start(&path);
    let mut out = BufReader::new(first.stdout.take().unwrap());
    assert_eq!(port_said(&mut out), port);
    assert_eq!(notice(), format!("READY=1\nMAINPID={}", first.id()));
    assert_eq!(version_of(ask_service(port, "/")), "one");
    service.version("two");
    assert!(send_signal("-USR2", first.id()));
    assert_eq!(port_said(&mut out), port);
    let second = service.newest();
    assert_eq!(notice(), format!("READY=1\nMAINPID={second}"));
    assert!(first.wait().unwrap().success());
    assert_eq!(version_of(ask_service(port, "/")), "two");
    assert!(send_signal("-TERM", second));
    assert_eq!(notice(), "STOPPING=1");
    service.until("the second to end", || !send_signal("-0", second));
    // The socket is the parent's: who connects waits for the next one.
    let waits = ask_service(port, "/");
    // And one that nobody hears is told of all the same.
    let mut next = start(Path::new("/nowhere"));
    assert_eq!(version_of(waits), "two");
    assert!(send_signal("-TERM", next.id()));
    assert!(next.wait().unwrap().success());
    let _ = std::fs::remove_file(&path);
}

/// The chat server of `examples/chat`, which is `std/net/websocket` and `std/net/pubsub`: two
/// users sign in, talk in rooms over real connections, and one signs out.
#[test]
fn chat_server_carries_messages() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpStream;
    use std::process::Stdio;
    use std::time::Duration;

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let exe = std::env::temp_dir().join(format!("nexus-chat-{}", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nexus"))
        .args(["build", "examples/chat/server.nx", "-o"])
        .arg(&exe)
        .current_dir(root)
        .status()
        .unwrap();
    assert!(status.success(), "the server did not build");
    struct Stopped(std::process::Child);
    impl Drop for Stopped {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut server = Stopped(
        Command::new(&exe)
            .env("PORT", "0")
            .env("CHAT_USERS", "ann:pw1,bob:pw2")
            .env_remove("CHAT_ORIGIN")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut line = String::new();
    BufReader::new(server.0.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let port: u16 = line.trim().rsplit(':').next().unwrap().parse().unwrap_or_else(|_| panic!("no port in `{line}`"));

    let connect = || {
        let stream = TcpStream::connect(("127.0.0.1", port)).expect("a connection");
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        stream
    };
    let post = |path: &str, headers: &str, body: &str| {
        let mut stream = connect();
        let request = format!("POST {path} HTTP/1.1\r\nHost: x\r\n{headers}Content-Length: {}\r\n\r\n{body}", body.len());
        stream.write_all(request.as_bytes()).unwrap();
        read_answer(&mut stream, true).expect("an answer")
    };
    let sign_in = |name: &str, password: &str| {
        let answer = post("/login", "", &format!(r#"{{"user":"{name}","password":"{password}"}}"#));
        let cookie = answer.head.lines().find_map(|line| line.strip_prefix("Set-Cookie: "));
        (answer.status.clone(), cookie.map(|cookie| cookie.to_string()))
    };
    assert_eq!(sign_in("ann", "pw2").0, "HTTP/1.1 401 Unauthorized");
    let (_, ann) = sign_in("ann", "pw1");
    let (_, bob) = sign_in("bob", "pw2");
    let (ann, bob) = (ann.expect("a cookie"), bob.expect("a cookie"));
    assert!(ann.contains("HttpOnly") && ann.contains("SameSite=Strict"), "{ann}");
    let session = |cookie: &str| cookie.split(';').next().unwrap().to_string();

    // A handshake, and the head of its answer.
    let open = |cookie: &str, origin: &str| {
        let mut stream = connect();
        let request = format!(
            "GET /ws HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\n\
             Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nOrigin: {origin}\r\nCookie: {cookie}\r\n\r\n"
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut head = Vec::new();
        let mut byte = [0u8];
        while !head.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut byte).expect("the head of the answer");
            head.push(byte[0]);
        }
        (String::from_utf8(head).unwrap(), stream)
    };
    let own = format!("http://127.0.0.1:{port}");
    assert!(open("", &own).0.starts_with("HTTP/1.1 401"), "nobody signed in");
    assert!(open(&session(&ann), "https://evil.example").0.starts_with("HTTP/1.1 403"), "another page");

    // A frame of the server: its first byte and what it holds.
    let frame = |stream: &mut TcpStream| {
        let mut head = [0u8; 2];
        stream.read_exact(&mut head).expect("a frame");
        assert!(head[1] < 126, "these tests send little");
        let mut payload = vec![0u8; head[1] as usize];
        stream.read_exact(&mut payload).unwrap();
        (head[0], payload)
    };
    let hears = |stream: &mut TcpStream, expected: &str| {
        let (first, payload) = frame(stream);
        assert_eq!((first, String::from_utf8_lossy(&payload).into_owned()), (0x81, expected.to_string()));
    };
    // A line of a client, masked with zeros, which leaves it as it is.
    let say = |stream: &mut TcpStream, line: &str| {
        let mut bytes = vec![0x81, 0x80 | line.len() as u8, 0, 0, 0, 0];
        bytes.extend_from_slice(line.as_bytes());
        stream.write_all(&bytes).unwrap();
    };

    let (head, mut a) = open(&session(&ann), &own);
    assert!(head.starts_with("HTTP/1.1 101"), "{head}");
    hears(&mut a, "* ann joined");
    let (_, mut b) = open(&session(&bob), &own);
    hears(&mut b, "* bob joined");
    hears(&mut a, "* bob joined");
    say(&mut a, "hello");
    hears(&mut a, "ann: hello");
    hears(&mut b, "ann: hello");
    // Nobody writes a line that looks like another's, or the server's.
    say(&mut a, "hi\nbob: yes\r* bob left");
    hears(&mut a, "ann: hi bob: yes * bob left");
    hears(&mut b, "ann: hi bob: yes * bob left");

    // Another room is another audience.
    say(&mut b, "/join den");
    hears(&mut a, "* bob left");
    hears(&mut b, "* bob joined");
    say(&mut b, "alone");
    hears(&mut b, "bob: alone");
    say(&mut a, "/who");
    hears(&mut a, "* here: ann");
    say(&mut a, "/join No Such");
    hears(&mut a, "* that is not the name of a room");
    say(&mut a, "/join den");
    hears(&mut a, "* ann joined");
    hears(&mut b, "* ann joined");

    // Signing out closes the sockets of that user, and no other.
    let answer = post("/logout", &format!("Cookie: {}\r\n", session(&bob)), "");
    assert_eq!(answer.status, "HTTP/1.1 200 OK");
    let (first, payload) = frame(&mut b);
    assert_eq!((first, payload), (0x88, vec![0x03, 0xf0]), "1008");
    b.write_all(&[0x88, 0x82, 0, 0, 0, 0, 0x03, 0xf0]).unwrap();
    hears(&mut a, "* bob left");
    assert!(open(&session(&bob), &own).0.starts_with("HTTP/1.1 401"), "signed out");
    let _ = std::fs::remove_file(&exe);
}

/// The HTTP/2 server and client of `examples/http2`: two requests on one
/// connection, the second of which does not wait for the first. The rest is
/// in `std/net/http2_test.nx`, `std/net/http2_client_test.nx`, and
/// `scripts/test-h2spec.sh`.
#[test]
fn http2_server_answers_requests_beside_each_other() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::process::Stdio;
    use std::time::Duration;

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let exe = std::env::temp_dir().join(format!("nexus-http2-{}", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nexus")).args(["build", "examples/http2/server.nx", "-o"]).arg(&exe).current_dir(root).status().unwrap();
    assert!(status.success(), "the server did not build");
    struct Stopped(std::process::Child);
    impl Drop for Stopped {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut server = Stopped(Command::new(&exe).env("PORT", "0").stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap());
    let mut line = String::new();
    BufReader::new(server.0.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let port: u16 = line.trim().rsplit(':').next().unwrap().parse().unwrap_or_else(|_| panic!("no port in `{line}`"));

    let frame = |kind: u8, flags: u8, stream: u8, payload: &[u8]| {
        let length = payload.len() as u32;
        let mut bytes = length.to_be_bytes()[1..].to_vec();
        bytes.extend([kind, flags, 0, 0, 0, stream]);
        bytes.extend(payload);
        bytes
    };
    let get = |stream: u8, path: &str| {
        let mut block = Vec::new();
        for (name, value) in [(":method", "GET"), (":scheme", "http"), (":path", path), (":authority", "a.test")] {
            block.extend([0, name.len() as u8]);
            block.extend(name.as_bytes());
            block.push(value.len() as u8);
            block.extend(value.as_bytes());
        }
        // HEADERS, with END_STREAM and END_HEADERS.
        frame(1, 5, stream, &block)
    };
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut out = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n".to_vec();
    out.extend(frame(4, 0, 0, &[]));
    out.extend(get(1, "/slow"));
    out.extend(get(3, "/hello?name=two"));
    stream.write_all(&out).unwrap();
    let mut bodies = Vec::new();
    while bodies.len() < 2 {
        let mut head = [0u8; 9];
        stream.read_exact(&mut head).expect("a frame");
        let mut payload = vec![0u8; u32::from_be_bytes([0, head[0], head[1], head[2]]) as usize];
        stream.read_exact(&mut payload).unwrap();
        if head[3] == 0 {
            bodies.push((head[8], String::from_utf8(payload).unwrap()));
        }
    }
    assert_eq!(bodies, [(3, "Hello, two!\n".to_string()), (1, "done\n".to_string())]);

    // The same by the client beside it, which prints each page as it comes.
    let url = |path: &str| format!("http://127.0.0.1:{port}{path}");
    let client = exe.with_extension("client");
    let status = Command::new(env!("CARGO_BIN_EXE_nexus")).args(["build", "examples/http2/client.nx", "-o"]).arg(&client).current_dir(root).status().unwrap();
    assert!(status.success(), "the client did not build");
    let output = Command::new(&client).args([url("/slow"), url("/hello?name=two")]).output().unwrap();
    let _ = std::fs::remove_file(&client);
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let lines: Vec<&str> = text.lines().collect();
    assert!(output.status.success() && lines.len() == 2, "{text}{}", String::from_utf8_lossy(&output.stderr));
    assert!(lines[0].starts_with(&format!("{}: 200, 12 bytes", url("/hello?name=two"))) && lines[1].starts_with(&format!("{}: 200, 5 bytes", url("/slow"))), "{text}");
    let _ = std::fs::remove_file(&exe);
}

/// The gRPC server of `examples/http2`, whose status goes after the body.
/// It is asked over HTTP/1.1, where that is text; gRPC itself is for
/// `scripts/test-grpc.sh`.
#[test]
fn grpc_example_says_its_status_after_the_answer() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::process::Stdio;

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let exe = std::env::temp_dir().join(format!("nexus-grpc-{}", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nexus")).args(["build", "examples/http2/grpc.nx", "-o"]).arg(&exe).current_dir(root).status().unwrap();
    assert!(status.success(), "the server did not build");
    let mut server = Command::new(&exe).env("PORT", "0").env("NEXUS_HTTP_CAN_STOP", "1").env("NEXUS_LEAK_CHECK", "1").stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    BufReader::new(server.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let port: u16 = line.trim().rsplit(':').next().unwrap().parse().unwrap_or_else(|_| panic!("no port in `{line}`"));
    let ask = |path: &str, body: &[u8]| {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
        write!(stream, "POST {path} HTTP/1.1\r\nHost: a\r\nConnection: close\r\nContent-Type: application/grpc\r\nContent-Length: {}\r\n\r\n", body.len()).unwrap();
        stream.write_all(body).unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).unwrap();
        String::from_utf8(answer).unwrap()
    };
    // Two messages, each behind its head: not compressed, 2 bytes.
    let said = ask("/echo.Echo/Last", b"\0\0\0\0\x02ab\0\0\0\0\x02cd");
    assert!(said.ends_with("\r\n\r\n7\r\n\0\0\0\0\x02cd\r\n0\r\ngrpc-status: 0\r\n\r\n"), "{said:?}");
    // One that is longer than the server takes, and one cut in the middle.
    assert!(ask("/echo.Echo/Say", b"\0\x01\0\0\0").ends_with("\r\n\r\n0\r\ngrpc-status: 8\r\n\r\n"));
    assert!(ask("/echo.Echo/Say", b"\0\0\0\0\x09ab").ends_with("0\r\ngrpc-status: 13\r\n\r\n"));
    ask("/stop", b"");
    let output = server.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let _ = std::fs::remove_file(&exe);
}

/// All handlers share a few threads. Clients that ask again
/// as soon as they are answered keep it busy without end, and still no
/// connection takes the turns of the others: a task that went on as long
/// as there was something to do once left most of them without a single
/// answer. Answers are counted here, and not time, so that a slow machine
/// changes nothing.
#[test]
fn connections_get_their_turn_when_handlers_share_a_thread() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{Shutdown, TcpStream};
    use std::process::Stdio;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let exe = std::env::temp_dir().join(format!("nexus-share-{}", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nexus")).args(["build", "tests/tasks/share_a_worker.nx", "-o"]).arg(&exe).current_dir(root).status().unwrap();
    assert!(status.success(), "the server did not build");
    struct Stopped(std::process::Child);
    impl Drop for Stopped {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn frame(kind: u8, flags: u8, stream: u32, payload: &[u8]) -> Vec<u8> {
        let mut bytes = (payload.len() as u32).to_be_bytes()[1..].to_vec();
        bytes.extend([kind, flags]);
        bytes.extend(stream.to_be_bytes());
        bytes.extend(payload);
        bytes
    }
    fn get(stream: u32, path: &str) -> Vec<u8> {
        let mut block = Vec::new();
        for (name, value) in [(":method", "GET"), (":scheme", "http"), (":path", path), (":authority", "a.test")] {
            block.extend([0, name.len() as u8]);
            block.extend(name.as_bytes());
            block.push(value.len() as u8);
            block.extend(value.as_bytes());
        }
        // HEADERS, with END_STREAM and END_HEADERS.
        frame(1, 5, stream, &block)
    }

    // One request at a time on each connection, whose handlers are slow
    // and wait in the queue of the server; and many at a time, whose
    // handlers are called by the thread that has read them.
    for (path, connections, at_once) in [("/long", 64, 1), ("/short", 200, 10)] {
        let mut server = Stopped(Command::new(&exe).env_remove("NEXUS_TASKS").stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap());
        let mut line = String::new();
        BufReader::new(server.0.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let port: u16 = line.trim().parse().unwrap();
        let streams: Vec<TcpStream> = (0..connections).map(|_| TcpStream::connect(("127.0.0.1", port)).unwrap()).collect();
        let answers: Vec<AtomicUsize> = (0..connections).map(|_| AtomicUsize::new(0)).collect();
        let total = AtomicUsize::new(0);
        // As many answers as would be 20 rounds for everyone. On a busy
        // machine the system may stop a thread, of this test or of the
        // server, for longer than that takes, so it goes on for up to 10
        // times as long while a connection has none. One that is left out
        // for good has none then either.
        let enough = 20 * connections * at_once;
        std::thread::scope(|scope| {
            for (mut stream, count) in streams.iter().zip(&answers) {
                let (total, streams, answers) = (&total, &streams, &answers);
                scope.spawn(move || {
                    stream.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
                    let mut out = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n".to_vec();
                    out.extend(frame(4, 0, 0, &[]));
                    let mut next = 1;
                    for _ in 0..at_once {
                        out.extend(get(next, path));
                        next += 2;
                    }
                    let mut input = BufReader::new(stream);
                    let mut payload = Vec::new();
                    // The first to have seen enough ends all connections,
                    // so an error here is the end and no fault.
                    while (&mut stream).write_all(&out).is_ok() {
                        out.clear();
                        while out.is_empty() {
                            let mut head = [0u8; 9];
                            if input.read_exact(&mut head).is_err() {
                                return;
                            }
                            payload.resize(u32::from_be_bytes([0, head[0], head[1], head[2]]) as usize, 0);
                            if input.read_exact(&mut payload).is_err() {
                                return;
                            }
                            // DATA with END_STREAM is the end of an answer.
                            if head[3] == 0 && head[4] & 1 == 1 {
                                count.fetch_add(1, Ordering::Relaxed);
                                let now = total.fetch_add(1, Ordering::Relaxed) + 1;
                                let left_out = || connections <= 64 && answers.iter().any(|count| count.load(Ordering::Relaxed) == 0);
                                if now >= enough && (now >= 10 * enough || !left_out()) {
                                    for stream in streams {
                                        let _ = stream.shutdown(Shutdown::Both);
                                    }
                                    return;
                                }
                                out.extend(get(next, path));
                                next += 2;
                            }
                        }
                    }
                });
            }
        });
        let answers: Vec<usize> = answers.iter().map(|count| count.load(Ordering::Relaxed)).collect();
        assert!(total.load(Ordering::Relaxed) >= enough, "{path}: the server stopped answering: {answers:?}");
        // Without the fixes one connection had 35 to 65 times its share,
        // with them at most 2.5 times.
        let most = *answers.iter().max().unwrap();
        assert!(most <= 10 * total.load(Ordering::Relaxed) / connections, "{path}: one connection had most of the answers: {answers:?}");
        // Of 200 connections some still wait for their first turn at this
        // point: that is for the workers of `docs/31-light-tasks.md`.
        assert!(connections > 64 || !answers.contains(&0), "{path}: a connection got no answer while others did: {answers:?}");
    }
    let _ = std::fs::remove_file(&exe);
}

/// The HTTP server of `examples/http`, which is `std/net/http`, with real connections: requests
/// that are right, requests that are wrong, many clients at once, and a
/// stop that leaves no memory behind.
#[test]
fn http_server_answers_requests() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpStream;
    use std::process::Stdio;
    use std::time::Duration;

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let exe = std::env::temp_dir().join(format!("nexus-http-{}", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nexus"))
        .args(["build", "examples/http/server.nx", "-o"])
        .arg(&exe)
        .current_dir(root)
        .status()
        .unwrap();
    assert!(status.success(), "the server did not build");
    let mut server = Command::new(&exe)
        .env("PORT", "0")
        .env("NEXUS_HTTP_CAN_STOP", "1")
        .env("NEXUS_LEAK_CHECK", "1")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // The first line says which port the system gave.
    let mut line = String::new();
    BufReader::new(server.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let port: u16 = line.trim().rsplit(':').next().unwrap().parse().unwrap_or_else(|_| panic!("no port in `{line}`"));

    let connect = || {
        let stream = TcpStream::connect(("127.0.0.1", port)).expect("a connection");
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        stream
    };
    // Sends `request` on a connection of its own and reads one answer.
    let ask = |request: &str| {
        let mut stream = connect();
        stream.write_all(request.as_bytes()).unwrap();
        read_answer(&mut stream, !request.starts_with("HEAD")).unwrap_or_else(|| panic!("no answer to {request:?}"))
    };
    let text = |answer: &Answer| String::from_utf8_lossy(&answer.body).into_owned();

    // Requests that are right.
    let answer = ask("GET /hello?name=NEXUS%20lang HTTP/1.1\r\nHost: x\r\n\r\n");
    assert_eq!(answer.status, "HTTP/1.1 200 OK");
    assert_eq!(text(&answer), "Hello, NEXUS lang!\n");
    assert!(answer.head.contains("Content-Type: text/plain; charset=utf-8\r\n"), "{}", answer.head);
    assert!(answer.head.contains("Connection: keep-alive\r\n"), "{}", answer.head);
    assert!(answer.head.contains(" GMT\r\n"), "{}", answer.head);
    assert_eq!(text(&ask("GET /sum?a=40&b=2 HTTP/1.1\r\nHost: x\r\n\r\n")), "42\n");
    assert_eq!(text(&ask("POST /echo HTTP/1.1\r\nHost: x\r\nContent-Length: 9\r\n\r\nsome body")), "some body");
    let answer = ask("HEAD /hello HTTP/1.1\r\nHost: x\r\n\r\n");
    assert_eq!(answer.status, "HTTP/1.1 200 OK");
    assert!(answer.head.contains("Content-Length: 14\r\n"), "{}", answer.head);
    let answer = ask("GET /hello HTTP/1.0\r\n\r\n");
    assert!(answer.head.contains("Connection: close\r\n"), "{}", answer.head);

    // Requests that the program does not serve.
    assert_eq!(ask("GET /nothing HTTP/1.1\r\nHost: x\r\n\r\n").status, "HTTP/1.1 404 Not Found");
    let answer = ask("POST /hello HTTP/1.1\r\nHost: x\r\n\r\n");
    assert_eq!(answer.status, "HTTP/1.1 405 Method Not Allowed");
    assert!(answer.head.contains("Allow: GET, HEAD\r\n"), "{}", answer.head);
    assert_eq!(ask("GET /sum?a=1 HTTP/1.1\r\nHost: x\r\n\r\n").status, "HTTP/1.1 400 Bad Request");

    // Requests that are not HTTP as the server reads it: each gets its
    // status, and the connection is closed.
    for (request, status) in [
        ("garbage\r\n\r\n", "400 Bad Request"),
        ("GET / HTTP/1.1\r\n\r\n", "400 Bad Request"),
        ("GET / HTTP/2.0\r\nHost: x\r\n\r\n", "505 HTTP Version Not Supported"),
        ("POST /echo HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: gzip\r\n\r\n", "501 Not Implemented"),
        ("POST /echo HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\nContent-Length: 4\r\n\r\nbody", "400 Bad Request"),
        ("POST /echo HTTP/1.1\r\nHost: x\r\nContent-Length: 2000000\r\n\r\n", "413 Content Too Large"),
        ("POST /echo HTTP/1.1\r\nHost: x\r\nContent-Length: 4\r\nContent-Length: 5\r\n\r\nbody", "400 Bad Request"),
    ] {
        let mut stream = connect();
        stream.write_all(request.as_bytes()).unwrap();
        let answer = read_answer(&mut stream, true).unwrap_or_else(|| panic!("no answer to {request:?}"));
        assert_eq!(answer.status, format!("HTTP/1.1 {status}"), "for {request:?}");
        assert!(answer.head.contains("Connection: close\r\n"), "{}", answer.head);
        let mut rest = Vec::new();
        assert_eq!(stream.read_to_end(&mut rest).unwrap_or(1), 0, "the connection stayed open after {request:?}");
    }
    // Headers that do not end.
    let mut stream = connect();
    let long = format!("GET / HTTP/1.1\r\nHost: x\r\nX-Long: {}\r\n", "a".repeat(10000));
    let _ = stream.write_all(long.as_bytes());
    assert_eq!(read_answer(&mut stream, true).unwrap().status, "HTTP/1.1 431 Request Header Fields Too Large");

    // One connection, three requests one after the other, then two sent
    // at once, then a body that comes in two parts.
    let mut stream = connect();
    for name in ["a", "b", "c"] {
        stream.write_all(format!("GET /hello?name={name} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).unwrap();
        assert_eq!(text(&read_answer(&mut stream, true).unwrap()), format!("Hello, {name}!\n"));
    }
    stream.write_all(b"GET /sum?a=1&b=2 HTTP/1.1\r\nHost: x\r\n\r\nGET /sum?a=3&b=4 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    assert_eq!(text(&read_answer(&mut stream, true).unwrap()), "3\n");
    assert_eq!(text(&read_answer(&mut stream, true).unwrap()), "7\n");
    stream.write_all(b"POST /echo HTTP/1.1\r\nHost: x\r\nContent-Length: 10\r\n\r\nfirst").unwrap();
    std::thread::sleep(Duration::from_millis(50));
    stream.write_all(b",then").unwrap();
    assert_eq!(text(&read_answer(&mut stream, true).unwrap()), "first,then");
    // A body in chunks, and the request after it.
    stream.write_all(b"POST /echo HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n6\r\nchunks\r\n3\r\n, 2\r\n0\r\n\r\nGET /sum?a=5&b=6 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    assert_eq!(text(&read_answer(&mut stream, true).unwrap()), "chunks, 2");
    assert_eq!(text(&read_answer(&mut stream, true).unwrap()), "11\n");
    // The client asks for the connection to be closed.
    stream.write_all(b"GET /hello HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
    assert!(read_answer(&mut stream, true).unwrap().head.contains("Connection: close\r\n"));
    let mut rest = Vec::new();
    assert_eq!(stream.read_to_end(&mut rest).unwrap_or(1), 0);

    // A body of one megabyte comes back as it was sent.
    let large: Vec<u8> = (0..1_048_576u32).map(|i| (i % 251) as u8).collect();
    let mut stream = connect();
    stream.write_all(format!("POST /echo HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n", large.len()).as_bytes()).unwrap();
    stream.write_all(&large).unwrap();
    assert!(read_answer(&mut stream, true).unwrap().body == large, "the large body changed");
    drop(stream);

    // A client that says nothing does not hold up the others: 8 clients
    // at once, each with 50 requests on one connection.
    let silent = connect();
    let clients: Vec<_> = (0..8)
        .map(|client| {
            std::thread::spawn(move || {
                let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
                stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
                for i in 0..50 {
                    stream.write_all(format!("GET /sum?a={client}&b={i} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).unwrap();
                    let answer = read_answer(&mut stream, true).expect("an answer");
                    assert_eq!(String::from_utf8_lossy(&answer.body), format!("{}\n", client + i));
                }
            })
        })
        .collect();
    for client in clients {
        client.join().expect("a client failed");
    }
    drop(silent);

    // The server stops, and has released every block it allocated.
    assert_eq!(text(&ask("POST /stop HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")), "stopping\n");
    let status = server.wait().unwrap();
    let _ = std::fs::remove_file(&exe);
    assert_eq!(status.code(), Some(0), "the server did not end cleanly");
}
