#!/usr/bin/env bash
# Regenerates src/parser.c of a forked grammar in grammars/tree-sitter-<lang>/ from its grammar.js.
# Usage: scripts/grammar-regen.sh <lang>. The tree-sitter CLI is dev-only and pinned: commit the
# regenerated parser.c with the grammar.js change (build, gate and CI compile the committed C).
set -euo pipefail
cd "$(dirname "$0")/.."
pin=0.25.10
lang=${1:?usage: scripts/grammar-regen.sh <lang>}
dir=grammars/tree-sitter-$lang
[ -f "$dir/grammar.js" ] || {
  echo "grammar-regen.sh: no fork in $dir" >&2
  exit 2
}
if [ "$(tree-sitter --version 2>/dev/null | awk '{print $2}')" != "$pin" ]; then
  cargo install tree-sitter-cli --locked --version "$pin"
fi
cd "$dir"
# A fork of several grammars (tree-sitter-md: block and inline) keeps each in a subfolder.
if [ -f grammar.js ]; then
  tree-sitter generate
else
  for sub in */grammar.js; do
    (cd "$(dirname "$sub")" && tree-sitter generate)
  done
fi
# tree-sitter 0.25.10 emits `optimize ("O0")`; the earlier generator's `"jump-tables"` keeps the
# lexer's switches table-driven (without it gcc compiles them as compare chains: +16% parse).
if [ "$lang" = md ]; then
  sed -i 's|^#pragma GCC optimize ("O0")$|#pragma GCC optimize ("O0", "jump-tables")|' \
    tree-sitter-markdown/src/parser.c tree-sitter-markdown-inline/src/parser.c
fi
