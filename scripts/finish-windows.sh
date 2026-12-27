#!/usr/bin/env bash
# Usage: finish-windows.sh BASE GATE_ARGS. Prints `windows=true|false` for finish.yml: whether the run needs the Windows tests
# (scripts/lib/finish-windows.sh); the selection is `cargo xtask affected` against BASE, as the gate's.
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/lib/finish-windows.sh
base=$1 args=${2:-} crates=
case " $args " in
  *" -p "*) ;;
  *" --affected "*) crates=$(cargo xtask affected --base "$base" | sed -n 's/^crates //p') ;;
esac
if windows_wanted "$args" "$crates"; then echo "windows=true"; else echo "windows=false"; fi
