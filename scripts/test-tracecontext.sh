#!/usr/bin/env bash
# What a server and a client of `std/net/http` do with the headers
# `traceparent` and `tracestate`, against the tests that the W3C keeps
# beside the standard. Needs Docker and git.
#
#   scripts/test-tracecontext.sh       build, serve, test, stop
#
# It runs four times: for level 1 and level 2 of the standard, with tasks
# that share threads and, with `NEXUS_TASKS=0`, with a thread for each
# task. `NEXUS` names the compiler; without it, `target/release/nexus` of
# this repository is built. The tests, which are Python, run in a
# container and are fetched once, to target/tracecontext.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
name=nexus-test-tracecontext
source=https://github.com/w3c/trace-context
revision=acab820be9db7b3433668baa5cdd43f57f4c4be0
port=${NEXUS_TRACE_PORT:-55084}
back=${NEXUS_TRACE_BACK_PORT:-55085}
out="$root/target/tracecontext"
mkdir -p "$out"

server=""
stop() {
    docker rm -f "$name" >/dev/null 2>&1 || true
    if [ -n "$server" ]; then kill "$server" 2>/dev/null || true; fi
}
trap stop EXIT

nexus=${NEXUS:-}
if [ -z "$nexus" ]; then
    (cd "$root" && cargo build --release --quiet)
    nexus="$root/target/release/nexus"
fi
(cd "$root" && "$nexus" build tests/tracecontext/relay.nx -o "$out/relay")

if [ "$(git -C "$out/tests" rev-parse HEAD 2>/dev/null)" != "$revision" ]; then
    rm -rf "$out/tests"
    git init --quiet "$out/tests"
    git -C "$out/tests" fetch --quiet --depth 1 "$source" "$revision"
    git -C "$out/tests" checkout --quiet FETCH_HEAD
fi
docker build --quiet -t "$name" - >/dev/null <<'IMAGE'
FROM python:3.13-slim
RUN pip install --no-cache-dir --quiet aiohttp==3.12.15
WORKDIR /tests/test
ENTRYPOINT ["python3", "-B", "test.py"]
IMAGE

# Where a container finds this machine.
if [ "$(uname)" = Linux ]; then
    network=(--network host)
    host=127.0.0.1
    bind=127.0.0.1
else
    network=(-p "127.0.0.1:$back:$back")
    host=host.docker.internal
    bind=0.0.0.0
fi

failed=0
for tasks in "" 0; do
    if [ -n "$tasks" ]; then export NEXUS_TASKS="$tasks"; else unset NEXUS_TASKS; fi
    # Ends by itself if this script cannot end it.
    PORT="$port" perl -e 'alarm 300; exec { $ARGV[0] } @ARGV or die' "$out/relay" >"$out/relay.log" 2>&1 &
    server=$!
    for _ in $(seq 1 50); do
        curl -s -o /dev/null -m 5 "http://127.0.0.1:$port/" && break
        sleep 0.1
    done
    for level in 1 2; do
        log="$out/level$level$tasks.log"
        echo "== W3C Trace Context, level $level, NEXUS_TASKS='$tasks'"
        docker run --rm --name "$name" "${network[@]}" -v "$out/tests:/tests:ro" \
            -e SPEC_LEVEL="$level" -e STRICT_LEVEL=2 \
            -e HARNESS_HOST=127.0.0.1 -e HARNESS_PORT="$back" -e HARNESS_BIND_HOST="$bind" \
            "$name" "http://$host:$port/test" >"$log" 2>&1 || failed=1
        grep -E '^(Ran|OK|FAILED|FAIL:|ERROR:)' "$log" || { cat "$log"; failed=1; }
    done
    kill "$server" 2>/dev/null || true
    wait "$server" 2>/dev/null || true
    server=""
done
exit "$failed"
