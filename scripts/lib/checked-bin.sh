# Sourced by the scripts that judge the output of `sudsy format` or `sudsy fix` (first-use.sh): the
# binary must run the before/after safety check, which release builds skip. `checked_binary DIR`
# builds the `corpus` profile (optimized, debug assertions on) and prints its path;
# `require_checked_binary PATH` fails for any other binary (a `release` one writes damaged files
# instead of refusing them, so a count of refused files would read 0).
require_checked_binary() {
  case "$1" in
    */corpus/* | */debug/*) ;;
    *)
      echo "$0: $1 runs without the safety check (release builds skip it): use the corpus or debug profile" >&2
      return 1
      ;;
  esac
}

checked_binary() {
  CARGO_TARGET_DIR="$1" cargo build --quiet --profile corpus -p cli >&2 || return 1
  echo "$1/corpus/sudsy"
}
