#!/usr/bin/env bash
# Latency of `sudsy mcp` as an MCP client sees it (scripts/mcp_latency.py): start to the answer of
# `initialize` (a new process per run), then `tools/call check` of each FILE in one server, next
# to `sudsy check FILE` as a process. Each FILE is copied into a scratch directory first.
# Default: the release build of the slot.
#   scripts/mcp-latency.sh [--sudsy PATH] [FILE...]
set -euo pipefail
cd "$(dirname "$0")/.."
slot=${CARGO_TARGET_DIR:-$(cat .cargo/tmp/SLOT)}
sudsy=$slot/release/sudsy
if [ "${1:-}" = --sudsy ]; then sudsy=$2; shift 2; fi
files=("$@")
[ ${#files[@]} -gt 0 ] || files=(bench/inputs/py/django-core-paginator.py bench/inputs/js/mui-button.js
  bench/inputs/go/hugo-page.go bench/inputs/md/testing.md)
work=$slot/mcp-latency; rm -rf "$work"; mkdir -p "$work"
echo "sudsy: $sudsy"
python3 scripts/mcp_latency.py "$sudsy" mcp
for f in "${files[@]}"; do
  dir=$work/$(basename "${f%.*}"); mkdir -p "$dir"; cp "$f" "$dir/"
  python3 scripts/mcp_latency.py --runs 21 --check "$dir/$(basename "$f")" "$sudsy" mcp | tail -1
  s=$(date +%s%N); (cd "$dir" && "$sudsy" check "$(basename "$f")" >/dev/null 2>&1 || true)
  echo "  sudsy check as a process, once: $((($(date +%s%N) - s) / 1000000)) ms"
done
