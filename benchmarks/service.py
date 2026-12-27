#!/usr/bin/env python3
"""Measures the service of `examples/service` against the same in Go.

    python3 benchmarks/service.py [runs] [directory]

Both answer `GET /me` for a token signed with HS256: the token is
checked (signature, algorithm, expiry), the answer is JSON, and each
request gets an id, the security headers, and a JSON line in the log,
which goes nowhere. The one in NEXUS is `std/net/http` with its
middleware and the `jwt` package, which holds a thread for a
connection only while it has a request; the one in Go is `net/http` and
the rest of its standard library, a goroutine for every connection.
`benchmarks/http/load` asks from 16 connections at once, on the same
machine.

Two ways of asking are measured, `runs` times each (default 5) after a
round to warm up: 200,000 requests on connections that stay open, and
20,000 requests with a new connection for each. The result is the
median number of requests in a second, and the memory of the server
after the last round.

Then the database, a SQLite file with the same tables and settings in
both (WAL, `synchronous = NORMAL`, foreign keys): 200,000 times
`GET /notes/1`, which reads one row by its key, and 50,000 times
`POST /notes`, which adds a row, each a transaction of its own. The
one in NEXUS is `packages/sqlite` on the SQLite of the system, with a
pool of connections; the one in Go is `database/sql` with
`github.com/mattn/go-sqlite3`, which brings its own SQLite, and
statements prepared once.

The results go to `directory` (default `benchmarks/results`) as
`service.md`.

Needs `cargo`, `go`, `clang` and `curl` on the PATH, and the network the first
time, for the driver of Go.
"""

import base64
import hashlib
import hmac
import json
import os
import statistics
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from http import HERE, ROOT, CONNECTIONS, sh, free_port, wait_for, memory  # noqa: E402  (benchmarks/http.py)

KEPT, NEW = 200000, 20000
READS, WRITES = 200000, 50000
KEY = "a key of the benchmark, 32 bytes"


def token():
    def part(value):
        return base64.urlsafe_b64encode(json.dumps(value, separators=(",", ":")).encode()).rstrip(b"=")
    signed = part({"alg": "HS256", "typ": "JWT"}) + b"." + part({"sub": "ann", "exp": 4102444800})
    mark = base64.urlsafe_b64encode(hmac.new(KEY.encode(), signed, hashlib.sha256).digest()).rstrip(b"=")
    return (signed + b"." + mark).decode()


def main():
    runs = int(sys.argv[1]) if len(sys.argv) > 1 else 5
    results = os.path.abspath(sys.argv[2]) if len(sys.argv) > 2 else os.path.join(HERE, "results")
    os.makedirs(results, exist_ok=True)
    sh(["cargo", "build", "--release", "--quiet", "--manifest-path", os.path.join(ROOT, "compiler", "Cargo.toml")])
    nexus = os.path.join(ROOT, "target", "release", "nexus")
    lines = [
        "| Service | Connections kept open (requests/s) | Against Go | A new connection each (requests/s) | Against Go | Memory after (MB) | Executable (KB) |",
        "|---|---:|---:|---:|---:|---:|---:|",
    ]
    rows = []
    stored = []
    asked = dict(os.environ, LOAD_TARGET="/me", LOAD_TOKEN=token(), LOAD_EXPECT='{"user":"ann"}')
    with tempfile.TemporaryDirectory() as work:
        load = os.path.join(work, "load")
        sh(["go", "build", "-o", load, "load.go"], cwd=os.path.join(HERE, "http", "load"))
        servers = {name: os.path.join(work, "service_" + name) for name in ("nexus", "go")}
        sh([nexus, "build", "-o", servers["nexus"]], cwd=os.path.join(ROOT, "examples", "service"),
           env=dict(os.environ, NEXUS_NO_CACHE="1"))
        sh(["go", "build", "-o", servers["go"], "server.go"], cwd=os.path.join(HERE, "service", "go"))
        for name, exe in servers.items():
            port = free_port()
            settings = dict(os.environ, PORT=str(port), JWT_KEY=KEY, SERVICE_USER="ann", SERVICE_PASSWORD="unused",
                            DATABASE=os.path.join(work, name + ".db"))
            server = subprocess.Popen([exe], env=settings, cwd=work, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            try:
                wait_for(port)
                rates = {}
                for how, count in (("keep", KEPT), ("new", NEW)):
                    ask = [load, str(port), str(CONNECTIONS), str(count), how]
                    sh(ask[:3] + [str(count // 10), how], env=asked)
                    rates[how] = statistics.median(float(sh(ask, env=asked)) for _ in range(runs))
                # One note to read, added through the service, and the
                # answer both must give for it but for the time.
                # (`curl`, because `benchmarks/http.py` hides the `http`
                # of Python from `urllib` in this directory.)
                curl = ["curl", "-sS", "-H", "Authorization: Bearer " + asked["LOAD_TOKEN"], f"http://127.0.0.1:{port}/notes"]
                sh(curl + ["-d", '{"text":"milk"}'])
                answer = sh(curl[:-1] + [curl[-1] + "/1"])
                found = json.loads(answer)
                assert (found["id"], found["text"]) == (1, "milk") and len(found["created"]) == 20, answer
                read = dict(asked, LOAD_TARGET="/notes/1", LOAD_EXPECT=answer)
                write = dict(asked, LOAD_TARGET="/notes", LOAD_BODY='{"text":"milk"}')
                for how, count, env in (("read", READS, read), ("write", WRITES, write)):
                    ask = [load, str(port), str(CONNECTIONS), str(count), "keep"]
                    sh(ask[:3] + [str(count // 10), "keep"], env=env)
                    rates[how] = statistics.median(float(sh(ask, env=env)) for _ in range(runs))
                rows.append((name, rates["keep"], rates["new"], memory(server.pid), os.path.getsize(exe)))
                stored.append((name, rates["read"], rates["write"]))
                print(f"{name:6} kept {rates['keep']:9.0f}/s   new {rates['new']:8.0f}/s   "
                      f"read {rates['read']:9.0f}/s   write {rates['write']:8.0f}/s")
            finally:
                server.terminate()
                server.wait()
    go = next(row for row in rows if row[0] == "go")
    for name, kept, new, held, size in rows:
        lines.append(
            f"| {name} | {kept:,.0f} | {kept / go[1]:.2f}x | {new:,.0f} | {new / go[2]:.2f}x "
            f"| {held / 1048576:.1f} | {size / 1024:.0f} |"
        )
    lines += [
        "",
        "| Service | A row read (requests/s) | Against Go | A row added (requests/s) | Against Go |",
        "|---|---:|---:|---:|---:|",
    ]
    go = next(row for row in stored if row[0] == "go")
    for name, read, write in stored:
        lines.append(f"| {name} | {read:,.0f} | {read / go[1]:.2f}x | {write:,.0f} | {write / go[2]:.2f}x |")
    with open(os.path.join(results, "service.md"), "w") as out:
        out.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
