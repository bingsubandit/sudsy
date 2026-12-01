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
| `assignment_layout` | `compact`, `fluid`, `break`, `multiline`, `below` | `below` | Where the value after `=` (or `=>`) goes when the line is too long: `compact` moves a binary expression, a conditional or a query to the next line and leaves any other value on the line; `fluid` also moves strings, collection expressions and property initializers, and any other value whose first line does not fit after the operator (a string that spans lines stays on the operator's line; the body of an expression lambda moves below `=>`; chains `a = b = c` get layouts of their own); `break` moves every value that does not fit; `multiline` does the same except for a value with no place to break a line, which stays; `below` moves a value that does not fit on the operator's line below it only when it then fits on one line. |
| `assignment_hug_kinds` | list of words | `[IfExpr, MatchExpr, Block, LoopExpr, WhileExpr, ForExpr]` | Node kinds of a value that stays on the operator's line and breaks inside (an array literal: `entries = [`). |
| `binary_group_single` | bool | `true` | A single binary operation (`a(...) == b`) whose parent, left and right side are no operation of its kind breaks before its operator only when the operator and the right side do not fit on the line where the left side ends, however the left side breaks (an operator at the start of a line only; one at the end always does this). |
| `binary_break_kinds` | list of words | `[LetExpr]` | Node kinds of an operand that make a chain break at its operators whatever its width (`a && let Some(x) = y && b`); an operator stays on the line of a left side no longer than an indentation. |
| `member_chain_style` | `fluent`, `grouped`, `wrapped`, `soft`, `fitted` | `fitted` | Layout of a chain of member accesses and calls that does not fit: `soft` keeps the accesses in front of the first call with the head and, once there are `member_chain_min_groups` groups after it, puts every access that follows a call or an index on a line of its own, without indentation of its own; `fluent` breaks before every dot once there are `member_chain_min_calls` calls; `grouped` keeps the head, its calls and indexes in the first group and puts a call group per line after it (a chain of up to two groups stays on one line); `wrapped` keeps the accesses in front of the first call with the head and puts every later dot on a line of its own, a call after a block or argument list that ends on a line of its own staying on that line; `fitted` keeps a chain on one line within `member_chain_width` columns, else puts every link below the head on a line of its own when each fits (the last one may run over lines). |
| `member_chain_short_head` | int 0-100 | `4` | A name of at most this many characters at the head of a broken member chain stays on the line of the first call (`x.foo()`); a capitalized name, `this`, `base`, `super` and a keyword type always do. |
| `member_chain_width` | int 0-1000 | `60` | The links of a member chain on one line are at most this many columns wide, else the chain breaks (`fitted` style; 0: no limit). |
<!-- /generated -->

## Parity with rustfmt

Measured on the 892 corpus files rustfmt formats (`.cargo/tmp` harness of the parity step: format with the file edition, compare with `rustfmt` output): 720 identical (80.7%), bar 758 (85%); second format differs on 7 files. Format time in [../performance/numbers.md](../performance/numbers.md). Causes left, by hunks (total 600, ranked; each is a missing rustfmt rule, none is called out of reach):

1. Macro calls (114 hunks, 42 files): `assert!(chain)` whose chain breaks goes expanded, not hugged; nested-call chain width.
2. Call arguments (81, 43 files): last-argument overflow in nested calls, `fn_call_width` of inner calls.
3. Closures (67, 33) and chains (67, 31): a long chain head merging into the closure, `unwrap_or(if ..)` bodies, `chain_width` with `?`.
4. Match arms (41, 24) and comments (37, 25): a trailing comment whose continuation is not column aligned.
5. Record patterns with `..` (3 files): fields without the rest at most 18 columns, the whole at most 18 else braces broken with the fields on one line.
6. Use lists (ordering and merging), `where` placement, `pub type X<K, V> =` breaking, `extern "C"` default ABI, `<T as ::path>` spacing, or-pattern fill width (rustfmt reserves 4 more columns).
