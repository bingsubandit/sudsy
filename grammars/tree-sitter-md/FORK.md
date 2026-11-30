# Fork of tree-sitter-md

Upstream: crates.io `tree-sitter-md` 0.5.4 (tree-sitter-grammars/tree-sitter-markdown, MIT, [LICENSE](LICENSE)): a block grammar (`tree-sitter-markdown`) and an inline grammar (`tree-sitter-markdown-inline`), both with the default extensions of `common/common.js`. Regenerate both `src/parser.c` after editing a `grammar.js` with `scripts/grammar-regen.sh md`; the `scanner.c` files are edited by hand. Upstream's own corpus (`tree-sitter test` in the upstream repository, with these `grammar.js` and `scanner.c` copied over) passes except the tests of extensions that are off (tags, wiki links).

`bindings/rust` is trimmed to the two language constants; queries, node-types and the benchmark are not copied.

Changes (valid Markdown the upstream grammar rejects):
- Block `grammar.js` `_line` and `conflicts`: a backslash escape is part of a line, so a paragraph starting with a link whose text starts with an escape (`[\_a](b.md)`) is not read as a failed link definition label.
- Block `grammar.js` `build_html_block` for kinds 6 and 7 (they end at a blank line): `_close_block` comes before the break of that blank line, so a container that matches the next blank line (`- <b>` and two blank lines) does not swallow the `_block_close`.
- Inline `src/scanner.c` `parse_leaf_delimiter`: looking for the closing `$` of a math span skips a backslash escape (`[$a](#\$a)`); without it the span opened and the token for its end was missing.

Generated `parser.c` files carry `#pragma GCC optimize ("O0", "jump-tables")`: tree-sitter 0.25.10 emits `("O0")` alone, which cost +16% parse instructions in the bench (x86 gcc); `scripts/grammar-regen.sh md` puts the option back.
