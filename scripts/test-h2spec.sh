#!/usr/bin/env bash
# The server of HTTP/2 against h2spec, the public tool that checks a
# server for what RFC 7540, RFC 7541, and RFC 9113 say, and against curl.
# Needs Docker, curl with HTTP/2, and nghttp2 (see docs/33-http2.md).
#
#   scripts/test-h2spec.sh       build, serve, test, stop
#
# It runs twice, with threads and with `NEXUS_TASKS` set. `NEXUS` names
# the compiler; without it, `target/release/nexus` of this repository is
# built. What h2spec found is left in target/h2spec.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
name=nexus-test-h2spec
image=summerwind/h2spec@sha256:5f4a65c30cae8569558ced048b4bfe0dcf01a221e36767ae504ccd8348a7aeb0
port=${NEXUS_H2_PORT:-55080}
url="http://127.0.0.1:$port"
out="$root/target/h2spec"
mkdir -p "$out"

# The two that newer versions of nghttp2 answer in another way than
# h2spec asks, and why that is right, are in docs/33-http2.md, section 7.
cat >"$out/known" <<'KNOWN'
Sends PRIORITY frame that depend on itself
Sends multiple WINDOW_UPDATE frames increasing the flow control window to above 2^31-1 on a stream
KNOWN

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
(cd "$root" && "$nexus" build examples/http2/server.nx -o "$out/server")

# Where a container finds this machine.
if [ "$(uname)" = Linux ]; then
    network=(--network host)
    host=127.0.0.1
else
    network=()
    host=host.docker.internal
fi

# Ends a command that hangs.
timeout=(perl -e 'alarm shift; exec { $ARGV[0] } @ARGV or die')

failed=0
for tasks in "" 1; do
    echo "== h2spec, NEXUS_TASKS='$tasks'"
    if [ -n "$tasks" ]; then export NEXUS_TASKS=1; else unset NEXUS_TASKS; fi
    PORT="$port" NEXUS_HTTP_CAN_STOP=1 NEXUS_LEAK_CHECK=1 "${timeout[@]}" 300 "$out/server" >"$out/server.log" 2>&1 &
    server=$!
    for _ in $(seq 1 50); do
        curl -s -o /dev/null -m 5 --http2-prior-knowledge "$url/hello" && break
        sleep 0.1
    done

    [ "$(curl -s -m 5 --http2-prior-knowledge "$url/hello?name=curl" -w '%{http_version}')" = $'Hello, curl!\n2' ] || { echo "curl was not answered"; failed=1; }
    # 20 requests of a second each, on one connection.
    begun=$SECONDS
    slow=()
    for _ in $(seq 1 20); do slow+=("$url/slow"); done
    done=$(curl -s -m 10 --http2-prior-knowledge -Z "${slow[@]}" | grep -c '^done$' || true)
    [ "$done" = 20 ] && [ $((SECONDS - begun)) -lt 6 ] || { echo "20 requests at once: $done answers in $((SECONDS - begun)) seconds"; failed=1; }

    log="$out/h2spec$tasks.log"
    "${timeout[@]}" 180 docker run --rm --name "$name" --pids-limit 200 --memory 1g ${network[@]+"${network[@]}"} "$image" -h "$host" -p "$port" -o 3 >"$log" 2>&1 || true
    tail -1 "$log"
    grep -q '^146 tests' "$log" || { echo "h2spec did not run to its end: $log"; failed=1; }
    # Each case that failed is one of those that are known to.
    while IFS= read -r case; do
        if grep -qxF "$case" "$out/known"; then
            echo "known: $case"
        else
            echo "FAILED: $case"
            failed=1
        fi
    done < <(sed -n '/^Failures/,$p' "$log" | sed -n 's/^ *× [0-9]*: //p')

    curl -s -m 5 --http2-prior-knowledge -X POST "$url/stop" >/dev/null
    # With the leak check, a server that left memory behind fails here.
    wait "$server" || { echo "the server ended with an error:"; cat "$out/server.log"; failed=1; }
    server=""
done
exit "$failed"
