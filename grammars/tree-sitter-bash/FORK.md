# Fork of tree-sitter-bash

Upstream: crates.io `tree-sitter-bash` 0.25.1 (tree-sitter/tree-sitter-bash, MIT, [LICENSE](LICENSE)). Regenerate `src/parser.c` after editing `grammar.js` with `scripts/grammar-regen.sh bash`; `src/scanner.c` is edited by hand.

`bindings/rust` is trimmed to the language constant (no queries, node types or doctest) so the workspace's fmt and clippy pass; `tree-sitter generate` does not touch it.

Changes (valid Bash the upstream grammar rejects or mis-parses):
- `grammar.js` `for_statement`: the terminator before `do` is optional without `in` (`for x do`).
- `grammar.js` `concatenation` and `src/scanner.c` (`scan_bare_dollar`): a word may end in `$` after a single part when a terminator follows (`grep -q 404$; then`); the ending `$` is the external bare-dollar token, so `a=a-$b-$c` reads `$b-` as an expansion, not `$` and the word `b-`.
- `grammar.js` `variable_assignments`: dynamic precedence 1, so `a=1 b=2` + line break + `cmd` is two statements, not one command.
- `grammar.js` `_extglob_blob` and `src/scanner.c` (extglob scan): a single-quoted string inside a case pattern (`--only=*' '*)`, `*\'*`).
- `grammar.js` `redirected_statement`: a here-string may follow other redirects (`cat 2>&1 <<< "x"`).
- `grammar.js` `_statement_not_pipeline`: no `list`, so `a >b && f | c | s | x && r` at the end of the text is a list of a pipeline, not a pipeline whose last element is a list.
- `grammar.js` `herestring_redirect`: more than one literal after `<<<` (`jq <<<"$j" 'x'`: the words after the first are arguments, as `file_redirect` does with its destinations); tree-sitter reduces the command at `<<<`, so the arguments of the `command` rule were unreachable.
- `grammar.js` `redirected_statement` and `_heredoc_command`: a here-document operator may open a statement (`<<EOF cat > f`), and redirects may follow the arguments after its delimiter.
- `grammar.js` `compound_statement` and `src/scanner.c` (`brace_start`): the `{` of a group is the external `_group_start`, emitted only for a `{` that is a word of its own (blank, `;`, `&`, `|`, `<`, `>`, `(`, `)` or the end after it), so a brace expansion may be the command (`{{,us-}ascii,arabic}`).
- `grammar.js` `_extglob_blob`: several quoted strings in a case pattern (`*'(#'[0-9]*')')`).
- `grammar.js` `for_statement`: the variable may be an expansion (`for $cf in $(ls)`, which bash parses and then refuses to run).
