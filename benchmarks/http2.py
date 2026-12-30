#!/usr/bin/env python3
"""Measures HTTP/2 in NEXUS beside Go, on Linux, in a container.

    python3 benchmarks/http2.py [part ...]

The parts, each of two to four minutes:

    server   examples/http2/server.nx and `net/http`, asked by h2load
    tls      the same over TLS 1.3 (examples/http2/tls.nx)
    small    the same without TLS, the server on 4 processors and h2load
             on the others
    grpc     examples/http2/grpc.nx and the gRPC library of Go, asked by
             the client of that library
    client   the client of `std/net/http2` and those of Go (`net/http`
             and the gRPC library), which ask the servers of Go

Without a part all are measured, and the result goes to
`benchmarks/results/linux-arm64-docker/http2.md`; with one or more it is
only printed. NEXUS is measured with a thread for each task
("nexus", `NEXUS_TASKS=0`) and with tasks that share threads ("nexus,
tasks", the default since 2026-12-30).
Everything has the settings that it has when nobody sets any.

What is compared takes turns: every number is the median of ROUNDS runs
of about a second, each with a server of its own that has answered
before. Who asks runs on the same machine, so requests a second say as
much about it as about the server. The processor time for a request is
that of the server alone, or of the client alone in the part `client`.

Needs `docker`, and takes the processors and memory that Docker is given:
they are written above the tables.
"""

import os
import platform
import re
import resource
import socket
import statistics
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RESULT = os.path.join(HERE, "results", "linux-arm64-docker", "http2.md")
PARTS = ["server", "tls", "small", "grpc", "client"]
ROUNDS, SECONDS, WARM = 5, 1.0, 0.5
WHO = ["nexus", "nexus, tasks", "go"]
# Connections, and requests at once on each; "body" sends 100,000 bytes
# and gets them back.
ASKED = [(1, 1, ""), (16, 1, ""), (256, 1, ""), (1000, 1, ""), (16, 32, ""), (256, 32, ""), (16, 1, "body")]
# Connections, and calls at once on all of them.
CALLED = [(1, 1), (1, 64), (8, 512)]


def outside(parts):
    image = "nexus-http2-bench"
    subprocess.run(["docker", "build", "-q", "-t", image, "-f", os.path.join(HERE, "http2", "Dockerfile"), ROOT], check=True)
    run = ["docker", "run", "--rm", "--name", image, "--ulimit", "nofile=100000:100000", image]
    lines = []
    with subprocess.Popen(run + ["python3", "/bench/http2.py", "--inside", *(parts or PARTS)], stdout=subprocess.PIPE, text=True) as inside:
        for line in inside.stdout:
            print(line, end="", flush=True)
            lines.append(line)
    if inside.returncode != 0:
        sys.exit("the measurement failed")
    if not parts:
        with open(RESULT, "w") as out:
            out.write("".join(lines))


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


class Server:
    """One of the servers, from its start to its end."""

    def __init__(self, who, kind, processors=""):
        self.port = free_port()
        env = dict(os.environ, PORT=str(self.port), CERT="/tmp/cert.pem", KEY="/tmp/key.pem")
        env["NEXUS_TASKS"] = "0" if who == "nexus" else "1"
        command = ["/bench/go-bench", kind] if who == "go" else ["/bench/nexus-" + kind]
        if processors:
            command = ["taskset", "-c", processors] + command
        self.process = subprocess.Popen(command, env=env, stdout=subprocess.DEVNULL)
        for _ in range(200):
            try:
                socket.create_connection(("127.0.0.1", self.port), timeout=0.2).close()
                return
            except OSError:
                time.sleep(0.02)
        sys.exit(f"{who} does not listen")

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()

    def processor_time(self):
        """In microseconds."""
        with open(f"/proc/{self.process.pid}/stat") as stat:
            fields = stat.read().rsplit(")", 1)[1].split()
        return (int(fields[11]) + int(fields[12])) * 1e6 / os.sysconf("SC_CLK_TCK")

    def memory(self):
        """The most that it has held, in MB."""
        with open(f"/proc/{self.process.pid}/status") as status:
            return int(re.search(r"VmHWM:\s+(\d+)", status.read())[1]) / 1024


def h2load(server, connections, streams, body, tls, processors):
    """Requests a second, the processor time of the server for each, and
    the 99th of 100 and the longest in ms, all without the first WARM
    seconds, in which the connections are opened."""
    log = "/dev/shm/h2load"
    if os.path.exists(log):
        os.remove(log)
    command = ["h2load", "-c", str(connections), "-m", str(streams), "-t", str(min(8, connections)), "--log-file=" + log]
    command += ["-D", f"{SECONDS * 1000:.0f}ms", f"--warm-up-time={WARM * 1000:.0f}ms"]
    if processors:
        command = ["taskset", "-c", processors] + command
    if tls:
        # The server in Go takes this one and OpenSSL another, if they may.
        command += ["--tls13-ciphers=TLS_AES_128_GCM_SHA256"]
    if body:
        command += ["-d", "/tmp/body"]
    target = "/" if body else "/hello?name=NEXUS"
    url = f"{'https' if tls else 'http'}://127.0.0.1:{server.port}{target}"
    with subprocess.Popen(command + [url], stdout=subprocess.PIPE, text=True) as asking:
        time.sleep(WARM + SECONDS * 0.1)
        before, begun = server.processor_time(), time.monotonic()
        time.sleep(SECONDS * 0.8)
        spent = (server.processor_time() - before) / (time.monotonic() - begun)
        out = asking.stdout.read()
    good = int(re.search(r"(\d+) succeeded, 0 failed, 0 errored", out)[1])
    assert not tls or "Cipher: TLS_AES_128_GCM_SHA256" in out, out
    # The answers are whole: h2load counts all bytes that came, without
    # those of the warm-up.
    came = int(re.search(r"\((\d+)\) total", out)[1])
    assert came >= (good - connections * streams) * (100000 if body else 14), out
    with open(log) as lines:
        times = sorted(int(line.split("\t")[2]) for line in lines)
    assert abs(len(times) - good) <= connections * streams, (len(times), out)
    rate = float(re.search(r"([\d.]+) req/s", out)[1])
    return rate, spent / rate, times[len(times) * 99 // 100] / 1000, times[-1] / 1000


def median(runs):
    return [statistics.median(values) for values in zip(*runs)]


def number(value):
    return f"{value:,.0f}" if value >= 100 else f"{value:.1f}" if value >= 10 else f"{value:.2f}"


def say(line=""):
    print(line, flush=True)


def table(first, rows, more=()):
    say(f"| {first} | Who | A second | Slowest and fastest run | Against Go | Processor time for each (µs) | 99th of 100 (ms) | Longest (ms) |" + "".join(f" {name} |" for name in more))
    say("|---|---|---:|---:|---:|---:|---:|---:|" + "---:|" * len(more))
    for what, runs in rows:
        go = median(runs["go"])[0]
        for who in WHO:
            rate, spent, late, longest, *rest = median(runs[who])
            rates = [run[0] for run in runs[who]]
            say(f"| {what} | {who} | {rate:,.0f} | {min(rates):,.0f} to {max(rates):,.0f} | {rate / go:.2f}x | {number(spent)} | {number(late)} | {number(longest)} |" + "".join(f" {number(value)} |" for value in rest))


def in_turns(run):
    """The runs of each, in another order every round."""
    runs = {who: [] for who in WHO}
    for i in range(ROUNDS):
        for who in WHO[i % 3 :] + WHO[: i % 3]:
            runs[who].append(run(who))
    return runs


def servers(kind, tls=False, server_on="", load_on=""):
    def rows():
        for connections, streams, body in ASKED:

            def run(who):
                with Server(who, kind, server_on) as server:
                    return (*h2load(server, connections, streams, body, tls, load_on), server.memory())

            yield f"{connections:,} × {streams}" + (", 100 kB there and back" if body else ""), in_turns(run)

    table("Connections × at once on each", rows(), ["Most memory (MB)"])


def ask(command):
    """What a client of ours prints, in ms, and its processor time for each."""
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    out = subprocess.run(command, capture_output=True, text=True)
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    assert out.returncode == 0, (command, out)
    rate, _, late, longest = map(float, out.stdout.split())
    return rate, (after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime) * 1e6, late / 1000, longest / 1000


def calls():
    def rows():
        for kind, what in (("say", "a call"), ("talk", "a message in an open call")):
            for connections, tasks in CALLED:

                def run(who):
                    with Server(who, "serve-grpc") as server:
                        command = ["/bench/go-bench", "ask", kind, f"http://127.0.0.1:{server.port}", str(connections), str(tasks)]
                        ask(command + ["0.2"])
                        before = server.processor_time()
                        rate, _, late, longest = ask(command + [str(SECONDS)])
                        spent = (server.processor_time() - before) / (rate * SECONDS)
                        return rate, spent, late, longest, server.memory()

                yield f"{what}, {tasks} at once on {connections}", in_turns(run)

    table("What", rows(), ["Most memory (MB)"])


def clients():
    def rows():
        for kind, what in (("get", "GET"), ("say", "a gRPC call"), ("talk", "a message in an open call")):
            for connections, tasks in CALLED:
                with Server("go", "serve" if kind == "get" else "serve-grpc") as server:
                    url = f"http://127.0.0.1:{server.port}" + ("/hello?name=NEXUS" if kind == "get" else "")

                    def run(who):
                        command = ["/bench/go-bench", "ask"] if who == "go" else ["/bench/nexus-client"]
                        command = ["env", "NEXUS_TASKS=" + ("0" if who == "nexus" else "1")] + command
                        rate, spent, late, longest = ask(command + [kind, url, str(connections), str(tasks), "1"])
                        return rate, spent / rate, late, longest

                    run("go")
                    yield f"{what}, {tasks} at once on {connections}", in_turns(run)

    table("What", rows())


def inside(parts):
    subprocess.run(
        "openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -keyout /tmp/key.pem -out /tmp/cert.pem -days 2 -subj /CN=localhost 2>/dev/null",
        shell=True, check=True,
    )
    with open("/tmp/body", "wb") as body:
        body.write(b"0123456789" * 10000)
    with open("/proc/meminfo") as meminfo:
        total = int(meminfo.readline().split()[1]) // 1024
    most = os.cpu_count()
    say("```")
    say(f"date: {time.strftime('%Y-%m-%d')}")
    say(f"system: Linux {platform.release()} {platform.machine()}, in Docker")
    say(f"processors: {most}, memory: {total:,} MB")
    say(open("/bench/go.version").read().strip())
    say(subprocess.run(["h2load", "--version"], capture_output=True, text=True).stdout.strip())
    say(subprocess.run(["openssl", "version"], capture_output=True, text=True).stdout.strip())
    say(f"each number: the median of {ROUNDS} runs of about {SECONDS:.0f} second")
    say("```")
    work = {
        "server": ("The server, without TLS", lambda: servers("serve")),
        "tls": ("The server, over TLS 1.3", lambda: servers("serve-tls", tls=True)),
        "small": (f"The server on 4 processors, h2load on the other {most - 4}", lambda: servers("serve", server_on="0-3", load_on=f"4-{most - 1}")),
        "grpc": ("A gRPC server, asked by the gRPC library of Go", calls),
        "client": ("The client, asking the servers of Go", clients),
    }
    for part in parts:
        title, measure = work[part]
        say(f"\n## {title}\n")
        measure()


if __name__ == "__main__":
    if sys.argv[1:2] == ["--inside"]:
        inside(sys.argv[2:])
    else:
        if set(sys.argv[1:]) - set(PARTS):
            sys.exit(__doc__)
        outside(sys.argv[1:])
