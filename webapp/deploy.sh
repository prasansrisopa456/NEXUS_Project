#!/bin/sh
# Builds the site from what is published (origin/master, or the commit that
# is named) and deploys it to Cloudflare. Work in progress in the tree does
# not reach the site; the website's own sources in webapp/ are used as they
# are.
#
#   ./deploy.sh              build, check, deploy
#   ./deploy.sh --dry-run    build and check only
#   REF=<commit> ./deploy.sh
set -eu
web=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$web")
ref=${REF:-origin/master}

if [ -z "${REF:-}" ]; then git -C "$repo" fetch -q origin; fi
rm -rf "$web/.build/src"
mkdir -p "$web/.build/src"
git -C "$repo" archive "$ref" | tar -x -C "$web/.build/src"
echo "site from $ref $(git -C "$repo" rev-parse --short "$ref")"

CARGO_TARGET_DIR="$web/.build/target" cargo build --release --quiet --manifest-path "$web/.build/src/Cargo.toml"
export NEXUS_REPO="$web/.build/src"
export NEXUS="$web/.build/target/release/nexus"
# Without this the compiler looks above itself and finds std/ of the tree.
export NEXUS_STD="$web/.build/src/std"

cd "$web"
[ -d node_modules ] || npm ci
node build.mjs
node check.mjs
[ "${1:-}" = "--dry-run" ] && exit 0

# The account and the token, from the file that git ignores. The file has
# a label on a line of its own above each value.
key="$web/cloudflare-key.txt"
[ -f "$key" ] || { echo "no $key" >&2; exit 1; }
CLOUDFLARE_ACCOUNT_ID=$(grep -Eo '^[0-9a-f]{32}' "$key" | head -1)
CLOUDFLARE_API_TOKEN=$(grep -Eo '^cfat_[A-Za-z0-9_-]+' "$key" | head -1)
export CLOUDFLARE_ACCOUNT_ID CLOUDFLARE_API_TOKEN WRANGLER_SEND_METRICS=false
npx wrangler deploy
