#!/usr/bin/env bash
# Findings per rule on the pinned repositories of first-use.sh, every rule at warn and every language on (a second
# run on top of the presets of the reference tools), for the fix ranking: docs/ai/rules/fix-impact.tsv.
#   scripts/fix-impact.sh [--clean] [NAME...]   every repo, or the named ones; --clean deletes each clone after its run
# Needs a release build: `cargo build --release -p cli` (or FIXIMPACT_BIN=path). Clones stay under
# $CARGO_TARGET_DIR/fiximpact/clones (shallow, read only by sudsy); the table is merged at the end.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
. scripts/lib/slot.sh
export SUDSY_ENABLE_ALL_LANGUAGES=1
export SUDSY_CSHARP_WORKER="${SUDSY_CSHARP_WORKER:-$PWD/workers/csharp/Sudsy.Worker/bin/Release/net10.0/Sudsy.Worker.dll}"
BIN="${FIXIMPACT_BIN:-$CARGO_TARGET_DIR/release/sudsy}"
[ -x "$BIN" ] || { echo "no binary at $BIN" >&2; exit 1; }
ROOT="$CARGO_TARGET_DIR/fiximpact"
mkdir -p "$ROOT/clones"
CLEAN=0
if [ "${1:-}" = --clean ]; then CLEAN=1; shift; fi
REPOS=$(sed -n "/^REPOS='/,/^'/p" scripts/first-use.sh | grep -E '^[^ ]+ https://')
while read -r name url sha; do
  [ -n "$name" ] || continue
  if [ "$#" -gt 0 ] && ! printf '%s\n' "$@" | grep -qx "$name"; then continue; fi
  dir="$ROOT/clones/$name"
  if [ ! -d "$dir/.git" ]; then
    rm -rf "$dir"
    mkdir -p "$dir"
    git -C "$dir" init -q && git -C "$dir" remote add origin "$url" &&
      git -C "$dir" fetch -q --depth 1 origin "$sha" && git -C "$dir" checkout -q FETCH_HEAD ||
      { echo "$name: clone failed" >&2; rm -rf "$dir"; continue; }
  fi
  for mode in all preset; do
    python3 -I scripts/fix_impact.py conf "$mode" "$dir"
    (cd "$dir" && "$BIN" lint --format json >"$ROOT/$name.$mode.lint" 2>"$ROOT/$name.$mode.err")
    python3 -I scripts/fix_impact.py sum "$ROOT/$name.$mode.lint" "$ROOT/$name.$mode.json" "$dir"
    rm -f "$ROOT/$name.$mode.lint"
  done
  echo "$name: done"
  [ "$CLEAN" = 1 ] && rm -rf "$dir"
done <<<"$REPOS"
python3 -I scripts/fix_impact.py merge "$ROOT"
