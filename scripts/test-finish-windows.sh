#!/usr/bin/env bash
# Test of scripts/lib/finish-windows.sh: the Windows tests run for a change to core-workspace or cli, for everything, and for -p of either.
set -euo pipefail
cd "$(dirname "$0")/.." || exit 1
. scripts/lib/finish-windows.sh
check() { # check EXPECTED GATE_ARGS CRATES
  local got=no
  if windows_wanted "$2" "$3"; then got=yes; fi
  [ "$got" = "$1" ] || {
    echo "FAIL: windows_wanted '$2' '$3' = $got, expected $1" >&2
    exit 1
  }
}
check yes "--affected" "all"
check yes "--affected" "core-format core-workspace lang-java"
check yes "--affected" "cli"
check no "--affected" "core-format lang-java cli-extra"
check no "--affected" ""
check yes "" ""
check yes "-p cli" ""
check yes "-p lang-java -p core-workspace" ""
check no "-p lang-java -p core-workspace-x" ""
grep -q 'finish-windows.sh' .github/workflows/finish.yml || {
  echo "FAIL: finish.yml does not call finish-windows.sh" >&2
  exit 1
}
# A snapshot from before the script existed: the select step passes with windows=false.
step=$(sed -n '/if \[ -f scripts\/finish-windows.sh \]/p' .github/workflows/finish.yml | sed 's/^ *//')
[ -n "$step" ] || {
  echo "FAIL: finish.yml has no guard for a missing finish-windows.sh" >&2
  exit 1
}
d=$(mktemp -d)
(cd "$d" && GITHUB_OUTPUT=$d/out bash -c "$step" >/dev/null) || {
  echo "FAIL: the select step failed without finish-windows.sh" >&2
  exit 1
}
[ "$(cat "$d/out")" = windows=false ] || {
  echo "FAIL: the select step did not print windows=false" >&2
  exit 1
}
rm -rf "$d"
echo "finish-windows tests passed"
