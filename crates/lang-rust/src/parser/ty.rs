//! Paths, generic parameters and arguments, bounds, where clauses and types.
//!
//! concept: none (the productions of Rust on the parser kit of core_syntax::parse)

use super::P;
use crate::generated::kind as k;
use core_syntax::SyntaxKind;

/// How a path takes generic arguments.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mode {
    /// `Vec<u8>`, `Fn(u8) -> u8`, `Vec::<u8>`.
    Type,
    /// `Vec::<u8>` only (`<` is less-than).
    Expr,
    /// None (a visibility, a `use`, an attribute).
    Plain,
}

/// A token that is a path segment.
pub(super) fn is_segment(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        k::IDENTIFIER | k::CRATE | k::SELF_VALUE | k::SELF_TYPE | k::SUPER
    )
}

impl P<'_> {
    /// A `<` that opens generic arguments: not the start of `<=`.
    fn lt_at(&self, n: usize) -> bool {
        self.nth(n) == k::LT && !(self.nth(n + 1) == k::ASSIGN && self.touches(n))
    }

    /// A path: one plain name is its token, anything longer a `Path` node.
    pub(super) fn path(&mut self, mode: Mode) {
        let first = self.cur();
        let next = self.nth(1);
        let generic = mode == Mode::Type && (self.lt_at(1) || next == k::L_PAREN);
        if is_segment(first) && next != k::COLON_COLON && !generic {
            return self.bump();
        }
        self.start(k::PATH);
        if self.at(k::LT) {
            self.qself();
            if !self.at(k::COLON_COLON) {
                self.error("expected `::` after a qualified path");
            }
        }
        self.eat(k::COLON_COLON);
        loop {
            if is_segment(self.cur()) {
                self.bump();
            } else {
                self.error("expected a path segment");
                break;
            }
            if mode != Mode::Plain {
                if mode == Mode::Type && self.lt_at(0) {
                    self.generic_args();
                } else if self.at(k::COLON_COLON) && self.nth(1) == k::LT {
                    self.bump();
                    self.generic_args();
                } else if mode == Mode::Type && self.at(k::L_PAREN) {
                    self.paren_args();
                }
            }
            if self.at(k::COLON_COLON) && is_segment(self.nth(1)) {
                self.bump();
            } else {
                break;
            }
        }
        self.finish();
    }

    /// `<T as Trait>`.
    fn qself(&mut self) {
        self.start(k::Q_PATH);
        self.bump();
        self.ty();
        if self.eat(k::AS) {
            self.path(Mode::Type);
        }
        self.expect(k::GT, "`>`");
        self.finish();
    }

    /// `<` arguments `>`: lifetimes, types, constants, `Item = T` and `Item: Bound`.
    pub(super) fn generic_args(&mut self) {
        self.start(k::GENERIC_ARGS);
        let open = self.p.pos;
        self.bump();
        while !self.at_eof() && !self.at(k::GT) {
            let before = self.p.pos;
            self.generic_arg();
            if self.eat(k::COMMA) || self.at(k::GT) {
                continue;
            }
            if !self.recover(before) {
                break;
            }
        }
        self.close(open, k::GT);
        self.finish();
    }

    fn generic_arg(&mut self) {
        match self.cur() {
            k::LIFETIME | k::INTEGER | k::FLOAT | k::STRING | k::CHAR | k::BOOLEAN => self.bump(),
            k::L_BRACE => self.block(),
            k::OPERATOR if self.at_op("-") => {
                self.start(k::UNARY_EXPR);
                self.bump();
                self.bump();
                self.finish();
            }
            _ => {
                let cp = self.cp();
                self.ty();
                if self.at(k::ASSIGN) {
                    self.bump();
                    self.ty();
                    self.wrap(cp, k::ASSOC_TYPE_ARG);
                } else if self.at(k::COLON) {
                    self.bump();
                    self.bounds();
                    self.wrap(cp, k::ASSOC_TYPE_ARG);
                }
            }
        }
    }

    /// `(A, B) -> C` after the name of a `Fn` bound or type.
    fn paren_args(&mut self) {
        self.start(k::PAREN_ARGS);
        let open = self.p.pos;
        self.bump();
        while !self.at_eof() && !self.at(k::R_PAREN) {
            let before = self.p.pos;
            self.ty();
            if self.eat(k::COMMA) || self.at(k::R_PAREN) {
                continue;
            }
            if !self.recover(before) {
                break;
            }
        }
        self.close(open, k::R_PAREN);
        if self.at(k::ARROW) {
            self.ret_type();
        }
        self.finish();
    }

    /// `-> Type`.
    pub(super) fn ret_type(&mut self) {
        self.start(k::RET_TYPE);
        self.bump();
        self.ty_no_plus();
        self.finish();
    }

    /// `<` generic parameters `>`.
    pub(super) fn generic_params(&mut self) {
        self.start(k::GENERIC_PARAMS);
        let open = self.p.pos;
        self.bump();
        while !self.at_eof() && !self.at(k::GT) {
            let before = self.p.pos;
            let cp = self.cp();
            self.attrs();
            match self.cur() {
                k::LIFETIME => {
                    self.bump();
                    if self.eat(k::COLON) {
                        self.bounds();
                    }
                    self.wrap(cp, k::LIFETIME_PARAM);
                }
                k::CONST => {
                    self.bump();
                    self.expect(k::IDENTIFIER, "a name");
                    self.expect(k::COLON, "`:`");
                    self.ty();
                    if self.eat(k::ASSIGN) {
                        self.const_arg();
                    }
                    self.wrap(cp, k::CONST_PARAM);
                }
                k::IDENTIFIER => {
                    self.bump();
                    if self.eat(k::COLON) {
                        self.bounds();
                    }
                    if self.eat(k::ASSIGN) {
                        self.ty();
                    }
                    self.wrap(cp, k::TYPE_PARAM);
                }
                _ => {}
            }
            if self.eat(k::COMMA) || self.at(k::GT) {
                continue;
            }
            if !self.recover(before) {
                break;
            }
        }
        self.close(open, k::GT);
        self.finish();
    }

    /// The default of a const parameter: a literal, a name or a block.
    fn const_arg(&mut self) {
        if self.at(k::L_BRACE) {
            self.block();
        } else if self.at_op("-") {
            self.generic_arg();
        } else if is_segment(self.cur()) {
            self.path(Mode::Expr);
        } else {
            self.generic_arg();
        }
    }

    /// Whether a bound starts at the current token.
    fn starts_bound(&self) -> bool {
        matches!(
            self.cur(),
            k::LIFETIME
                | k::QUESTION
                | k::TILDE
                | k::FOR
                | k::L_PAREN
                | k::USE
                | k::CONST
                | k::COLON_COLON
                | k::LT
        ) || is_segment(self.cur())
    }

    /// `Bound + Bound` after a `:` (nothing when no bound starts).
    pub(super) fn bounds(&mut self) {
        if !self.starts_bound() {
            return;
        }
        self.start(k::TYPE_BOUNDS);
        self.bounds_list();
        self.finish();
    }

    fn bounds_list(&mut self) {
        loop {
            self.bound();
            if self.at_op("+") && self.nth_starts_bound() {
                self.bump();
            } else {
                break;
            }
        }
    }

    fn nth_starts_bound(&self) -> bool {
        matches!(
            self.nth(1),
            k::LIFETIME
                | k::QUESTION
                | k::TILDE
                | k::FOR
                | k::L_PAREN
                | k::USE
                | k::CONST
                | k::COLON_COLON
                | k::LT
        ) || is_segment(self.nth(1))
    }

    fn bound(&mut self) {
        let cp = self.cp();
        match self.cur() {
            k::LIFETIME => return self.bump(),
            k::L_PAREN => {
                self.bump();
                self.bound();
                self.expect(k::R_PAREN, "`)`");
            }
            k::USE => {
                self.bump();
                if self.at(k::LT) {
                    self.generic_args();
                }
            }
            _ => {
                let mut plain = true;
                if self.at(k::QUESTION) || self.at(k::TILDE) {
                    self.bump();
                    plain = false;
                }
                if self.at(k::CONST) || self.at_word("async") {
                    self.bump();
                    plain = false;
                }
                if self.at(k::FOR) {
                    self.for_lifetimes();
                    plain = false;
                }
                if is_segment(self.cur()) || self.at(k::COLON_COLON) || self.at(k::LT) {
                    self.path(Mode::Type);
                } else {
                    self.error("expected a bound");
                    return;
                }
                if plain {
                    return;
                }
            }
        }
        self.wrap(cp, k::TYPE_BOUND);
    }

    /// `for<'a, 'b>`.
    pub(super) fn for_lifetimes(&mut self) {
        self.bump();
        if self.at(k::LT) {
            self.generic_params();
        } else {
            self.error("expected `<` after `for`");
        }
    }

    /// `where` predicates, up to a `{`, `;`, `=` or the end.
    pub(super) fn where_clause(&mut self) {
        if !self.at(k::WHERE) {
            return;
        }
        self.start(k::WHERE_CLAUSE);
        self.bump();
        while !self.at_eof() && !matches!(self.cur(), k::L_BRACE | k::SEMI | k::ASSIGN) {
            let before = self.p.pos;
            let cp = self.cp();
            if self.at(k::FOR) {
                self.for_lifetimes();
            }
            if self.at(k::LIFETIME) {
                self.bump();
            } else if self.starts_type() {
                self.ty_no_plus();
            } else {
                break;
            }
            if self.expect(k::COLON, "`:`") {
                self.bounds();
            }
            self.wrap(cp, k::WHERE_PRED);
            if !self.eat(k::COMMA) && self.p.pos == before {
                break;
            }
        }
        self.finish();
    }

    /// Whether a type starts at the current token.
    pub(super) fn starts_type(&self) -> bool {
        matches!(
            self.cur(),
            k::L_PAREN
                | k::L_BRACKET
                | k::AMP
                | k::BANG
                | k::UNDERSCORE
                | k::FN
                | k::UNSAFE
                | k::EXTERN
                | k::FOR
                | k::IMPL
                | k::LT
                | k::COLON_COLON
        ) || is_segment(self.cur())
            || self.at_op("*")
    }

    /// A type; a path may be followed by `+ Bound` (a bare trait object).
    pub(super) fn ty(&mut self) {
        self.type_(true);
    }

    /// A type that no `+` goes on after (the target of `as`, a return type).
    pub(super) fn ty_no_plus(&mut self) {
        self.type_(false);
    }

    fn type_(&mut self, plus: bool) {
        if !self.enter() {
            return;
        }
        match self.cur() {
            k::IDENTIFIER if self.at_word("dyn") && self.dyn_follows() => {
                self.start(k::DYN_TRAIT_TYPE);
                self.bump();
                self.bounds();
                self.finish();
            }
            k::IDENTIFIER
            | k::CRATE
            | k::SELF_VALUE
            | k::SELF_TYPE
            | k::SUPER
            | k::COLON_COLON
            | k::LT => {
                let cp = self.cp();
                self.path(Mode::Type);
                if self.at(k::BANG) && self.nth_open(1) {
                    self.bump();
                    self.token_tree();
                    self.wrap(cp, k::MACRO_TYPE);
                } else if plus && self.at_op("+") && self.nth_starts_bound() {
                    self.bump();
                    self.bounds_list();
                    self.wrap(cp, k::TYPE_BOUNDS);
                }
            }
            k::L_PAREN => self.tuple_type(),
            k::L_BRACKET => {
                let cp = self.cp();
                self.bump();
                self.ty();
                let kind = if self.eat(k::SEMI) {
                    self.expr();
                    k::ARRAY_TYPE
                } else {
                    k::SLICE_TYPE
                };
                self.expect(k::R_BRACKET, "`]`");
                self.wrap(cp, kind);
            }
            k::AMP => {
                self.start(k::REF_TYPE);
                self.bump();
                self.eat(k::LIFETIME);
                self.eat(k::MUT);
                self.type_(false);
                self.finish();
            }
            k::BANG => {
                self.start(k::NEVER_TYPE);
                self.bump();
                self.finish();
            }
            k::UNDERSCORE => self.bump(),
            k::OPERATOR if self.at_op("*") => {
                self.start(k::PTR_TYPE);
                self.bump();
                if !self.eat(k::CONST) && !self.eat(k::MUT) {
                    self.error("expected `mut` or `const` in a raw pointer type");
                }
                self.type_(false);
                self.finish();
            }
            k::FN | k::UNSAFE | k::EXTERN => self.fn_ptr_type(),
            k::FOR => {
                let cp = self.cp();
                self.for_lifetimes();
                self.type_(plus);
                self.wrap(cp, k::FOR_TYPE);
            }
            k::IMPL => {
                self.start(k::IMPL_TRAIT_TYPE);
                self.bump();
                self.bounds();
                self.finish();
            }
            _ => self.error("expected a type"),
        }
        self.leave();
    }

    /// `dyn` is the keyword when a bound follows (`dyn` is a name in edition 2015).
    fn dyn_follows(&self) -> bool {
        match self.nth(1) {
            k::LT | k::COLON_COLON => self.nth(1) == k::COLON_COLON && is_segment(self.nth(2)),
            k::LIFETIME | k::QUESTION | k::FOR | k::L_PAREN | k::CONST => true,
            kind => is_segment(kind),
        }
    }

    fn tuple_type(&mut self) {
        let cp = self.cp();
        let open = self.p.pos;
        self.bump();
        let mut elements = 0;
        let mut comma = false;
        while !self.at_eof() && !self.at(k::R_PAREN) {
            let before = self.p.pos;
            self.ty();
            elements += 1;
            comma = self.eat(k::COMMA);
            if !comma && !self.at(k::R_PAREN) && !self.recover(before) {
                break;
            }
        }
        self.close(open, k::R_PAREN);
        let paren = elements == 1 && !comma;
        self.wrap(cp, if paren { k::PAREN_TYPE } else { k::TUPLE_TYPE });
    }

    /// `[for<'a>] [unsafe] [extern "C"] fn(A, name: B, ...) -> C`.
    fn fn_ptr_type(&mut self) {
        self.start(k::FN_PTR_TYPE);
        if self.at(k::UNSAFE) {
            self.bump();
        }
        if self.at(k::EXTERN) {
            self.abi();
        }
        if self.expect(k::FN, "`fn`") && self.at(k::L_PAREN) {
            self.list(k::PARAM_LIST, k::R_PAREN, |p| {
                let cp = p.cp();
                p.attrs();
                if p.at(k::DOT_DOT_DOT) {
                    return p.bump();
                }
                let named =
                    matches!(p.cur(), k::IDENTIFIER | k::UNDERSCORE) && p.nth(1) == k::COLON;
                if named {
                    p.bump();
                    p.bump();
                }
                p.ty();
                p.wrap(cp, k::PARAM);
            });
            if self.at(k::ARROW) {
                self.ret_type();
            }
        }
        self.finish();
    }

    /// `extern` and its ABI string.
    pub(super) fn abi(&mut self) {
        self.start(k::ABI);
        self.bump();
        if matches!(self.cur(), k::STRING | k::RAW_STRING) {
            self.bump();
        }
        self.finish();
    }
}
