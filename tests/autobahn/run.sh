#!/bin/sh
# Runs the Autobahn test suite (the fuzzing client, in Docker) against a
# NEXUS server that sends back what it is sent, and fails if a case did.
# Sections 12 and 13 are of compression, which NEXUS does not have.
#
#   tests/autobahn/run.sh            all sections
#   tests/autobahn/run.sh '"6.*"'    some of them
#
# The image is built for x86-64 alone, so on another processor it runs
# under emulation.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
nexus=${NEXUS:-$here/../../target/release/nexus}
cases=${1:-'"1.*", "2.*", "3.*", "4.*", "5.*", "6.*", "7.*", "9.*", "10.*"'}
out=$(mktemp -d)

"$nexus" build "$here/server.nx" -o "$out/server"
"$out/server" &
server=$!
trap 'kill $server 2>/dev/null || true' EXIT
sleep 1
kill -0 $server

if [ "$(uname)" = Linux ]; then
    host=127.0.0.1
    network=--network=host
else
    host=host.docker.internal
    network=--add-host=host.docker.internal:host-gateway
fi
mkdir "$out/config" "$out/reports"
cat > "$out/config/fuzzingclient.json" <<JSON
{
    "outdir": "/reports",
    "servers": [{ "agent": "nexus", "url": "ws://$host:9001/" }],
    "cases": [$cases],
    "exclude-cases": [],
    "exclude-agent-cases": {}
}
JSON
docker run --rm --platform linux/amd64 $network \
    -v "$out/config:/config:ro" -v "$out/reports:/reports" \
    crossbario/autobahn-testsuite wstest -m fuzzingclient -s /config/fuzzingclient.json >"$out/wstest.log" 2>&1 ||
    { tail -20 "$out/wstest.log"; exit 1; }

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
