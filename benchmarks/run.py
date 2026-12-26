#!/usr/bin/env python3
"""Builds and runs the benchmarks in NEXUS, Rust and Go.

    python3 benchmarks/run.py [runs] [directory]

Every program is built once, run once to warm up, and then run `runs`
times (default 10). The three programs of a benchmark must print the
same text. Results go to `directory` (default `benchmarks/results`):
`raw.csv` has every run, `summary.md` the median of each program, and
`environment.txt` the machine and the compiler versions.

Needs `cargo`, `rustc`, `go` and `clang` on the PATH.
"""

import csv
import os
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
BENCHMARKS = ["parse", "sort", "hashmap", "alloc", "graph", "churn"]
LANGUAGES = ["nexus", "rust", "go"]


def sh(args, cwd=None, env=None):
    return subprocess.run(args, cwd=cwd, env=env, check=True, capture_output=True, text=True).stdout.strip()


def build(language, name, work, nexus):
    """Builds one program; returns its path and the build time in seconds."""
    exe = os.path.join(work, f"{language}_{name}")
    start = time.perf_counter()
    if language == "nexus":
        # Without the cache, so that the time is that of a full build.
        env = dict(os.environ, NEXUS_NO_CACHE="1")
        sh([nexus, "build", f"{name}.nx", "-o", exe], cwd=os.path.join(work, "nexus"), env=env)
    elif language == "rust":
        sh(["rustc", "-C", "opt-level=3", "-o", exe, os.path.join(HERE, "rust", f"{name}.rs")])
    else:
        sh(["go", "build", "-o", exe, os.path.join(HERE, "go", f"{name}.go")])
    return exe, time.perf_counter() - start


def run(exe):
    """Runs a program; returns its output, wall time and peak memory."""
    start = time.perf_counter()
    process = subprocess.Popen([exe], stdout=subprocess.PIPE)
    output = process.stdout.read().decode()
    _, status, usage = os.wait4(process.pid, 0)
    seconds = time.perf_counter() - start
    if status != 0:
        sys.exit(f"{exe} failed with status {status}")
    # macOS reports bytes, Linux kilobytes.
    peak = usage.ru_maxrss if sys.platform == "darwin" else usage.ru_maxrss * 1024
    return output, seconds, peak


def processor():
    """The name of the processor, as the system gives it."""
    if sys.platform == "darwin":
        return sh(["sysctl", "-n", "machdep.cpu.brand_string"])
    try:
        with open("/proc/cpuinfo") as info:
            for line in info:
                if line.startswith("model name"):
                    return line.split(":", 1)[1].strip()
    except OSError:
        pass
    return platform.processor() or "unknown processor"


def main():
    runs = int(sys.argv[1]) if len(sys.argv) > 1 else 10
    results = os.path.abspath(sys.argv[2]) if len(sys.argv) > 2 else os.path.join(HERE, "results")
    os.makedirs(results, exist_ok=True)
    sh(["cargo", "build", "--release", "--quiet", "--manifest-path", os.path.join(ROOT, "compiler", "Cargo.toml")])
    nexus = os.path.join(ROOT, "target", "release", "nexus")

    environment = [
        f"date: {time.strftime('%Y-%m-%d')}",
        f"machine: {platform.machine()}, {processor()}",
        f"system: {platform.system()} {platform.mac_ver()[0] or platform.release()}",
        f"nexus: commit {sh(['git', 'describe', '--always', '--dirty=, with changes that are not committed'], cwd=ROOT)}, clang -O2",
        f"clang: {sh(['clang', '--version']).splitlines()[0]}",
        f"rust: {sh(['rustc', '--version'])}, -C opt-level=3",
        f"go: {sh(['go', 'version'])}",
        f"runs: 1 to warm up, then {runs}; the summary gives the median",
    ]
    with open(os.path.join(results, "environment.txt"), "w") as out:
        out.write("\n".join(environment) + "\n")

    rows, summary = [], []
    with tempfile.TemporaryDirectory() as work:
        # The hash map benchmark imports the map of the JSON example.
        shutil.copytree(os.path.join(HERE, "nexus"), os.path.join(work, "nexus"))
        shutil.copy(os.path.join(ROOT, "examples", "json", "map.nx"), os.path.join(work, "nexus"))
        for name in BENCHMARKS:
            expected = None
            for language in LANGUAGES:
                exe, build_seconds = build(language, name, work, nexus)
                output, _, _ = run(exe)
                if expected is None:
                    expected = output
                elif output != expected:
                    sys.exit(f"{name}: {language} printed\n{output}\nbut nexus printed\n{expected}")
                times, peaks = [], []
                for index in range(runs):
                    _, seconds, peak = run(exe)
                    times.append(seconds)
                    peaks.append(peak)
                    rows.append([name, language, index + 1, f"{seconds:.4f}", peak])
                summary.append([name, language, statistics.median(times), min(times), max(times), statistics.median(peaks), build_seconds, os.path.getsize(exe)])
                print(f"{name:8} {language:6} {statistics.median(times) * 1000:8.1f} ms")

    with open(os.path.join(results, "raw.csv"), "w", newline="") as out:
        writer = csv.writer(out)
        writer.writerow(["benchmark", "language", "run", "seconds", "peak_rss_bytes"])
        writer.writerows(rows)

    median = {(name, language): value for name, language, value, *_ in summary}
    lines = [
        "| Benchmark | Language | Median (ms) | Min (ms) | Max (ms) | Against Rust | Peak memory (MB) | Build (s) | Executable (KB) |",
        "|---|---|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for name, language, mid, low, high, peak, build_seconds, size in summary:
        ratio = mid / median[(name, "rust")]
        lines.append(
            f"| {name} | {language} | {mid * 1000:.1f} | {low * 1000:.1f} | {high * 1000:.1f} | {ratio:.2f}x "
            f"| {peak / 1048576:.1f} | {build_seconds:.2f} | {size / 1024:.0f} |"
        )
    with open(os.path.join(results, "summary.md"), "w") as out:
        out.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
