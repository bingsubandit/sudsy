#!/usr/bin/env bash
# Test of the failure report of scripts/bench.sh: a failing command (here an unknown revision) names its line and command.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
out=$(bash scripts/bench.sh --no-instr --no-record --base no-such-revision 2>&1)
rc=$?
[ "$rc" -ne 0 ] || {
  echo "FAIL: bench.sh passed with an unknown base revision" >&2
  exit 1
}
grep -q 'bench.sh: line [0-9]*: `git rev-parse' <<<"$out" || {
  echo "FAIL: bench.sh did not name the failing command: $out" >&2
  exit 1
}
echo "bench trap test passed"
