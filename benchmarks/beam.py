#!/usr/bin/env python3
"""Measures the HTTP server of NEXUS beside one in Elixir, on Linux, in a container.

    python3 benchmarks/beam.py [directory]

The servers in Rust and Go of `benchmarks/http.py` run beside them, so
that the numbers can be read against the other tables. The one in
Elixir is `benchmarks/beam`, on Bandit. All four answer
`GET /hello?name=NEXUS`, and the asking is that of `benchmarks/http.py`
and `benchmarks/idle.py`: 16 connections at once; 400,000 requests on
connections that stay open and 20,000 with a new connection each, the
median of 5 runs after one to warm up; then 10,000 connections that ask
once and say nothing, with 400,000 requests beside them, the median of
3. The result goes to `directory` (default
`benchmarks/results/linux-arm64-docker`) as `beam.md`.

Needs `docker`, and takes the processors and memory that Docker is
given: they are written above the tables.
"""

import os
import platform
import statistics
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
ASKING, KEPT, NEW, IDLE, RUNS = 16, 400000, 20000, 10000, 5


def outside():
    results = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else os.path.join(HERE, "results", "linux-arm64-docker")
    os.makedirs(results, exist_ok=True)
    build = ["docker", "build", "-t", "nexus-beam-bench", "-f", os.path.join(HERE, "beam", "Dockerfile"), ROOT]
    subprocess.run(build, check=True)
    subprocess.run(
        ["docker", "run", "--rm", "--ulimit", "nofile=100000:100000", "-v", f"{results}:/results", "nexus-beam-bench"],
        check=True,
    )


def inside(results):
    import idle

    def sh(args):
        return subprocess.run(args, check=True, capture_output=True, text=True).stdout.strip()

    servers = {
        "nexus": ["/bench/server_nexus"],
        "elixir": ["/beam/_build/prod/rel/bench/bin/bench", "start"],
        "rust": ["/bench/server_rust"],
        "go": ["/bench/server_go"],
    }

    def start(name, connections=None):
        port = idle.free_port()
        settings = dict(os.environ, PORT=str(port), RELEASE_DISTRIBUTION="none")
        if connections:
            settings["CONNECTIONS"] = str(connections)
        server = subprocess.Popen(servers[name], env=settings, stdout=subprocess.DEVNULL)
        idle.wait_for(port)
        time.sleep(1)
        # What is measured must be the server and not a script around it.
        with open(f"/proc/{server.pid}/comm") as comm:
            running = comm.read().strip()
        assert running == ("beam.smp" if name == "elixir" else f"server_{name}"), running
        return server, port

    def end(server):
        server.terminate()
        server.wait()

    def ask(port, how, count, runs):
        command = ["/bench/load", str(port), str(ASKING), str(count), how]
        sh(command[:3] + [str(count // 10), how])
        rates = [float(sh(command)) for _ in range(runs)]
        return statistics.median(rates), min(rates), max(rates)

    def spread(rate):
        return f"{rate[0]:,.0f} ({rate[1]:,.0f} to {rate[2]:,.0f})"

    def mb(held):
        return f"{held / 1048576:.1f}"

    with open("/proc/meminfo") as meminfo:
        total = int(meminfo.readline().split()[1]) // 1024
    versions = [
        f"date: {time.strftime('%Y-%m-%d')}",
        f"system: Linux {platform.release()} {platform.machine()}, in Docker",
        f"processors: {os.cpu_count()}, memory: {total:,} MB",
        sh(["elixir", "--version"]).replace("\n\n", "\n"),
        "bandit: " + next(line.split('"')[3] for line in open("/beam/mix.lock") if line.startswith('  "bandit"')),
        open("/bench/go.version").read().strip(),
    ]
    open_table = [
        "| Server | Connections kept open (requests/s) | A new connection each (requests/s) | Memory after (MB) |",
        "|---|---:|---:|---:|",
    ]
    for name in servers:
        server, port = start(name)
        try:
            kept = ask(port, "keep", KEPT, RUNS)
            new = ask(port, "new", NEW, RUNS)
            open_table.append(f"| {name} | {spread(kept)} | {spread(new)} | {mb(idle.memory(server.pid))} |")
            print(open_table[-1], flush=True)
        finally:
            end(server)
    idle_table = [
        f"| Server | Memory with {IDLE:,} idle connections (MB) | Threads | Requests/s beside them | Memory with none (MB) | Threads with none |",
        "|---|---:|---:|---:|---:|---:|",
    ]
    for name in servers:
        server, port = start(name, IDLE + 1000)
        try:
            before = idle.memory(server.pid), idle.threads(server.pid)
            clients = idle.idle_clients(port, IDLE)
            time.sleep(1)
            held, running = idle.memory(server.pid), idle.threads(server.pid)
            rate = ask(port, "keep", KEPT, 3)
            # The connections have to be there still when the asking ends.
            for client in clients:
                client.setblocking(False)
                try:
                    assert client.recv(1) != b"", "a server closed a connection that was to wait"
                except BlockingIOError:
                    pass
                client.close()
            idle_table.append(f"| {name} | {mb(held)} | {running:,} | {spread(rate)} | {mb(before[0])} | {before[1]} |")
            print(idle_table[-1], flush=True)
        finally:
            end(server)
    with open(os.path.join(results, "beam.md"), "w") as out:
        out.write("```\n" + "\n".join(versions) + "\n```\n\n" + "\n".join(open_table) + "\n\n" + "\n".join(idle_table) + "\n")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--inside"]:
        sys.path.insert(0, HERE)
        inside(sys.argv[2])
    else:
        outside()
