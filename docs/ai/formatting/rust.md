# Rust (`lang-rust`)

Reference tool for the format leg: rustfmt (default configuration, the file's edition). Evidence: [../design/rust.md](../design/rust.md).

## Parser
Hand-written lexer and parser (`crates/lang-rust/src/lexer.rs`, `parser/`) on the kit `core_syntax::parse` (`Lexer`, `Parser`, trivia attachment, `climb` over the `precedence` rows of the grammar, depth guard, `bump_joined`). The user chose a hand-written parser because Sudsy competes with rustfmt on speed ([../design/rust.md](../design/rust.md)). Every edition's syntax is accepted (2015 to 2024: `async`, `dyn`, `try` and `gen` are names unless a construct follows, let chains, `unsafe extern`, `gen` blocks, `use<..>` bounds, async closures, `&raw`); an edition's rules are checks of ours, not parse errors.

- Tokens: the keywords have a token kind each, the weak ones (`async`, `await`, `dyn`, `union`, `auto`, `default`, `macro_rules`, `try`, `raw`, `safe`) are `Identifier`s that the parser reads by text. `<`, `>`, `&`, `|` are single tokens and the parser joins them with what touches them (`<<`, `>>=`, `&&`, `||`, `>=`) into one `Operator` token (`Parser::bump_joined`): `Vec<Vec<u8>>` and `&&x` need no token splitting. After `.` a number is an integer of digits (`x.0.1`). `///`, `//!`, `/** */` are `DocComment`, other comments `Comment` (block comments nest). A byte that starts no token is `Unknown`; `~` is a token (macro bodies use it) and an error in an expression.
- Tree: a name, a literal or a lifetime stands as a bare token in an expression, a type or a pattern; `Path` holds a longer path, `GenericArgs` its arguments. Attributes are `Attr` nodes with a `TokenTree` (a macro call is `MacroCall` with a `TokenTree`; the tokens of a tree are not parsed). A statement is `ExprStmt`, `LetStmt` or an item; the last expression of a block is an `ExprStmt` without `;`. Block-like statements (`if`, `match`, loops, blocks, brace macro calls) end where they end unless `.` or `?` goes on; match arms read the same way.
- Errors never stop the parse: a list element that takes no token is an `ERROR` node of one token, an unclosed bracket is reported on its opener, a `;` or closing bracket of an outer group ends a list. Nesting deeper than 200 constructs is one `ERROR` node of the rest of the file.

## Options
<!-- generated:options -->
| Option | Values | Default | Description |
|---|---|---|---|
| `indent_size` | int 1-16 | `4` | Columns per indentation level (also the width of a tab). |
| `line_width` | int 20-1000 | `100` | Preferred maximum line width in columns. |
| `indent_style` | `space`, `tab` | `space` | Indent with spaces or tabs. |
| `final_newline` | bool | `true` | End the file with a newline. |
| `end_of_line` | `auto`, `lf`, `crlf` | `auto` | Line break style of the output: `lf`, `crlf`, or `auto` to keep the file's first line break. |
| `max_blank_lines` | int 0-10 | `1` | Largest number of blank lines kept between items and statements. |
| `style_edition` | `one`, `two` | `one` | The edition of rustfmt's style: `one` (editions 2015 to 2021) orders names in a `use` by snake case, camel case, screaming case; `two` (edition 2024) orders them by code points with digit runs as numbers. |
<!-- /generated -->
