#!/usr/bin/env bash
# Pre-commit gate. Usage: scripts/gate.sh [--rust-only] [--affected [--base REV]] [-p <crate>]...
# Default: everything. --affected: what `cargo xtask affected` selects for the change against REV
# (default the merge-base with origin/main): its crates (clippy, tests, doctests), the codegen check,
# the repo's own `sudsy check`, the sample plugin, the changed workers (workers/<name>/check.sh), the extension and the landing check
# (`scripts/parity.sh landing`: when formatting code changed). -p (repeatable)
# limits clippy and tests to those crates and skips the rest. fmt always checks the whole workspace.
# Each step is killed after GATE_TIMEOUT seconds (default 1800) and the gate fails.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
. scripts/lib/slot.sh
rust_only=0 affected=0 pkg=() base=()
while [ $# -gt 0 ]; do
  case "$1" in
    --rust-only) rust_only=1 ;;
    --affected) affected=1 ;;
    --base)
      base=(--base "$2")
      shift
      ;;
    -p)
      pkg+=(-p "$2")
      shift
      ;;
    *)
      echo "usage: gate.sh [--rust-only] [--affected [--base REV]] [-p <crate>]..." >&2
      exit 2
      ;;
  esac
  shift
done
# A step's output goes to the log, not to the caller: a pass prints nothing, a failure the summary of
# scripts/lib/failsum.sh (failing file:line and test names) and the log's path.
. scripts/lib/failsum.sh
. scripts/lib/selfcheck.sh
glog=$PWD/.cargo/tmp/gate.log
gate() {
  local name=$1 t=$SECONDS from
  shift
  from=$(wc -l <"$glog")
  echo "== $name" >>"$glog"
  timeout -k 15 "${GATE_TIMEOUT:-1800}" "$@" >>"$glog" 2>&1
  local rc=$?
  if [ "$rc" -eq 0 ]; then
    [ -z "${CI:-}" ] || echo "gate step: $name $((SECONDS - t))s"
    return 0
  fi  # CI logs show what each step took
  [ "$rc" -eq 124 ] && echo "GATE TIMED OUT after ${GATE_TIMEOUT:-1800}s (GATE_TIMEOUT): $name" >&2
  echo "GATE FAILED: $name ($((SECONDS - t))s)" >&2
  tail -n +$((from + 2)) "$glog" >"$glog.step"
  fail_summary "$glog.step" "$glog" >&2
  exit 1
}

# .cargo/config.toml points TEMP/TMP/TMPDIR at .cargo/tmp; without the tracked directory a fresh
# checkout's C compiler (MSVC D8050) and temp-dir tests fail.
git ls-files --error-unmatch .cargo/tmp/.gitkeep >/dev/null 2>&1 && [ -e .cargo/tmp/.gitkeep ] ||
  {
    echo "GATE FAILED: .cargo/tmp/.gitkeep is gone (restore: git checkout origin/main -- .cargo/tmp/.gitkeep)" >&2
    exit 1
  }
: >"$glog"
claim_slot
touch_changed
sweep_slot || exit 1

# What runs: crates for clippy and tests (ws) and the other steps.
if [ ${#pkg[@]} -gt 0 ]; then
  ws=("${pkg[@]}") steps=
elif [ "$affected" = 1 ]; then
  sel=$(cargo xtask affected "${base[@]}" 2>>"$glog") || {
    tail -n 15 "$glog"
    echo "GATE FAILED: cargo xtask affected (log $glog)" >&2
    exit 1
  }
  grep -v '^bench ' <<<"$sel"
  crates=$(sed -n 's/^crates //p' <<<"$sel") steps=$(sed -n 's/^steps //p' <<<"$sel")
  ws=()
  if [ "$crates" = all ]; then ws=(--workspace); else for c in $crates; do ws+=(-p "$c"); done; fi
else
  ws=(--workspace) steps="codegen landing sample-plugin vscode"
  for w in workers/*/check.sh; do steps="$steps worker:$(basename "$(dirname "$w")")"; done
fi
has() {
  case " $steps " in *" $1 "*) return 0 ;; esac
  return 1
}
# The extension's install needs nothing cargo builds: it runs beside the Rust steps. Installed means
# npm's own end-of-install record is newer than the lockfile (an interrupted or outdated install is not).
npm_pid= vs=editors/vscode
if [ "$rust_only" -eq 0 ] && has vscode && ! [ "$vs"/node_modules/.package-lock.json -nt "$vs"/package-lock.json ]; then
  mkdir -p .cargo/tmp
  npm --prefix "$vs" ci --no-audit --no-fund >.cargo/tmp/npm-ci.log 2>&1 &
  npm_pid=$!
  trap 'kill $npm_pid 2>/dev/null' EXIT
fi

gate "cargo fmt" cargo fmt --all -- --check
# Cheap checks first: stale generated files fail before clippy and the tests build.
has codegen && gate "cargo xtask codegen --check" cargo xtask codegen --check
has codegen && gate "cargo xtask dupes --check" cargo xtask dupes --check
# The repo checks itself (sudsy.yaml) with the release CI uses (ci.yml, job self-check).
has codegen && gate "sudsy check" bash -c '. scripts/lib/selfcheck.sh && sudsy_check --format concise'
has codegen && gate "parity runner tests" bash scripts/parity.sh --test
has codegen && gate "clean-slots test" bash scripts/test-clean-slots.sh
has codegen && gate "selfcheck test" bash scripts/test-selfcheck.sh
has codegen && gate "tarball retry test" bash scripts/test-tarball-retry.sh
has codegen && gate "finish-windows test" bash scripts/test-finish-windows.sh
has codegen && gate "bench trap test" bash scripts/test-bench-trap.sh
has codegen && gate "checked binary test" bash scripts/test-checked-bin.sh
has codegen && gate "nightly report test" bash scripts/test-nightly-report.sh
if [ ${#ws[@]} -gt 0 ]; then
  gate "cargo clippy" cargo clippy "${ws[@]}" --all-targets -- -D warnings
  # nextest runs the tests of all binaries in parallel (cargo test runs one binary after another);
  # it skips doctests, which cargo test --doc runs.
  command -v cargo-nextest >/dev/null || {
    echo "GATE FAILED: cargo-nextest missing (cargo install cargo-nextest --locked)" >&2
    exit 1
  }
  # Crates whose tests share one C# worker per process: nextest's process per test starts a worker
  # for each, which takes 3x as long (docs/ai/performance/numbers.md), so cargo test runs them.
  shared=(lang-csharp)
  gate "cargo nextest" "${NO_WORKER[@]}" cargo nextest run "${ws[@]}" --no-fail-fast --no-tests=pass \
    -E "not ($(printf 'package(%s) | ' "${shared[@]}" | sed 's/ | $//'))"
  for c in "${shared[@]}"; do
    case " ${ws[*]} " in *" --workspace "* | *" $c "*) gate "cargo test -p $c" "${NO_WORKER[@]}" cargo test -p "$c" --tests --no-fail-fast ;; esac
  done
  # Doctests need a library target: -p of a binary-only crate fails.
  doc=()
  for a in "${ws[@]}"; do
    case "$a" in -p) ;; --workspace) doc+=("$a") ;; *) [ -f "crates/$a/src/lib.rs" ] && doc+=(-p "$a") ;; esac
  done
  [ ${#doc[@]} -gt 0 ] && gate "cargo test --doc" cargo test "${doc[@]}" --doc
fi
if has landing; then
  # Corpus files that equal the reference formatter's output must still do (scripts/parity_landing.py). CI fetches the corpora (cached);
  # elsewhere a missing corpus skips its leg with the fetch script named.
  [ -n "${CI:-}" ] && for f in $(python3 scripts/parity_landing.py --fetch); do gate "fetch $f" bash "$f"; done
  gate "landing check" bash scripts/parity.sh landing
fi
if has sample-plugin; then
  # The sample plugin is a workspace of its own: format check and its native rule tests. With a
  # shared CARGO_TARGET_DIR it gets its own subdirectory (two workspaces in one deps dir confuse rustc).
  [ -n "${CARGO_TARGET_DIR:-}" ] && export CARGO_TARGET_DIR=$CARGO_TARGET_DIR/sample-host
  gate "sample plugin fmt" cargo fmt --manifest-path tests/plugins/sample/Cargo.toml -- --check
  gate "sample plugin tests" cargo test --manifest-path tests/plugins/sample/Cargo.toml
fi
if [ "$rust_only" -eq 0 ]; then
  for s in $steps; do
    case "$s" in worker:*) gate "worker ${s#worker:}" bash "workers/${s#worker:}/check.sh" ;; esac
  done
  if has vscode; then
    if [ -n "$npm_pid" ]; then
      wait "$npm_pid" || {
        tail -n 15 .cargo/tmp/npm-ci.log
        echo "GATE FAILED: npm ci (log .cargo/tmp/npm-ci.log)" >&2
        exit 1
      }
    fi
    gate "vscode typecheck" npm --prefix editors/vscode run typecheck
    gate "vscode lint" npm --prefix editors/vscode run lint
    gate "vscode test" npm --prefix editors/vscode run test
    gate "vscode build" npm --prefix editors/vscode run build
  fi
fi
echo "ALL GATES PASSED (${SECONDS}s)"
rm -f "$glog.step"
# Build caches only grow; warn before the disk fills (it has, mid-build).
free_gb=$(df -BG --output=avail "${CARGO_TARGET_DIR:-target}" 2>/dev/null | tail -1 | tr -dc 0-9)
[ -n "$free_gb" ] && [ "$free_gb" -lt 30 ] && echo "warning: ${free_gb} GB free on the build disk; run scripts/clean-slots.sh" >&2
exit 0
