#!/bin/sh
# Regenerates NEXUS-CONSOLIDATED.md from docs/. Run after editing any document.
set -eu
cd "$(dirname "$0")/.."
out=NEXUS-CONSOLIDATED.md
{
  printf '# NEXUS — Consolidated Project Documentation\n'
  printf '\n> Generated from `docs/` by `scripts/build-consolidated.sh`. Do not edit by hand.\n'
  for f in docs/[0-9][0-9]-*.md; do
    printf '\n---\n\n'
    cat "$f"
  done
} > "$out"
echo "wrote $out"
