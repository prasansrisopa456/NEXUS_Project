#!/usr/bin/env python3
"""The service of `examples/service` on a server of a database that is
restarted while the service is asked.

    python3 scripts/service-restart.py NEXUS postgres|mysql CONTAINER PORT CA PASSWORD

`NEXUS` is the compiler. `scripts/test-databases.sh service` starts the
containers and runs this for both databases.

16 clients add and read notes without stopping. After a few seconds the
container of the database is restarted. The test passes when

- the service answered every request, with 200, 201, or 503, and is
  still running;
- requests succeeded before the restart, some were refused during it,
  and every one succeeded from a little after the database was back;
- every note that was answered with 201 is there afterwards;
- the service holds no more connections to the database than its pool
  may;
- a note is removed once, and the service started again on the same
  database with another password takes that one and not the old.
"""

import collections
import http.client
import json
import os
import socket
import subprocess
import sys
import tempfile
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CLIENTS = 16
MOST_CONNECTIONS = 20
BEFORE, AFTER = 3.0, 6.0
# How long after the database answers again a request may still fail.
GRACE = 2.0


def run(command):
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout.strip()


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def ready(kind, container, password):
    if kind == "postgres":
        command = ["pg_isready", "-q", "-h", "127.0.0.1", "-U", "nexus"]
    else:
        command = ["mysqladmin", "ping", "-h", "127.0.0.1", "--protocol=tcp", "-u", "nexus", "-p" + password, "--silent"]
    return subprocess.run(["docker", "exec", container] + command, capture_output=True).returncode == 0


def connections(kind, container, password):
    """How many connections the database has from the user of the service."""
    if kind == "postgres":
        command = ["psql", "-U", "nexus", "-d", "nexus", "-Atc",
                   "SELECT count(*) FROM pg_stat_activity WHERE usename = 'nexus' AND client_addr IS NOT NULL"]
        return int(run(["docker", "exec", container] + command))
    # The statement itself runs over the socket of the server, and
    # counts as one more.
    command = ["mysql", "-u", "root", "-p" + password, "-N", "-e",
               "SELECT count(*) FROM information_schema.processlist WHERE user = 'nexus' AND host <> 'localhost'"]
    return int(run(["docker", "exec", container] + command))


class Client:
    """One connection to the service, opened again when it was closed."""

    def __init__(self, port, token=None):
        self.port = port
        self.token = token
        self.conn = None

    def ask(self, method, path, body=None):
        headers = {"Authorization": "Bearer " + self.token} if self.token else {}
        for attempt in (0, 1):
            if self.conn is None:
                self.conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=20)
            try:
                self.conn.request(method, path, body, headers)
                answer = self.conn.getresponse()
                return answer.status, answer.read()
            except (ConnectionResetError, BrokenPipeError, http.client.RemoteDisconnected):
                # A connection kept open can be closed by the server
                # between two requests.
                self.conn.close()
                self.conn = None
                if attempt:
                    raise


def start(service, settings, work, log_path):
    with open(log_path, "a") as log:
        server = subprocess.Popen([service], env=settings, cwd=work, stdout=log, stderr=subprocess.STDOUT)
    for _ in range(200):
        try:
            socket.create_connection(("127.0.0.1", int(settings["PORT"])), timeout=1).close()
            return server
        except OSError:
            if server.poll() is not None:
                break
            time.sleep(0.05)
    server.kill()
    server.wait()
    sys.exit("the service did not start:\n" + open(log_path).read())


def log_in(port, password):
    return Client(port).ask("POST", "/login", json.dumps({"user": "ann", "password": password}))


def load(port, token, number, stop, seen, added, broken):
    client = Client(port, token)
    count = 0
    last = None
    while not stop.is_set():
        count += 1
        try:
            if last is None or count % 3 == 0:
                text = f"note {number}-{count}"
                status, body = client.ask("POST", "/notes", json.dumps({"text": text}))
                if status == 201:
                    last = json.loads(body)["id"]
                    added.append((last, text))
            elif count % 3 == 1:
                status, body = client.ask("GET", f"/notes/{last}")
            else:
                status, body = client.ask("GET", f"/notes?before={last + 1}")
        except Exception as error:  # noqa: BLE001, a failure of the service
            broken.append(repr(error))
            return
        seen.append((time.monotonic(), status))
        if status == 503:
            # A client that is told to try again waits a little.
            time.sleep(0.02)


def main():
    nexus, kind, container, database_port, ca, password = sys.argv[1:7]
    failures = []
    with tempfile.TemporaryDirectory() as work:
        service = os.path.join(work, "service")
        subprocess.run([os.path.abspath(nexus), "build", "-o", service], check=True,
                       cwd=os.path.join(ROOT, "examples", "service"))
        port = free_port()
        settings = dict(os.environ, PORT=str(port), JWT_KEY="a key of this test, of 32 bytes!",
                        SERVICE_USER="ann", SERVICE_PASSWORD="only for this test", PASSWORD_ROUNDS="1000",
                        DATABASE_KIND=kind, DB_HOST="localhost", DB_PORT=database_port, DB_USER="nexus",
                        DB_PASSWORD=password, DB_NAME="nexus", DB_CA=os.path.abspath(ca))
        log_path = os.path.join(work, "log")
        server = start(service, settings, work, log_path)
        try:
            status, body = log_in(port, "only for this test")
            assert status == 200, (status, body)
            token = json.loads(body)["token"]

            seen, added, broken = [], [], []
            stop = threading.Event()
            clients = [threading.Thread(target=load, args=(port, token, n, stop, seen, added, broken))
                       for n in range(CLIENTS)]
            for client in clients:
                client.start()
            time.sleep(BEFORE)
            restarted = time.monotonic()
            run(["docker", "restart", container])
            while not ready(kind, container, password):
                if time.monotonic() - restarted > 120:
                    sys.exit("the database did not come back")
                time.sleep(0.2)
            back = time.monotonic()
            time.sleep(AFTER)
            held = connections(kind, container, password)
            stop.set()
            for client in clients:
                client.join()

            before = collections.Counter(status for at, status in seen if at < restarted)
            during = collections.Counter(status for at, status in seen if restarted <= at < back + GRACE)
            after = collections.Counter(status for at, status in seen if at >= back + GRACE)
            print(f"{kind}: database away {back - restarted:.1f} s, {len(added)} notes added, {held} connections held")
            print(f"{kind}: before {dict(before)}  during {dict(during)}  after {dict(after)}")
            if broken:
                failures.append(f"{len(broken)} requests got no answer, first: {broken[0]}")
            if server.poll() is not None:
                failures.append(f"the service ended with {server.returncode}")
            if set(before) - {200, 201} or not before:
                failures.append("requests failed before the restart")
            if set(during) - {200, 201, 503}:
                failures.append("the restart was answered with another status than 503")
            if not during[503]:
                failures.append("no request met the restart")
            if set(after) - {200, 201} or not after[201] or not after[200]:
                failures.append("requests still failed after the database was back")
            if held > MOST_CONNECTIONS:
                failures.append(f"{held} connections for a pool of {MOST_CONNECTIONS}")

            check = Client(port, token)
            missing = []
            for note, text in added:
                status, body = check.ask("GET", f"/notes/{note}")
                if status != 200 or json.loads(body)["text"] != text:
                    missing.append((note, status))
            if missing:
                failures.append(f"{len(missing)} notes that were answered with 201 are not there: {missing[:3]}")

            if added:
                path = f"/notes/{added[-1][0]}"
                removed = [check.ask("DELETE", path)[0], check.ask("DELETE", path)[0], check.ask("GET", path)[0]]
                if removed != [204, 404, 404]:
                    failures.append(f"removing a note twice and reading it gave {removed}")
            server.terminate()
            server.wait()
            server = start(service, dict(settings, SERVICE_PASSWORD="another one"), work, log_path)
            logins = [log_in(port, "another one")[0], log_in(port, "only for this test")[0]]
            if logins != [200, 401]:
                failures.append(f"after the password changed, the new and the old one gave {logins}")
        finally:
            server.terminate()
            server.wait()
            if failures or sys.exc_info()[0]:
                lines = open(log_path).read().splitlines()
                errors = [line for line in lines if '"level":"info"' not in line]
                print("\n".join(errors[:5] + ["..."] + errors[-15:]))
    for failure in failures:
        print(f"{kind}: FAILED: {failure}")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
