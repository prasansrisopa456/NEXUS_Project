#!/bin/sh
# Runs the Autobahn test suite (the fuzzing server, in Docker) against a
# NEXUS client that sends back what it is sent, and fails if a case did.
# Sections 12 and 13 are of compression, which NEXUS does not have.
#
#   tests/autobahn/run-client.sh            all sections
#   tests/autobahn/run-client.sh '"6.*"'    some of them
#
# `PORT` is the port of this machine that the server gets, 9002 without it.
# The image is built for x86-64 alone, so on another processor it runs
# under emulation.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
nexus=${NEXUS:-$here/../../target/release/nexus}
cases=${1:-'"1.*", "2.*", "3.*", "4.*", "5.*", "6.*", "7.*", "9.*", "10.*"'}
port=${PORT:-9002}
out=$(mktemp -d)

"$nexus" build "$here/client.nx" -o "$out/client"
# The server refuses a handshake whose `Host` has another port than the
# one it listens on, so it is the same inside the container.
mkdir "$out/config" "$out/reports"
cat > "$out/config/fuzzingserver.json" <<JSON
{
    "url": "ws://0.0.0.0:$port",
    "outdir": "/reports",
    "cases": [$cases],
    "exclude-cases": [],
    "exclude-agent-cases": {}
}
JSON
name=nexus-autobahn-$$
docker run -d --rm --name "$name" --platform linux/amd64 --pids-limit 2000 --memory 4g \
    -p "127.0.0.1:$port:$port" \
    -v "$out/config:/config:ro" -v "$out/reports:/reports" \
    crossbario/autobahn-testsuite wstest -m fuzzingserver -s /config/fuzzingserver.json >"$out/container.log"
trap 'docker stop -t 1 "$name" >/dev/null 2>&1 || true' EXIT
"$out/client" "$port" >"$out/client.log" 2>&1 ||
    { tail -5 "$out/client.log"; docker logs "$name" 2>&1 | tail -20; exit 1; }

python3 -I - "$out/reports/index.json" <<'PY'
import collections, json, sys
results = json.load(open(sys.argv[1]))["nexus"]
# OK; NON-STRICT passes with a note; INFORMATIONAL has no right answer.
good = {"OK", "NON-STRICT", "INFORMATIONAL"}
counts = collections.Counter(case["behavior"] for case in results.values())
closing = collections.Counter(case["behaviorClose"] for case in results.values())
print("cases:", len(results))
print("behavior:", dict(counts))
print("close:", dict(closing))
bad = sorted(name for name, case in results.items() if case["behavior"] not in good or case["behaviorClose"] not in good)
for name in bad:
    print("FAILED", name, results[name]["behavior"], results[name]["behaviorClose"])
for name, case in sorted(results.items()):
    if case["behavior"] == "NON-STRICT" or case["behaviorClose"] == "NON-STRICT":
        print("non-strict", name)
sys.exit(1 if bad or not results else 0)
PY
echo "reports: $out/reports"
