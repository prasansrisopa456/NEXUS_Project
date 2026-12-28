#!/usr/bin/env python3
"""Measures one message sent to many clients that wait, NEXUS beside Elixir.

    python3 benchmarks/broadcast.py [directory]

Each server holds 10,000 streams of server-sent events: that of
`benchmarks/broadcast/server.nx` on `std/net/http` and a mailbox each,
and that of `benchmarks/beam` on Bandit, a process each, which it finds
in a `Registry`. The client (`benchmarks/broadcast/load.go`) asks the
server to publish, and takes the time until the last stream has the
event. 2 ms after each publish a bystander asks `GET /hello` on another
connection, which shows what a broadcast does to everyone else.

The two are run in turns, 5 times each, 20 messages a time after 3 to
warm up. A figure is the median of all the messages; the range is that
of the medians of the runs. The result goes to `directory` (default
`benchmarks/results/linux-arm64-docker`) as `broadcast.md`.

With `--websocket`, the clients are WebSockets in rooms instead: the
server is `benchmarks/rooms/server.nx` on `std/net/websocket` and
`std/net/pubsub`, beside a `WebSock` of Bandit for each socket, found in
the same `Registry`. 10,000 in one room, then in 100 rooms of 100, where
each message goes to one room. The result is `websocket.md`.

    python3 benchmarks/broadcast.py --websocket [directory]

Needs `docker`, and takes the processors and memory that Docker is
given: they are written above the table. The image is that of
`benchmarks/beam.py`.
"""

import os
import platform
import statistics
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
CLIENTS, ROUNDS, WARMUP, RUNS = 10000, 20, 3, 5


def outside():
    sockets = sys.argv[1:2] == ["--websocket"]
    given = sys.argv[2:] if sockets else sys.argv[1:]
    results = os.path.abspath(given[0]) if given else os.path.join(HERE, "results", "linux-arm64-docker")
    os.makedirs(results, exist_ok=True)
    build = ["docker", "build", "-t", "nexus-beam-bench", "-f", os.path.join(HERE, "beam", "Dockerfile"), ROOT]
    subprocess.run(build, check=True)
    subprocess.run(
        ["docker", "run", "--rm", "--ulimit", "nofile=100000:100000", "-v", f"{results}:/results",
         "nexus-beam-bench", "python3", "/bench/broadcast.py", "--inside", "/results"]
        + (["--websocket"] if sockets else []),
        check=True,
    )


def processor_time(pid):
    """The processor time a process has used, all its threads, in seconds."""
    with open(f"/proc/{pid}/stat") as stat:
        fields = stat.read().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")


def one_run(idle, name, command, rooms):
    port = idle.free_port()
    settings = dict(os.environ, PORT=str(port), CONNECTIONS=str(CLIENTS + 1000), RELEASE_DISTRIBUTION="none")
    server = subprocess.Popen(command, env=settings, stdout=subprocess.DEVNULL)
    client = None
    try:
        idle.wait_for(port)
        time.sleep(1)
        # What is measured must be the server and not a script around it.
        with open(f"/proc/{server.pid}/comm") as comm:
            running = comm.read().strip()
        # The kernel keeps 15 bytes of a name.
        assert running == ("beam.smp" if name == "elixir" else os.path.basename(command[0])[:15]), running
        run = {"before": (idle.memory(server.pid), idle.threads(server.pid))}
        client = subprocess.Popen(
            ["/bench/broadcast_load", str(port), str(CLIENTS), str(ROUNDS), str(WARMUP)] + ([str(rooms)] if rooms else []),
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
        )

        def line():
            text = client.stdout.readline().split()
            if not text:
                sys.exit(f"the client of {name} ended early")
            return text

        def go_on():
            client.stdin.write("go\n")
            client.stdin.flush()

        assert line() == ["ready"]
        time.sleep(1)
        run["waiting"] = (idle.memory(server.pid), idle.threads(server.pid))
        used = processor_time(server.pid)
        go_on()
        rounds = []
        while (part := line())[0] == "round":
            rounds.append([int(figure) / 1000 for figure in part[1:]])
        assert part[0] == "cpu" and len(rounds) == ROUNDS and line() == ["done"]
        run["client"] = int(part[1]) / 1000
        run["server"] = (processor_time(server.pid) - used) * 1000 / (ROUNDS + WARMUP)
        run["after"] = (idle.memory(server.pid), idle.threads(server.pid))
        run["rounds"] = rounds
        go_on()
        assert client.wait() == 0
        return run
    finally:
        if client and client.poll() is None:
            client.kill()
        # A stream of Bandit does not read, so it learns of a client that
        # left when it next writes: asked to stop, the BEAM waits for
        # every one of them in turn.
        server.kill()
        server.wait()


def inside(results, sockets):
    import idle

    def sh(args):
        return subprocess.run(args, check=True, capture_output=True, text=True).stdout.strip()

    servers = {
        "nexus": ["/bench/server_rooms" if sockets else "/bench/server_broadcast"],
        "elixir": ["/beam/_build/prod/rel/bench/bin/bench", "start"],
    }

    def measure(rooms):
        runs = {name: [] for name in servers}
        for number in range(RUNS):
            for name, command in servers.items():
                run = one_run(idle, name, command, rooms)
                runs[name].append(run)
                last = statistics.median(part[1] for part in run["rounds"])
                print(f"run {number + 1}: {name:6} {last:7.1f} ms to the last", flush=True)
        return runs

    with open("/proc/meminfo") as meminfo:
        total = int(meminfo.readline().split()[1]) // 1024
    versions = [
        f"date: {time.strftime('%Y-%m-%d')}",
        f"system: Linux {platform.release()} {platform.machine()}, in Docker",
        f"processors: {os.cpu_count()}, memory: {total:,} MB",
        sh(["elixir", "--version"]).replace("\n\n", "\n"),
        "bandit: " + next(line.split('"')[3] for line in open("/beam/mix.lock") if line.startswith('  "bandit"')),
    ]

    def tables(runs, members):
        def figure(name, column):
            all_rounds = statistics.median(part[column] for run in runs[name] for part in run["rounds"])
            medians = [statistics.median(part[column] for part in run["rounds"]) for run in runs[name]]
            return all_rounds, min(medians), max(medians)

        def spread(name, column):
            middle, low, high = figure(name, column)
            return f"{middle:.1f} ({low:.1f} to {high:.1f})"

        def middle(name, take):
            return statistics.median(take(run) for run in runs[name])

        times = [
            f"| Server | To the last of {members:,} (ms) | To the first (ms) | A bystander's answer (ms) | Slowest bystander (ms) | Processor time of the server, a message (ms) | Of the client (ms) |",
            "|---|---:|---:|---:|---:|---:|---:|",
        ]
        held = [
            f"| Server | Memory with none (MB) | With {CLIENTS:,} streams (MB) | A stream (KB) | After the messages (MB) | Threads with none | With the streams | After the messages |",
            "|---|---:|---:|---:|---:|---:|---:|---:|",
        ]
        for name in servers:
            slowest = max(part[2] for run in runs[name] for part in run["rounds"])
            times.append(
                f"| {name} | {spread(name, 1)} | {spread(name, 0)} | {spread(name, 2)} | {slowest:.1f} "
                f"| {middle(name, lambda run: run['server']):.1f} | {middle(name, lambda run: run['client']):.1f} |"
            )
            stream = middle(name, lambda run: (run["waiting"][0] - run["before"][0]) / CLIENTS / 1024)
            held.append(
                f"| {name} | {middle(name, lambda run: run['before'][0]) / 1048576:.1f} "
                f"| {middle(name, lambda run: run['waiting'][0]) / 1048576:.1f} | {stream:.1f} "
                f"| {middle(name, lambda run: run['after'][0]) / 1048576:.1f} "
                f"| {middle(name, lambda run: run['before'][1]):.0f} | {middle(name, lambda run: run['waiting'][1]):.0f} "
                f"| {middle(name, lambda run: run['after'][1]):.0f} |"
            )
        ratio = figure("nexus", 1)[0] / figure("elixir", 1)[0]
        return (
            "\n".join(times) + "\n\n" + "\n".join(held)
            + f"\n\nTo the last of the {members:,} NEXUS takes {ratio:.2f} times the time of Elixir.\n"
        )

    report = "```\n" + "\n".join(versions) + "\n```\n"
    if sockets:
        for rooms in (1, 100):
            title = "One room of 10,000" if rooms == 1 else "100 rooms of 100, a message to one room"
            report += f"\n## {title}\n\n" + tables(measure(rooms), CLIENTS // rooms)
    else:
        report += "\n" + tables(measure(None), CLIENTS)
    print(report)
    with open(os.path.join(results, "websocket.md" if sockets else "broadcast.md"), "w") as out:
        out.write(report)


if __name__ == "__main__":
    if sys.argv[1:2] == ["--inside"]:
        sys.path.insert(0, HERE)
        inside(sys.argv[2], "--websocket" in sys.argv[3:])
    else:
        outside()
