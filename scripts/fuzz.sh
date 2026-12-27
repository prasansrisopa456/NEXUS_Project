#!/usr/bin/env bash
# Fuzzing: the targets of `fuzz/` give input after input to the code that
# reads bytes from outside, built with AddressSanitizer and counting what
# is reached, until the time is up or the program fails. Needs `clang`,
# Python, and what the packages need (OpenSSL with `pkg-config`).
#
#   scripts/fuzz.sh [seconds]                  every target, 60 s each
#   scripts/fuzz.sh TARGET [seconds]           one target
#   scripts/fuzz.sh replay TARGET FILE         one input again, with what came of it
#
# What is found to reach new code is kept in `target/fuzz/TARGET/kept` and
# used again by the next run. An input that fails is written beside it;
# put it in `fuzz/found/TARGET/` once the fault is fixed, and every run
# begins with it. `NEXUS` names the compiler; without it,
# `target/release/nexus` of this repository is built.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
all="json_text http_request http_response jwt_token postgres_server mysql_server redis_server aws_answer"
flags="-fsanitize=address -fsanitize-coverage=trace-pc-guard -g"

nexus=${NEXUS:-}
if [ -z "$nexus" ]; then
    cargo build --release --quiet
    nexus="$root/target/release/nexus"
fi
python3 fuzz/seeds.py target/fuzz

build() {
    [ -f "fuzz/$1.nx" ] || { echo "no target $1; there are: $all" >&2; exit 2; }
    (cd fuzz && NEXUS_CLANG_FLAGS="$flags" "$nexus" build "$1.nx" -o "$root/target/fuzz/$1/run")
}

run() {
    build "$1"
    NEXUS_LEAK_CHECK=1 NXFUZZ_TARGET="$1" NXFUZZ_SECONDS="$2" "target/fuzz/$1/run"
}

if [ "${1:-}" = replay ]; then
    [ $# = 3 ] || { echo "usage: $0 replay TARGET FILE" >&2; exit 2; }
    file=$(cd "$(dirname "$3")" && pwd)/$(basename "$3")
    build "$2"
    NEXUS_LEAK_CHECK=1 NXFUZZ_TARGET="$2" NXFUZZ_REPLAY="$file" "target/fuzz/$2/run"
    exit
fi

targets=$all
seconds=60
case "${1:-}" in
    "") ;;
    *[!0-9]*) targets=$1; seconds=${2:-60} ;;
    *) seconds=$1 ;;
esac

failed=0
for target in $targets; do
    run "$target" "$seconds" || failed=1
done
exit $failed
