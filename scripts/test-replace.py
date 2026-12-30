#!/usr/bin/env python3
"""A server that is replaced by a new version of itself, many times, while
clients ask it without a pause (`std/service`). Needs Go and openssl.

    python3 scripts/test-replace.py [TIMES] [CLIENTS]

`NEXUS` names the compiler; without it, `target/release/nexus` of this
repository is built. The server and the client are in `tests/service`.
Half of the clients speak HTTP/1.1 and half HTTP/2, and each request is
one that the client cannot send again without a word. It runs four times:
in the clear and over TLS, with tasks that share threads and, with
`NEXUS_TASKS=0`, with a thread for each task.

It passes when every request was answered, every version took its place,
and none is left when the last one was asked to end.
"""

import os
import re
import signal
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TIMES = int(sys.argv[1]) if len(sys.argv) > 1 else 20
CLIENTS = int(sys.argv[2]) if len(sys.argv) > 2 else 64
# From one version to the next, in seconds.
EVERY = 0.4


def runs(process):
    try:
        os.kill(process, 0)
        return True
    except ProcessLookupError:
        return False


def ends(process, within):
    end = time.monotonic() + within
    while runs(process):
        if time.monotonic() > end:
            return False
        time.sleep(0.01)
    return True


def check(work, secure, tasks):
    """Returns what went wrong."""
    log_path = os.path.join(work, "log")
    settings = {name: value for name, value in os.environ.items() if name != "NEXUS_TASKS"}
    if tasks:
        settings["NEXUS_TASKS"] = tasks

    def started(number):
        """The process of a version, which the one before it logs: that may
        be after the new one has said its port."""
        end = time.monotonic() + 10
        while True:
            with open(log_path) as log:
                found = re.findall(r"the new version is started pid=(\d+)\n", log.read())
            if len(found) >= number:
                return int(found[number - 1])
            if time.monotonic() > end:
                return None
            time.sleep(0.005)

    with open(os.path.join(work, "version"), "w") as version:
        version.write("0")
    with open(log_path, "w") as log:
        first = subprocess.Popen([os.path.join(work, "server")], cwd=work, env=settings, stdout=subprocess.PIPE,
                                 stderr=log, text=True)
    processes = [first.pid]
    client = None
    try:
        port = first.stdout.readline().split()[-1]
        url = f"{'https' if secure else 'http'}://127.0.0.1:{port}"
        client = subprocess.Popen([os.path.join(work, "client"), url, str(TIMES * EVERY + 1), str(CLIENTS)])
        for number in range(1, TIMES + 1):
            time.sleep(EVERY)
            with open(os.path.join(work, "version"), "w") as version:
                version.write(str(number))
            os.kill(processes[-1], signal.SIGUSR2)
            # What the next one says when it is about to be ready.
            if first.stdout.readline().split()[-1:] != [port]:
                return [f"version {number} did not come"]
            process = started(number)
            if process is None:
                return [f"version {number} is not in the log of the one before it"]
            processes.append(process)
        wrong = []
        if client.wait() != 0:
            wrong.append("requests were lost")
        if first.wait(20) != 0:
            wrong.append(f"the first version ended with {first.returncode}")
        wrong += [f"version {number} did not end" for number, process in enumerate(processes[1:-1], 1)
                  if not ends(process, 20)]
        begun = time.monotonic()
        os.kill(processes[-1], signal.SIGTERM)
        if not ends(processes[-1], 20):
            wrong.append("the last version did not end")
        else:
            print(f"replaced {len(processes) - 1} times; the last one ended in {time.monotonic() - begun:.2f} s")
        with open(log_path) as log:
            errors = [line for line in log if " ERROR " in line or "panic" in line]
        return wrong + errors[:5]
    finally:
        if client is not None and client.poll() is None:
            client.kill()
        # Only after a failure does one still run.
        if first.poll() is None:
            first.kill()
        for process in processes[1:]:
            if runs(process):
                os.kill(process, signal.SIGKILL)


def main():
    nexus = os.environ.get("NEXUS")
    if not nexus:
        subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=ROOT, check=True)
        nexus = os.path.join(ROOT, "target", "release", "nexus")
    failed = False
    with tempfile.TemporaryDirectory() as work:
        subprocess.run([os.path.abspath(nexus), "build", "tests/service/server.nx", "-o", os.path.join(work, "server")],
                       cwd=ROOT, check=True)
        subprocess.run(["go", "build", "-o", os.path.join(work, "client"), "tests/service/client.go"], cwd=ROOT,
                       env=dict(os.environ, GO111MODULE="off"), check=True)
        for secure in (False, True):
            if secure:
                subprocess.run(["openssl", "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256",
                                "-nodes", "-keyout", "key.pem", "-out", "cert.pem", "-days", "2",
                                "-subj", "/CN=localhost"], cwd=work, check=True, capture_output=True)
            for tasks in (None, "0"):
                print(f"== {'over TLS' if secure else 'in the clear'}, NEXUS_TASKS={tasks or ''}", flush=True)
                for wrong in check(work, secure, tasks):
                    failed = True
                    print(f"FAILED: {wrong.strip()}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
