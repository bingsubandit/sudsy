#!/usr/bin/env bash
# Test of the `main CI:` line of scripts/nightly-parity-report.sh with a fake `gh`: green, and red with its streak start and failed jobs.
set -euo pipefail
cd "$(dirname "$0")/.."
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
mkdir "$d/bin"
cat >"$d/bin/gh" <<'SH'
#!/usr/bin/env bash
# gh api <path> --jq <filter>: serves $FAKE_RUNS for the ci.yml run list and $FAKE_JOBS for the jobs; the filter runs through jq.
path=$2
filter=.
[ "${3:-}" = --jq ] && filter=$4
case $path in
  */workflows/ci.yml/runs*) jq -c "$filter" <<<"$FAKE_RUNS" ;;
  */jobs*) jq -r "$filter" <<<"$FAKE_JOBS" ;;
  *) exit 1 ;;
esac
SH
chmod +x "$d/bin/gh"
run() { PATH="$d/bin:$PATH" GITHUB_REPOSITORY=o/r bash scripts/nightly-parity-report.sh 1 2>/dev/null | head -1; }
check() {
  [ "$1" = "$2" ] || {
    echo "FAIL: got '$1', want '$2'" >&2
    exit 1
  }
}
export FAKE_JOBS='{"jobs":[{"name":"deny","conclusion":"failure"},{"name":"test","conclusion":"success"},{"name":"lint","conclusion":"failure"}]}'
export FAKE_RUNS='{"workflow_runs":[{"id":3,"head_sha":"cccccccccc","created_at":"2026-12-03T01:00:00Z","conclusion":"success"}]}'
check "$(run)" "main CI: green"
export FAKE_RUNS='{"workflow_runs":[{"id":5,"head_sha":"eeeeeeeeee","created_at":"2026-12-05T01:00:00Z","conclusion":"failure"},{"id":4,"head_sha":"dddddddddd","created_at":"2026-12-04T01:00:00Z","conclusion":"cancelled"},{"id":3,"head_sha":"cccccccccc","created_at":"2026-12-03T01:00:00Z","conclusion":"failure"},{"id":2,"head_sha":"bbbbbbbbbb","created_at":"2026-12-02T01:00:00Z","conclusion":"success"}]}'
check "$(run)" "main CI: red since ccccccccc 2026-12-03: deny, lint"
echo "nightly report test passed"
