#!/usr/bin/env python3
"""Measures how long a larger program takes to compile, in NEXUS, Rust and Go.

    python3 benchmarks/compile.py [directory]

There is no large program in NEXUS yet, so this writes one: the same
program in the three languages, made of units. A unit is a struct and
five functions that use a list, a string, an `Option` and a `match`.
The program is written with 100, 1,000 and 5,000 units, and each is
built three times; the result is the median.

For NEXUS the steps are timed apart: checking only, writing LLVM IR,
a whole build, which is the IR and then `clang -O2`, and a build with
`--quick`, which leaves the optimization out. Rust is built
without and with optimization, Go as `go build` does it, with the
source changed before each build so that nothing of it is kept from
the build before. The programs must print the same number.

Results go to `directory` (default `benchmarks/results`) as
`compile.md`. Needs `cargo`, `rustc`, `go` and `clang` on the PATH.
"""

import os
import statistics
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
SIZES = [100, 1000, 5000]
GROUP = 50
REPEATS = 3

NEXUS_UNIT = """struct Point{k} {{
    x: i64,
    y: i64,
}}

fn make{k}(n: i64) -> Point{k} {{
    Point{k} {{ x: n, y: n * 2 + {k} }}
}}

fn total{k}(count: i32) -> i64 {{
    let mut values: List<i64> = list_new()
    let mut i = 0
    while i < count {{
        let point = make{k}(i as i64)
        list_push(&mut values, point.x + point.y)
        i += 1
    }}
    let mut sum: i64 = 0
    i = 0
    while i < list_len(&values) {{
        sum += values[i]
        i += 1
    }}
    sum
}}

fn label{k}(n: i64) -> String {{
    let mut text = string_from("unit")
    string_push_int(&mut text, n)
    text
}}

fn pick{k}(n: i64) -> Option<i64> {{
    if n % 2 == 0 {{
        Option.Some(n + {k})
    }} else {{
        Option.None
    }}
}}

fn run{k}() -> i64 {{
    let mut sum = total{k}(10)
    let text = label{k}(sum)
    sum += string_len(&text) as i64
    match pick{k}(sum) {{
        Option.Some(n) => sum += n,
        Option.None => sum -= 1,
    }}
    sum
}}

"""

RUST_UNIT = """struct Point{k} {{
    x: i64,
    y: i64,
}}

fn make{k}(n: i64) -> Point{k} {{
    Point{k} {{ x: n, y: n * 2 + {k} }}
}}

fn total{k}(count: i32) -> i64 {{
    let mut values: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < count {{
        let point = make{k}(i as i64);
        values.push(point.x + point.y);
        i += 1;
    }}
    let mut sum: i64 = 0;
    let mut i = 0;
    while i < values.len() {{
        sum += values[i];
        i += 1;
    }}
    sum
}}

fn label{k}(n: i64) -> String {{
    let mut text = String::from("unit");
    text.push_str(&n.to_string());
    text
}}

fn pick{k}(n: i64) -> Option<i64> {{
    if n % 2 == 0 {{
        Some(n + {k})
    }} else {{
        None
    }}
}}

fn run{k}() -> i64 {{
    let mut sum = total{k}(10);
    let text = label{k}(sum);
    sum += text.len() as i64;
    match pick{k}(sum) {{
        Some(n) => sum += n,
        None => sum -= 1,
    }}
    sum
}}

"""

GO_UNIT = """type Point{k} struct {{
	x int64
	y int64
}}

func make{k}(n int64) Point{k} {{
	return Point{k}{{x: n, y: n*2 + {k}}}
}}

func total{k}(count int) int64 {{
	values := []int64{{}}
	for i := 0; i < count; i++ {{
		point := make{k}(int64(i))
		values = append(values, point.x+point.y)
	}}
	var sum int64
	for i := 0; i < len(values); i++ {{
		sum += values[i]
	}}
	return sum
}}

func label{k}(n int64) string {{
	return "unit" + strconv.FormatInt(n, 10)
}}

func pick{k}(n int64) (int64, bool) {{
	if n%2 == 0 {{
		return n + {k}, true
	}}
	return 0, false
}}

func run{k}() int64 {{
	sum := total{k}(10)
	text := label{k}(sum)
	sum += int64(len(text))
	if n, ok := pick{k}(sum); ok {{
		sum += n
	}} else {{
		sum -= 1
	}}
	return sum
}}

"""


def program(language, units):
    """The text of the program with this many units."""
    groups = [range(start, min(start + GROUP, units)) for start in range(0, units, GROUP)]
    if language == "nexus":
        out = [NEXUS_UNIT.format(k=k) for k in range(units)]
        for index, group in enumerate(groups):
            out.append(f"fn group{index}() -> i64 {{\n    let mut sum: i64 = 0\n")
            out.extend(f"    sum += run{k}()\n" for k in group)
            out.append("    sum\n}\n\n")
        out.append("fn main() {\n    let mut sum: i64 = 0\n")
        out.extend(f"    sum += group{index}()\n" for index in range(len(groups)))
        out.append("    print(sum)\n}\n")
    elif language == "rust":
        out = [RUST_UNIT.format(k=k) for k in range(units)]
        for index, group in enumerate(groups):
            out.append(f"fn group{index}() -> i64 {{\n    let mut sum: i64 = 0;\n")
            out.extend(f"    sum += run{k}();\n" for k in group)
            out.append("    sum\n}\n\n")
        out.append("fn main() {\n    let mut sum: i64 = 0;\n")
        out.extend(f"    sum += group{index}();\n" for index in range(len(groups)))
        out.append('    println!("{sum}");\n}\n')
    else:
        out = ['package main\n\nimport (\n\t"fmt"\n\t"strconv"\n)\n\n']
        out.extend(GO_UNIT.format(k=k) for k in range(units))
        for index, group in enumerate(groups):
            out.append(f"func group{index}() int64 {{\n\tvar sum int64\n")
            out.extend(f"\tsum += run{k}()\n" for k in group)
            out.append("\treturn sum\n}\n\n")
        out.append("func main() {\n\tvar sum int64\n")
        out.extend(f"\tsum += group{index}()\n" for index in range(len(groups)))
        out.append("\tfmt.Println(sum)\n}\n")
    return "".join(out)


def timed(args, cwd, env=None):
    """The median time of a command, in seconds."""
    times = []
    for index in range(REPEATS):
        if args[0] == "go":
            # Go keeps what it built; a new last line makes it build again,
            # with its own library still kept, as in daily work.
            with open(os.path.join(cwd, "big.go"), "a") as out:
                out.write(f"// build {index}\n")
        start = time.perf_counter()
        subprocess.run(args, cwd=cwd, env=env, check=True, capture_output=True)
        times.append(time.perf_counter() - start)
    return statistics.median(times)


def main():
    results = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else os.path.join(HERE, "results")
    os.makedirs(results, exist_ok=True)
    subprocess.run(
        ["cargo", "build", "--release", "--quiet", "--manifest-path", os.path.join(ROOT, "compiler", "Cargo.toml")],
        check=True,
    )
    nexus = os.path.join(ROOT, "target", "release", "nexus")
    # Without the cache, so that every build is a full build.
    env = dict(os.environ, NEXUS_NO_CACHE="1")
    steps = [
        ("NEXUS, check only", "nexus", [nexus, "check", "big.nx"]),
        ("NEXUS, to LLVM IR", "nexus", [nexus, "emit-llvm", "big.nx"]),
        ("NEXUS, whole build", "nexus", [nexus, "build", "big.nx", "-o", "big_nexus"]),
        ("NEXUS, quick build", "nexus", [nexus, "build", "big.nx", "--quick", "-o", "big_nexus0"]),
        ("Rust, no optimization", "rust", ["rustc", "-o", "big_rust0", "big.rs"]),
        ("Rust, optimized", "rust", ["rustc", "-C", "opt-level=3", "-o", "big_rust", "big.rs"]),
        ("Go", "go", ["go", "build", "-o", "big_go", "big.go"]),
    ]
    lines = [
        "| Units | Lines of NEXUS | " + " | ".join(name for name, _, _ in steps) + " |",
        "|---:|---:|" + "---:|" * len(steps),
    ]
    for units in SIZES:
        with tempfile.TemporaryDirectory() as work:
            sizes = {}
            for language, extension in (("nexus", "nx"), ("rust", "rs"), ("go", "go")):
                text = program(language, units)
                sizes[language] = text.count("\n")
                with open(os.path.join(work, "big." + extension), "w") as out:
                    out.write(text)
            row = [timed(args, work, env) for _, _, args in steps]
            printed = {
                exe: subprocess.run([os.path.join(work, exe)], check=True, capture_output=True, text=True).stdout
                for exe in ("big_nexus", "big_nexus0", "big_rust0", "big_rust", "big_go")
            }
            if len(set(printed.values())) != 1:
                sys.exit(f"{units} units: the programs do not print the same: {printed}")
            lines.append(
                f"| {units:,} | {sizes['nexus']:,} | " + " | ".join(f"{seconds:.2f} s" for seconds in row) + " |"
            )
            print(lines[-1])
    with open(os.path.join(results, "compile.md"), "w") as out:
        out.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
