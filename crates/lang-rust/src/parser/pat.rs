//! Patterns.
//!
//! concept: none (the productions of Rust on the parser kit of core_syntax::parse)

use super::P;
use super::ty::{Mode, is_segment};
use crate::generated::kind as k;

impl P<'_> {
    /// A pattern with its `|` alternatives (a leading `|` allowed).
    pub(super) fn pat(&mut self) {
        let cp = self.cp();
        let leading = self.at(k::PIPE) && !self.touches(0);
        if leading {
            self.bump();
        }
        self.pat_single();
        if self.at(k::PIPE) && !(self.touches(0) && self.nth(1) == k::PIPE) {
            while self.at(k::PIPE) && !(self.touches(0) && self.nth(1) == k::PIPE) {
                self.bump();
                self.pat_single();
            }
            self.wrap(cp, k::OR_PAT);
        } else if leading {
            self.wrap(cp, k::OR_PAT);
        }
    }

    /// A pattern without a top-level `|`.
    pub(super) fn pat_single(&mut self) {
        if !self.enter() {
            return;
        }
        self.pat_atom();
        self.leave();
    }

    fn pat_atom(&mut self) {
        let cp = self.cp();
        match self.cur() {
            k::UNDERSCORE | k::BOOLEAN => self.bump(),
            k::INTEGER | k::FLOAT | k::STRING | k::RAW_STRING | k::CHAR => {
                self.bump();
                self.range_end(cp);
            }
            k::OPERATOR if self.at_op("-") => {
                self.bump();
                self.bump();
                self.range_end(cp);
            }
            k::DOT_DOT => {
                // `..` rest, or `..hi` half-open
                self.bump();
                if self.starts_range_bound() {
                    self.pat_bound();
                    self.wrap(cp, k::RANGE_PAT);
                }
            }
            k::DOT_DOT_EQ => {
                self.bump();
                self.pat_bound();
                self.wrap(cp, k::RANGE_PAT);
            }
            k::AMP => {
                self.bump();
                self.eat(k::MUT);
                self.pat_single();
                self.wrap(cp, k::REF_PAT);
            }
            k::L_PAREN => {
                let open = self.p.pos;
                self.bump();
                let (mut n, mut comma) = (0, false);
                while !self.at_eof() && !self.at(k::R_PAREN) {
                    let before = self.p.pos;
                    self.pat();
                    n += 1;
                    comma = self.eat(k::COMMA);
                    if !comma && !self.at(k::R_PAREN) && !self.recover(before) {
                        break;
                    }
                }
                self.close(open, k::R_PAREN);
                self.wrap(
                    cp,
                    if n == 1 && !comma {
                        k::PAREN_PAT
                    } else {
                        k::TUPLE_PAT
                    },
                );
            }
            k::L_BRACKET => {
                self.list(k::SLICE_PAT, k::R_BRACKET, |p| p.pat());
            }
            k::REF | k::MUT => {
                self.bump_binding(cp);
            }
            k::CONST if self.nth(1) == k::L_BRACE => {
                self.bump();
                self.block();
                self.wrap(cp, k::CONST_BLOCK_PAT);
            }
            k::IDENTIFIER
                if self.at_word("box")
                    && self.nth(1) != k::COLON_COLON
                    && is_pat_start(self.nth(1)) =>
            {
                self.bump();
                self.pat_single();
                self.wrap(cp, k::BOX_PAT);
            }
            k::IDENTIFIER
            | k::CRATE
            | k::SELF_VALUE
            | k::SELF_TYPE
            | k::SUPER
            | k::COLON_COLON
            | k::LT => {
                let simple = self.cur() == k::IDENTIFIER
                    && !matches!(
                        self.nth(1),
                        k::COLON_COLON
                            | k::L_PAREN
                            | k::L_BRACE
                            | k::BANG
                            | k::AT
                            | k::DOT_DOT_EQ
                            | k::DOT_DOT
                            | k::DOT_DOT_DOT
                    );
                if simple {
                    return self.bump();
                }
                if self.cur() == k::IDENTIFIER && self.nth(1) == k::AT {
                    return self.bump_binding(cp);
                }
                self.path(Mode::Expr);
                match self.cur() {
                    k::L_PAREN => {
                        self.list(k::TUPLE_PAT, k::R_PAREN, |p| p.pat());
                        self.wrap(cp, k::TUPLE_STRUCT_PAT);
                    }
                    k::L_BRACE => {
                        self.record_pat_fields();
                        self.wrap(cp, k::RECORD_PAT);
                    }
                    k::BANG if self.nth_open(1) => {
                        self.bump();
                        self.token_tree();
                        self.wrap(cp, k::MACRO_PAT);
                    }
                    _ => self.range_end(cp),
                }
            }
            _ => self.error("expected a pattern"),
        }
    }

    /// `ref mut name @ pat`, `mut name`, `name @ pat`.
    fn bump_binding(&mut self, cp: core_syntax::Checkpoint) {
        self.eat(k::REF);
        self.eat(k::MUT);
        if is_segment(self.cur()) {
            self.bump();
        } else {
            self.error("expected a name");
        }
        if self.eat(k::AT) {
            self.pat_single();
        }
        self.wrap(cp, k::IDENT_PAT);
    }

    /// `..=hi`, `..hi` or `..` after the low end of a range pattern; nothing without one.
    fn range_end(&mut self, cp: core_syntax::Checkpoint) {
        if matches!(self.cur(), k::DOT_DOT_EQ | k::DOT_DOT_DOT | k::DOT_DOT) {
            self.bump();
            if self.starts_range_bound() {
                self.pat_bound();
            }
            self.wrap(cp, k::RANGE_PAT);
        }
    }

    fn starts_range_bound(&self) -> bool {
        matches!(
            self.cur(),
            k::INTEGER
                | k::FLOAT
                | k::STRING
                | k::CHAR
                | k::IDENTIFIER
                | k::SELF_TYPE
                | k::CRATE
                | k::COLON_COLON
                | k::LT
        ) || self.at_op("-")
    }

    /// An end of a range pattern: a literal, a negative one or a path.
    fn pat_bound(&mut self) {
        match self.cur() {
            k::INTEGER | k::FLOAT | k::STRING | k::CHAR => self.bump(),
            k::OPERATOR => {
                self.bump();
                self.bump();
            }
            _ => self.path(Mode::Expr),
        }
    }

    /// `{ field: pat, ref mut name, .. }`.
    fn record_pat_fields(&mut self) {
        self.list(k::RECORD_PAT_FIELD_LIST, k::R_BRACE, |p| {
            let cp = p.cp();
            p.attrs();
            if p.at(k::DOT_DOT) {
                return p.bump();
            }
            if matches!(p.cur(), k::IDENTIFIER | k::INTEGER) && p.nth(1) == k::COLON {
                p.bump();
                p.bump();
                p.pat();
                p.wrap(cp, k::RECORD_PAT_FIELD);
            } else if matches!(p.cur(), k::REF | k::MUT | k::IDENTIFIER) {
                p.bump_binding(cp);
            } else {
                p.error("expected a field pattern");
            }
        });
    }
}

fn is_pat_start(kind: core_syntax::SyntaxKind) -> bool {
    matches!(
        kind,
        k::IDENTIFIER | k::UNDERSCORE | k::L_PAREN | k::L_BRACKET | k::AMP | k::REF | k::MUT
    )
}
