#!/usr/bin/env bash
# `std/net/http2` against what is written in Go (tests/grpc): the gRPC
# server of examples/http2 against the gRPC library, and the client against
# the gRPC library and `net/http`, over TLS and without it. Needs Docker,
# which builds the programs of Go, a network for their packages, nghttp2,
# and OpenSSL (see docs/33-http2.md).
#
#   scripts/test-grpc.sh       build, serve, ask, stop
#
# It runs with tasks that share threads and, with `NEXUS_TASKS=0`, with a
# thread for each task. `NEXUS` names the
# compiler; without it, `target/release/nexus` of this repository is built.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
name=nexus-test-grpc
image=golang@sha256:3e9fdd830830e9c6005d172aefd8a14aa1fd193c9975c6cb244b7810173f6d1a
port=${NEXUS_GRPC_PORT:-55081}
out="$root/target/grpc"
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
(cd "$root" && "$nexus" build examples/http2/grpc.nx -o "$out/server")
(cd "$root" && "$nexus" build tests/grpc/client.nx -o "$out/client")
# For this machine, so that it is asked without the network of Docker.
docker run --rm --name "$name" -v "$root/tests/grpc:/src:ro" -v "$out:/out" -w /src \
    -e CGO_ENABLED=0 -e GOOS="$(uname | tr '[:upper:]' '[:lower:]')" "$image" sh -c 'go build -o /out/check . && go build -o /out/go-server ./server'

# Ends a command that hangs.
timeout=(perl -e 'alarm shift; exec { $ARGV[0] } @ARGV or die')

failed=0
for tasks in "" 0; do
    echo "== gRPC, NEXUS_TASKS='$tasks'"
    if [ -n "$tasks" ]; then export NEXUS_TASKS="$tasks"; else unset NEXUS_TASKS; fi
    PORT="$port" NEXUS_HTTP_CAN_STOP=1 NEXUS_LEAK_CHECK=1 "${timeout[@]}" 200 "$out/server" >"$out/server.log" 2>&1 &
    server=$!
    for _ in $(seq 1 50); do
        curl -s -o /dev/null -m 5 "http://127.0.0.1:$port/hello" && break
        sleep 0.1
    done
    # The last thing it does is to stop the server.
    "${timeout[@]}" 180 "$out/check" "127.0.0.1:$port" || { failed=1; kill "$server" 2>/dev/null || true; }
    # With the leak check, a server that left memory behind fails here.
    wait "$server" || { echo "the server ended with an error:"; cat "$out/server.log"; failed=1; }
    server=""

    echo "== the client, NEXUS_TASKS='$tasks'"
    rm -f "$out/go-server.log"
    "${timeout[@]}" 200 "$out/go-server" "$((port + 1))" "$out/go-cert.pem" >"$out/go-server.log" 2>&1 &
    server=$!
    for _ in $(seq 1 50); do
        grep -q listening "$out/go-server.log" 2>/dev/null && break
        sleep 0.1
    done
    PORT="$((port + 1))" CERT="$out/go-cert.pem" NEXUS_LEAK_CHECK=1 "${timeout[@]}" 180 "$out/client" || failed=1
    kill "$server" 2>/dev/null || true
    wait "$server" 2>/dev/null || true
    server=""
done
exit "$failed"
