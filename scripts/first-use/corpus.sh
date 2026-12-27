#!/usr/bin/env bash
# Independent trees over a conformance corpus: scripts/first-use/corpus.sh FOLDER LANG   (tests/conformance/corpus/FOLDER;
# LANG...: ruby js css shell go java php rust html vue svelte markdown; the first names the work folder). Formats a copy with the release build, compares trees and comments.
set -u
cd "$(dirname "$0")/../.." || exit 1
. scripts/lib/slot.sh
export SUDSY_ENABLE_ALL_LANGUAGES=1 FIRSTUSE_TOOLS="${FIRSTUSE_TOOLS:-$CARGO_TARGET_DIR/tools}"
T="$CARGO_TARGET_DIR/tmp/corpus-$2"
rm -rf "$T"
mkdir -p "$T/before" "$T/after"
cp -r "tests/conformance/corpus/$1/." "$T/before/"
cp -r "tests/conformance/corpus/$1/." "$T/after/"
# scripts/first-use/config/LANG.yaml: the options of the run (SQL: the dialect of each folder)
[ -f "scripts/first-use/config/$2.yaml" ] && cp "scripts/first-use/config/$2.yaml" "$T/after/sudsy.yaml"
(cd "$T/after" && "$CARGO_TARGET_DIR/release/sudsy" format . 2>&1 | tail -1)
python3 -I scripts/first-use/trees.py "$T/before" "$T/after" "$T/out.json" "${@:2}"
echo "details: $T/out.json"
