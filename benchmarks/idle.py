#!/usr/bin/env python3
"""Measures what connections that say nothing cost the three HTTP servers.

    python3 benchmarks/idle.py [connections] [directory]

The servers are those of `benchmarks/http.py`. Each is given
`connections` clients (default 10,000) that ask once and then keep
their connection open and say nothing, as the clients of a real
service do between requests. Then it is measured as in `http.py`: 16
more connections ask 400,000 times, three times, and the median counts.

The result is the memory the server holds and the threads it has with
the idle connections open, and the requests in a second it still
answers. The one in NEXUS gives a connection a thread only while it
has something to say (`net.serve_turns`, on `kqueue` or `epoll`); the
one in Rust has a thread for every connection; the one in Go has a
goroutine for every connection, on the poller of its runtime. It goes
to `directory` (default `benchmarks/results`) as `idle.md`.

Needs `cargo`, `rustc`, `go` and `clang` on the PATH, and a limit on
open files of twice `connections` and more, which the script asks for.
"""

import errno
import os
import resource
import socket
import statistics
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
ASKING = 16
REQUESTS = 400000
REQUEST = b"GET /hello?name=NEXUS HTTP/1.1\r\nHost: localhost\r\n\r\n"


def sh(args, cwd=None, env=None):
    return subprocess.run(args, cwd=cwd, env=env, check=True, capture_output=True, text=True).stdout.strip()


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def wait_for(port):
    for _ in range(100):
        try:
            socket.create_connection(("127.0.0.1", port), timeout=0.2).close()
            return
        except OSError:
            time.sleep(0.05)
    sys.exit(f"no server on port {port}")


def memory(pid):
    """The memory that a process holds now, in bytes."""
    return int(sh(["ps", "-o", "rss=", "-p", str(pid)])) * 1024


def threads(pid):
    """How many threads a process has now."""
    if sys.platform == "darwin":
        return len(sh(["ps", "-M", "-p", str(pid)]).splitlines()) - 1
    with open(f"/proc/{pid}/status") as status:
        return next(int(line.split()[1]) for line in status if line.startswith("Threads:"))


def idle_clients(port, count):
    """`count` connections that have asked once, been answered, and wait."""
    clients = []
    for _ in range(count):
        client = None
        # The ports of this machine for clients are some 16,000, and
        # one that was used stays taken for half a minute after its
        # connection is closed: the round before may still hold them.
        for _ in range(90):
            try:
                client = socket.create_connection(("127.0.0.1", port), timeout=10)
                break
            except OSError as error:
                if error.errno != errno.EADDRNOTAVAIL:
                    raise
                time.sleep(1)
        if client is None:
            sys.exit("no port left for a client")
        client.sendall(REQUEST)
        clients.append(client)
    for client in clients:
        answer = b""
        while b"Hello, NEXUS" not in answer:
            part = client.recv(4096)
            if not part:
                sys.exit("a server closed a connection that was to wait")
            answer += part
    return clients


def main():
    count = int(sys.argv[1]) if len(sys.argv) > 1 else 10000
    results = os.path.abspath(sys.argv[2]) if len(sys.argv) > 2 else os.path.join(HERE, "results")
    os.makedirs(results, exist_ok=True)
    # A socket for each client here and one in the server.
    soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
    wanted = 2 * count + 1000
    if soft < wanted:
        resource.setrlimit(resource.RLIMIT_NOFILE, (wanted if hard == resource.RLIM_INFINITY else min(wanted, hard), hard))
    sh(["cargo", "build", "--release", "--quiet", "--manifest-path", os.path.join(ROOT, "compiler", "Cargo.toml")])
    nexus = os.path.join(ROOT, "target", "release", "nexus")
    lines = [
        f"| Server | Memory with {count:,} idle connections (MB) | Threads | Requests/s beside them | Memory with none (MB) | Threads with none |",
        "|---|---:|---:|---:|---:|---:|",
    ]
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
            settings = dict(os.environ, PORT=str(port), CONNECTIONS=str(count + 1000))
            server = subprocess.Popen([exe], env=settings, stdout=subprocess.DEVNULL)
            try:
                wait_for(port)
                time.sleep(0.2)
                before = (memory(server.pid), threads(server.pid))
                clients = idle_clients(port, count)
                # Past the short time a thread stays with a connection.
                time.sleep(1)
                held, running = memory(server.pid), threads(server.pid)
                ask = [load, str(port), str(ASKING), str(REQUESTS), "keep"]
                sh(ask[:3] + [str(REQUESTS // 10), "keep"])
                rate = statistics.median(float(sh(ask)) for _ in range(3))
                for client in clients:
                    client.close()
                lines.append(
                    f"| {name} | {held / 1048576:.1f} | {running:,} | {rate:,.0f} "
                    f"| {before[0] / 1048576:.1f} | {before[1]} |"
                )
                print(f"{name:6} {held / 1048576:7.1f} MB  {running:6} threads  {rate:9.0f}/s")
            finally:
                server.terminate()
                server.wait()
    with open(os.path.join(results, "idle.md"), "w") as out:
        out.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
