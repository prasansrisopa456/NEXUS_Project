#!/usr/bin/env python3
"""Measures the HTTP server of `examples/http`, on `std/net/http`, against one in Rust and one in Go.

    python3 benchmarks/http.py [runs] [directory]

The three servers answer `GET /hello?name=NEXUS` with the same text.
The one in NEXUS uses the HTTP of its standard library and the one in
Rust is written on sockets, with a thread for every connection; the one in
NEXUS holds a thread for a connection only while it has a request; the one in Go uses the HTTP of its library,
with a goroutine for every connection. `benchmarks/http/load` asks from
16 connections at once, on the same machine, so the numbers say as much
about the system as about the servers.

Two ways of asking are measured, `runs` times each (default 5) after a
round to warm up: 400,000 requests on connections that stay open, and
20,000 requests with a new connection for each. The result is the
median number of requests in a second, and the memory of the server
after the last round. It goes to `directory` (default
`benchmarks/results`) as `http.md`.

Needs `cargo`, `rustc`, `go` and `clang` on the PATH.
"""

import os
import socket
import statistics
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
CONNECTIONS = 16
KEPT, NEW = 400000, 20000


def sh(args, cwd=None, env=None):
    return subprocess.run(args, cwd=cwd, env=env, check=True, capture_output=True, text=True).stdout.strip()


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def wait_for(port):
    for _ in range(200):
        try:
            socket.create_connection(("127.0.0.1", port), timeout=0.2).close()
            return
        except OSError:
            time.sleep(0.05)
    sys.exit(f"no server on port {port}")


def memory(pid):
    """The memory that a process holds now, in bytes."""
    return int(sh(["ps", "-o", "rss=", "-p", str(pid)])) * 1024


def main():
    runs = int(sys.argv[1]) if len(sys.argv) > 1 else 5
    results = os.path.abspath(sys.argv[2]) if len(sys.argv) > 2 else os.path.join(HERE, "results")
    os.makedirs(results, exist_ok=True)
    sh(["cargo", "build", "--release", "--quiet", "--manifest-path", os.path.join(ROOT, "compiler", "Cargo.toml")])
    nexus = os.path.join(ROOT, "target", "release", "nexus")
    lines = [
        "| Server | Connections kept open (requests/s) | Against Rust | A new connection each (requests/s) | Against Rust | Memory after (MB) | Executable (KB) |",
        "|---|---:|---:|---:|---:|---:|---:|",
    ]
    rows = []
    with tempfile.TemporaryDirectory() as work:
        load = os.path.join(work, "load")
        sh(["go", "build", "-o", load, "load.go"], cwd=os.path.join(HERE, "http", "load"))
        servers = {name: os.path.join(work, "server_" + name) for name in ("nexus", "rust", "go")}
        sh([nexus, "build", "server.nx", "-o", servers["nexus"]], cwd=os.path.join(ROOT, "examples", "http"),
           env=dict(os.environ, NEXUS_NO_CACHE="1"))
        sh(["rustc", "-C", "opt-level=3", "-o", servers["rust"], os.path.join(HERE, "http", "rust", "server.rs")])
        sh(["go", "build", "-o", servers["go"], "server.go"], cwd=os.path.join(HERE, "http", "go"))
        for name, exe in servers.items():
            port = free_port()
            server = subprocess.Popen([exe], env=dict(os.environ, PORT=str(port)), stdout=subprocess.DEVNULL)
            try:
                wait_for(port)
                rates = {}
                for how, count in (("keep", KEPT), ("new", NEW)):
                    ask = [load, str(port), str(CONNECTIONS), str(count), how]
                    sh(ask[:3] + [str(count // 10), how])
                    rates[how] = statistics.median(float(sh(ask)) for _ in range(runs))
                rows.append((name, rates["keep"], rates["new"], memory(server.pid), os.path.getsize(exe)))
                print(f"{name:6} kept {rates['keep']:9.0f}/s   new {rates['new']:8.0f}/s")
            finally:
                server.terminate()
                server.wait()
    rust = next(row for row in rows if row[0] == "rust")
    for name, kept, new, held, size in rows:
        lines.append(
            f"| {name} | {kept:,.0f} | {kept / rust[1]:.2f}x | {new:,.0f} | {new / rust[2]:.2f}x "
            f"| {held / 1048576:.1f} | {size / 1024:.0f} |"
        )
    with open(os.path.join(results, "http.md"), "w") as out:
        out.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
