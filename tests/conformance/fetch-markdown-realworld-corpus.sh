#!/usr/bin/env bash
# Fetches the pinned real-world Markdown into tests/conformance/corpus/markdown-real/<repo> (gitignored), for the
# independent meaning check (scripts/first-use/corpus.sh): Prettier's markdown format-test inputs (tag 3.9.10 commit),
# The Rust Book, the Vite docs and the VS Code docs.
source "$(dirname "$0")/tarball-corpus.sh"
fetch_tarballs markdown-real <<'EOF2'
prettier/prettier 1172b82c295c4f889fd787dc6c78c3e194ebf353 */tests/format/markdown/*
rust-lang/book 0dc9b6b273e51160f839868c1b8287a4e4221cec *.md
vitejs/vite 744c1c3c6a98234674b51a081467c4c17e16337f */docs/*.md
microsoft/vscode-docs 98fd20ed40dfda56a143a4f10fa7f244e70ad07a *.md
EOF2
# The CommonMark spec's examples (fetch-markdown-corpus.sh) as files, one per example: corpus/markdown-real/commonmark/NNN.md
spec="$(dirname "$0")/corpus/commonmark/spec.json"
out="$(dirname "$0")/corpus/markdown-real/commonmark"
if [ -f "$spec" ] && [ ! -d "$out" ]; then
  mkdir -p "$out"
  python3 -I - "$spec" "$out" <<'PY'
import json, sys
for e in json.load(open(sys.argv[1])):
    open(f"{sys.argv[2]}/{e['example']:03}.md", "w", newline="\n").write(e["markdown"])
PY
fi
