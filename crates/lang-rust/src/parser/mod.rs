//! The Rust parser: recursive descent over the tokens of `lexer` that builds the lossless tree of
//! `grammars/rust.grammar` through the parser kit of `core_syntax::parse`. It never fails: an
//! unexpected token is an error (the file stays as written) and parsing goes on at the next
//! item, statement, list element or closing bracket, so a damaged file has its error where the
//! damage is. The newest syntax of every edition is accepted (what an edition forbids is a rule,
//! not a parse error).
//!
//! Left-recursive shapes (binary operators, calls, method chains) are loops that wrap what was
//! built with a checkpoint; recursion that follows the nesting of the source is counted by
//! `enter` and ends in one `ERROR` node at `DEPTH` levels.
//!
//! concept: none (the productions of Rust on the parser kit of core_syntax::parse)

mod expr;
mod item;
mod pat;
mod ty;

use crate::generated::kind as k;
use crate::lexer::lex;
use core_syntax::parse::{self, Parsed};
use core_syntax::{Checkpoint, SyntaxKind};
use provider_api::{ParseResult, SourceFile};

/// Nesting levels (of expressions, blocks, types, patterns and token trees) before the rest of
/// the file is one `ERROR` node.
const DEPTH: usize = 200;

pub fn parse_file(file: &SourceFile) -> ParseResult {
    let Parsed { tree, errors } = parse(&file.text);
    ParseResult { tree, errors }
}

pub fn parse(src: &str) -> Parsed {
    let mut p = P {
        p: parse::Parser::new(src, lex(src), k::TRIVIA_MASK, k::EOF),
        no_struct: false,
        pre: None,
        brace_macro_end: usize::MAX,
    };
    p.p.start(k::SOURCE_FILE);
    p.inner_attrs();
    while !p.at_eof() {
        p.items();
        if !p.at_eof() {
            p.stray();
        }
    }
    p.p.bump(); // Eof
    p.p.finish();
    p.p.done()
}

pub(crate) struct P<'a> {
    p: parse::Parser<'a>,
    /// A struct literal may not start here (the head of an `if`, `while`, `for` or `match`).
    no_struct: bool,
    /// Where the left operand of the operator chain started when it is built already (a
    /// block-like statement that a `.` or `?` went on with).
    pre: Option<Checkpoint>,
    /// The token index after the last macro call delimited by braces (a statement that needs no `;`).
    brace_macro_end: usize,
}

impl<'a> P<'a> {
    #[inline]
    fn cur(&self) -> SyntaxKind {
        self.p.cur()
    }

    /// The kind `n` tokens ahead; `Eof` past the end.
    #[inline]
    fn nth(&self, n: usize) -> SyntaxKind {
        self.p.kind_at((self.p.pos + n).min(self.p.eof_index()))
    }

    #[inline]
    fn at(&self, kind: SyntaxKind) -> bool {
        self.cur() == kind
    }

    #[inline]
    fn at_eof(&self) -> bool {
        self.p.at_eof()
    }

    #[inline]
    fn text(&self) -> &'a str {
        self.p.text_at(self.p.pos)
    }

    fn nth_text(&self, n: usize) -> &'a str {
        self.p.text_at((self.p.pos + n).min(self.p.eof_index()))
    }

    /// The current token is the weak keyword `word` (an `Identifier`).
    #[inline]
    fn at_word(&self, word: &str) -> bool {
        self.cur() == k::IDENTIFIER && self.text() == word
    }

    fn nth_word(&self, n: usize, word: &str) -> bool {
        self.nth(n) == k::IDENTIFIER && self.nth_text(n) == word
    }

    /// The current token is the operator `text` (`+`, `*`, `-`).
    fn at_op(&self, text: &str) -> bool {
        self.cur() == k::OPERATOR && self.text() == text
    }

    #[inline]
    fn bump(&mut self) {
        self.p.bump();
    }

    fn eat(&mut self, kind: SyntaxKind) -> bool {
        let yes = self.at(kind);
        if yes {
            self.bump();
        }
        yes
    }

    fn expect(&mut self, kind: SyntaxKind, what: &str) -> bool {
        let yes = self.eat(kind);
        if !yes {
            self.error(format!("expected {what}"));
        }
        yes
    }

    fn error(&mut self, message: impl Into<String>) {
        self.p.error("syntax-error", message);
    }

    fn cp(&self) -> Checkpoint {
        self.p.builder.checkpoint()
    }

    /// A node of `kind` around everything built since `cp`.
    fn wrap(&mut self, cp: Checkpoint, kind: SyntaxKind) {
        self.p.builder.start_node_at(cp, kind);
        self.p.builder.finish_node();
    }

    fn start(&mut self, kind: SyntaxKind) {
        self.p.start(kind);
    }

    fn finish(&mut self) {
        self.p.finish();
    }

    /// Goes one level deeper; at `DEPTH` the rest of the file is one `ERROR` node and `false`.
    fn enter(&mut self) -> bool {
        if self.p.enter(DEPTH) {
            return true;
        }
        self.p.too_deep("constructs", DEPTH);
        self.p.error_rest();
        false
    }

    fn leave(&mut self) {
        self.p.leave();
    }

    /// A token that cannot go on here: one `ERROR` node of it.
    fn stray(&mut self) {
        self.error("unexpected token");
        self.p.bump_error();
    }

    /// Whether the tokens `n` and `n + 1` ahead touch.
    fn touches(&self, n: usize) -> bool {
        self.p
            .touches_next((self.p.pos + n).min(self.p.eof_index()))
    }

    /// The `(`, `[` or `{` of a delimited group (a token tree, a macro call).
    fn at_open(&self) -> bool {
        matches!(self.cur(), k::L_PAREN | k::L_BRACKET | k::L_BRACE)
    }

    /// `(`, `[` or `{` `n` tokens ahead.
    fn nth_open(&self, n: usize) -> bool {
        matches!(self.nth(n), k::L_PAREN | k::L_BRACKET | k::L_BRACE)
    }

    /// A bracketed, comma separated list: the node of `kind`, the opener, the elements `item`
    /// parses, the closer. An element that takes no token is an error; a `;` or a closer of an
    /// outer group ends the list (the opener gets the error).
    fn list(&mut self, kind: SyntaxKind, close: SyntaxKind, mut item: impl FnMut(&mut Self)) {
        self.start(kind);
        let open = self.p.pos;
        self.bump();
        while !self.at_eof() && !self.at(close) {
            let before = self.p.pos;
            item(self);
            if self.eat(k::COMMA) || self.at(close) {
                continue;
            }
            if !self.recover(before) {
                break;
            }
        }
        self.close(open, close);
        self.finish();
    }

    /// The `close` of the group opened at real token `open`, or the error on the opener.
    fn close(&mut self, open: usize, close: SyntaxKind) {
        let message = match close {
            k::R_PAREN => "expected `)` for this `(`",
            k::R_BRACKET => "expected `]` for this `[`",
            k::R_BRACE => "expected `}` for this `{`",
            _ => "unclosed `<`",
        };
        self.p.close_at(open, close, "unclosed-delimiter", message);
    }

    /// After an element of a list that is followed by neither `,` nor the closer (`before`: the
    /// position where the element started); `false` when the list ends here.
    fn recover(&mut self, before: usize) -> bool {
        let stop = self.at_group_end() || self.at(k::L_BRACE);
        self.p.list_recover(before, stop, "`,`")
    }

    /// A token that an enclosing construct ends at: a closing bracket or `;`.
    fn at_group_end(&self) -> bool {
        matches!(self.cur(), k::R_PAREN | k::R_BRACKET | k::R_BRACE | k::SEMI)
    }
}
