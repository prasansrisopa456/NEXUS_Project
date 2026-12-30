#!/usr/bin/env bash
# The server of HTTP/2 against h2spec, the public tool that checks a
# server for what RFC 7540, RFC 7541, and RFC 9113 say, and against curl.
# Needs Docker, curl with HTTP/2, openssl, and nghttp2 (see
# docs/33-http2.md).
#
#   scripts/test-h2spec.sh       build, serve, test, stop
#
# It runs four times: without TLS and with it, with tasks that share
# threads and, with `NEXUS_TASKS=0`, with a thread for each task. `NEXUS`
# names the compiler; without it, `target/release/nexus` of this
# repository is built. What h2spec found is left in target/h2spec.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
name=nexus-test-h2spec
image=summerwind/h2spec@sha256:5f4a65c30cae8569558ced048b4bfe0dcf01a221e36767ae504ccd8348a7aeb0
port=${NEXUS_H2_PORT:-55080}
out="$root/target/h2spec"
mkdir -p "$out"

# The two that newer versions of nghttp2 answer in another way than
# h2spec asks, and one more without TLS, where the port has HTTP/1.1 too
# and what is not HTTP/2 is answered as that. Why this is right is in
# docs/33-http2.md, section 7.
cat >"$out/known-http" <<'KNOWN'
Sends invalid connection preface
KNOWN
: >"$out/known-https"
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
(cd "$root" && "$nexus" build examples/http2/server.nx -o "$out/http")
(cd "$root" && "$nexus" build examples/http2/tls.nx -o "$out/https")
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -keyout "$out/key.pem" -out "$out/cert.pem" \
    -days 2 -subj /CN=localhost -addext subjectAltName=DNS:localhost 2>/dev/null
export CERT="$out/cert.pem" KEY="$out/key.pem"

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
# test_server SCHEME TASKS
test_server() {
    local scheme=$1 tasks=$2 url="$1://localhost:$port"
    local log="$out/h2spec-$scheme$tasks.log"
    echo "== h2spec, $scheme, NEXUS_TASKS='$tasks'"
    if [ -n "$tasks" ]; then export NEXUS_TASKS="$tasks"; else unset NEXUS_TASKS; fi
    if [ "$scheme" = https ]; then
        two=(--cacert "$CERT" --http2)
        one=(--cacert "$CERT" --http1.1)
        secure=(-t -k)
    else
        two=(--http2-prior-knowledge)
        one=(--http1.1)
        secure=()
    fi
    PORT="$port" NEXUS_HTTP_CAN_STOP=1 NEXUS_LEAK_CHECK=1 "${timeout[@]}" 300 "$out/$scheme" >"$out/server.log" 2>&1 &
    server=$!
    for _ in $(seq 1 50); do
        curl -s -o /dev/null -m 5 "${two[@]}" "$url/hello" && break
        sleep 0.1
    done

    [ "$(curl -s -m 5 "${two[@]}" "$url/hello?name=curl" -w '%{http_version}')" = $'Hello, curl!\n2' ] || { echo "curl was not answered in HTTP/2"; failed=1; }
    [ "$(curl -s -m 5 "${one[@]}" "$url/hello?name=curl" -w '%{http_version}')" = $'Hello, curl!\n1.1' ] || { echo "curl was not answered in HTTP/1.1"; failed=1; }
    # 20 requests of a second each, on one connection.
    local begun=$SECONDS slow=() done
    for _ in $(seq 1 20); do slow+=("$url/slow"); done
    done=$(curl -s -m 10 "${two[@]}" -Z "${slow[@]}" | grep -c '^done$' || true)
    [ "$done" = 20 ] && [ $((SECONDS - begun)) -lt 6 ] || { echo "20 requests at once: $done answers in $((SECONDS - begun)) seconds"; failed=1; }

    "${timeout[@]}" 180 docker run --rm --name "$name" --pids-limit 200 --memory 1g ${network[@]+"${network[@]}"} "$image" -h "$host" -p "$port" -o 3 ${secure[@]+"${secure[@]}"} >"$log" 2>&1 || true
    tail -1 "$log"
    grep -q '^146 tests' "$log" || { echo "h2spec did not run to its end: $log"; failed=1; }
    # Each case that failed is one of those that are known to.
    while IFS= read -r case; do
        if grep -qxF "$case" "$out/known" "$out/known-$scheme"; then
            echo "known: $case"
        else
            echo "FAILED: $case"
            failed=1
        fi
    done < <(sed -n '/^Failures/,$p' "$log" | sed -n 's/^ *× [0-9]*: //p')

    curl -s -m 5 "${two[@]}" -X POST "$url/stop" >/dev/null
    # With the leak check, a server that left memory behind fails here.
    wait "$server" || { echo "the server ended with an error:"; cat "$out/server.log"; failed=1; }
    server=""
}
for scheme in http https; do
    for tasks in "" 0; do test_server "$scheme" "$tasks"; done
done
exit "$failed"
