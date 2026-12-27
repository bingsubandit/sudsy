#!/usr/bin/env bash
# Test of scripts/lib/checked-bin.sh: a release binary is refused, the corpus and debug binaries pass.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
. scripts/lib/checked-bin.sh
if require_checked_binary /x/target/release/sudsy 2>/dev/null; then
  echo "FAIL: a release binary was accepted" >&2
  exit 1
fi
for ok in /x/target/corpus/sudsy /x/target/debug/sudsy; do
  require_checked_binary "$ok" || {
    echo "FAIL: $ok was refused" >&2
    exit 1
  }
done
# The sweep scripts use the guard.
grep -q 'require_checked_binary "\$BIN"' scripts/first-use.sh || {
  echo "FAIL: first-use.sh does not check its binary" >&2
  exit 1
}
echo "checked binary test passed"
