//! Expressions, blocks, statements, attributes and token trees.
//!
//! Binary operators climb on the `precedence` rows of the grammar (`core_syntax::parse::Pratt`);
//! `as` is the loosest-binding-tightest of them. Ranges and assignments sit above the climb.
//!
//! concept: none (the productions of Rust on the parser kit of core_syntax::parse)

use super::P;
use super::ty::Mode;
use crate::generated::kind as k;
use crate::lexer::lex;
use core_syntax::grammars;
use core_syntax::parse::{self, Operator, Pratt, climb};
use core_syntax::{Checkpoint, SyntaxKind};

impl Pratt for P<'_> {
    type Mark = Checkpoint;

    fn mark(&mut self) -> Checkpoint {
        self.pre.unwrap_or_else(|| self.cp())
    }

    fn operand(&mut self) {
        if self.pre.take().is_none() {
            self.unary();
        }
    }

    fn operator(&self) -> Option<Operator> {
        let (text, tokens) = self.binary_text()?;
        let prec = grammars::RUST.get().precedence(text)?;
        Some(Operator {
            prec,
            tokens,
            kind: if text == "as" { k::AS } else { k::OPERATOR },
        })
    }

    fn infix(&mut self, at: Checkpoint, op: Operator) {
        if op.kind == k::AS {
            self.bump();
            self.ty_no_plus();
            return self.wrap(at, k::CAST_EXPR);
        }
        self.p.bump_joined(op.kind, op.tokens);
        climb(self, op.rhs_min());
        self.wrap(at, k::BINARY_EXPR);
    }
}

impl P<'_> {
    /// The text of the binary operator at the current token and how many tokens it takes.
    fn binary_text(&self) -> Option<(&'static str, usize)> {
        let (c1, joined) = (self.nth(1), self.touches(0));
        Some(match self.cur() {
            k::AS => ("as", 1),
            k::LT if joined && c1 == k::LT => {
                if self.touches(1) && self.nth(2) == k::ASSIGN {
                    return None;
                }
                ("<<", 2)
            }
            k::LT if joined && c1 == k::ASSIGN => ("<=", 2),
            k::LT => ("<", 1),
            k::GT if joined && c1 == k::GT => {
                if self.touches(1) && self.nth(2) == k::ASSIGN {
                    return None;
                }
                (">>", 2)
            }
            k::GT if joined && c1 == k::ASSIGN => (">=", 2),
            k::GT => (">", 1),
            k::AMP if joined && c1 == k::AMP => ("&&", 2),
            k::AMP if joined && c1 == k::ASSIGN => return None,
            k::AMP => ("&", 1),
            k::PIPE if joined && c1 == k::PIPE => ("||", 2),
            k::PIPE if joined && c1 == k::ASSIGN => return None,
            k::PIPE => ("|", 1),
            k::OPERATOR => match self.text() {
                "+" => ("+", 1),
                "-" => ("-", 1),
                "*" => ("*", 1),
                "/" => ("/", 1),
                "%" => ("%", 1),
                "^" => ("^", 1),
                "==" => ("==", 1),
                "!=" => ("!=", 1),
                _ => return None,
            },
            _ => return None,
        })
    }

    /// The number of tokens of the assignment operator at the current token (`=`, `+=`, `<<=`).
    fn assign_len(&self) -> Option<usize> {
        let (c1, joined) = (self.nth(1), self.touches(0));
        match self.cur() {
            k::ASSIGN => Some(1),
            k::OPERATOR if self.text().len() == 2 && self.text().ends_with('=') => {
                (!matches!(self.text(), "==" | "!=")).then_some(1)
            }
            k::LT if joined && c1 == k::LT && self.touches(1) && self.nth(2) == k::ASSIGN => {
                Some(3)
            }
            k::GT if joined && c1 == k::GT && self.touches(1) && self.nth(2) == k::ASSIGN => {
                Some(3)
            }
            k::AMP | k::PIPE if joined && c1 == k::ASSIGN => Some(2),
            _ => None,
        }
    }

    /// An expression.
    pub(super) fn expr(&mut self) {
        if !self.enter() {
            return;
        }
        let cp = self.cp();
        self.expr_from(cp);
        self.leave();
    }

    /// An expression with attributes in front of it.
    pub(super) fn expr_attrs(&mut self) {
        let (cp, had) = (self.cp(), self.at(k::POUND));
        self.attrs();
        self.expr();
        if had {
            self.wrap(cp, k::ATTR_EXPR);
        }
    }

    /// An expression that started at `cp`: the operator chain, then a range, then an assignment.
    /// With `pre` set the first operand is built already.
    fn expr_from(&mut self, cp: Checkpoint) {
        if self.pre.is_none() && matches!(self.cur(), k::DOT_DOT | k::DOT_DOT_EQ) {
            self.bump();
            if self.starts_expr() {
                climb(self, 1);
            }
            self.wrap(cp, k::RANGE_EXPR);
            return;
        }
        climb(self, 1);
        if matches!(self.cur(), k::DOT_DOT | k::DOT_DOT_EQ) {
            self.bump();
            if self.starts_expr() {
                climb(self, 1);
            }
            self.wrap(cp, k::RANGE_EXPR);
        }
        if let Some(n) = self.assign_len() {
            if n == 1 {
                self.bump();
            } else {
                self.p.bump_joined(k::OPERATOR, n);
            }
            let rhs = self.cp();
            self.expr_nested(rhs);
            self.wrap(cp, k::ASSIGN_EXPR);
        }
    }

    fn expr_nested(&mut self, cp: Checkpoint) {
        if self.enter() {
            self.expr_from(cp);
            self.leave();
        }
    }

    /// Whether an expression can start at the current token.
    pub(super) fn starts_expr(&self) -> bool {
        match self.cur() {
            k::L_BRACE => !self.no_struct,
            k::OPERATOR => matches!(self.text(), "-" | "*"),
            k::IDENTIFIER
            | k::INTEGER
            | k::FLOAT
            | k::STRING
            | k::RAW_STRING
            | k::CHAR
            | k::BOOLEAN
            | k::UNDERSCORE
            | k::LIFETIME
            | k::L_PAREN
            | k::L_BRACKET
            | k::AMP
            | k::PIPE
            | k::BANG
            | k::POUND
            | k::LT
            | k::COLON_COLON
            | k::CRATE
            | k::SELF_VALUE
            | k::SELF_TYPE
            | k::SUPER
            | k::IF
            | k::MATCH
            | k::WHILE
            | k::LOOP
            | k::FOR
            | k::UNSAFE
            | k::MOVE
            | k::RETURN
            | k::BREAK
            | k::CONTINUE
            | k::LET
            | k::CONST
            | k::STATIC
            | k::DOT_DOT
            | k::DOT_DOT_EQ => true,
            _ => false,
        }
    }

    /// Prefix operators, then an operand with its postfix operators.
    fn unary(&mut self) {
        match self.cur() {
            k::BANG | k::AMP | k::OPERATOR if self.at_prefix() => {
                if !self.enter() {
                    return;
                }
                let cp = self.cp();
                let kind = if self.at(k::AMP) {
                    self.bump();
                    if self.at_word("raw") && matches!(self.nth(1), k::CONST | k::MUT) {
                        self.bump();
                        self.bump();
                    } else {
                        self.eat(k::MUT);
                    }
                    k::REF_EXPR
                } else {
                    self.bump();
                    k::UNARY_EXPR
                };
                self.unary();
                self.wrap(cp, kind);
                self.leave();
            }
            k::POUND if matches!(self.nth(1), k::L_BRACKET | k::BANG) => {
                let cp = self.cp();
                self.attrs();
                self.unary();
                self.wrap(cp, k::ATTR_EXPR);
            }
            _ => {
                let cp = self.cp();
                self.atom();
                self.postfix(cp);
            }
        }
    }

    fn at_prefix(&self) -> bool {
        match self.cur() {
            k::OPERATOR => matches!(self.text(), "-" | "*"),
            _ => true,
        }
    }

    /// `.field`, `.method()`, `.await`, `(args)`, `[index]` and `?` after the operand built from `cp`.
    pub(super) fn postfix(&mut self, cp: Checkpoint) {
        loop {
            match self.cur() {
                k::DOT => match self.nth(1) {
                    k::INTEGER => {
                        self.bump();
                        self.bump();
                        self.wrap(cp, k::FIELD_EXPR);
                    }
                    k::IDENTIFIER if self.nth_word(1, "await") => {
                        self.bump();
                        self.bump();
                        self.wrap(cp, k::AWAIT_EXPR);
                    }
                    k::IDENTIFIER | k::SELF_VALUE | k::SELF_TYPE => {
                        self.bump();
                        self.bump();
                        if self.at(k::COLON_COLON) && self.nth(1) == k::LT {
                            self.bump();
                            self.generic_args();
                        }
                        if self.at(k::L_PAREN) {
                            self.arg_list();
                            self.wrap(cp, k::METHOD_CALL_EXPR);
                        } else {
                            self.wrap(cp, k::FIELD_EXPR);
                        }
                    }
                    _ => {
                        self.bump();
                        self.error("expected a field or a method name after `.`");
                        break;
                    }
                },
                k::L_PAREN => {
                    self.arg_list();
                    self.wrap(cp, k::CALL_EXPR);
                }
                k::L_BRACKET => {
                    let saved = std::mem::replace(&mut self.no_struct, false);
                    let open = self.p.pos;
                    self.bump();
                    self.expr();
                    self.close(open, k::R_BRACKET);
                    self.no_struct = saved;
                    self.wrap(cp, k::INDEX_EXPR);
                }
                k::QUESTION => {
                    self.bump();
                    self.wrap(cp, k::TRY_EXPR);
                }
                _ => break,
            }
        }
    }

    pub(super) fn arg_list(&mut self) {
        let saved = std::mem::replace(&mut self.no_struct, false);
        self.list(k::ARG_LIST, k::R_PAREN, |p| p.expr_attrs());
        self.no_struct = saved;
    }

    /// The operand of an expression.
    fn atom(&mut self) {
        match self.cur() {
            k::INTEGER
            | k::FLOAT
            | k::STRING
            | k::RAW_STRING
            | k::CHAR
            | k::BOOLEAN
            | k::UNDERSCORE => self.bump(),
            k::IDENTIFIER => self.ident_atom(),
            k::CRATE | k::SELF_VALUE | k::SELF_TYPE | k::SUPER | k::COLON_COLON | k::LT => {
                self.path_expr()
            }
            k::L_PAREN => self.paren_expr(),
            k::L_BRACKET => self.array_expr(),
            k::PIPE | k::MOVE => {
                let cp = self.cp();
                self.closure(cp);
            }
            k::STATIC if matches!(self.nth(1), k::PIPE | k::MOVE) => {
                let cp = self.cp();
                self.bump();
                self.closure(cp);
            }
            k::LET => self.let_expr(),
            k::RETURN | k::BREAK | k::CONTINUE => self.jump(),
            k::DOT_DOT | k::DOT_DOT_EQ => {
                let cp = self.cp();
                self.bump();
                if self.starts_expr() {
                    climb(self, 1);
                }
                self.wrap(cp, k::RANGE_EXPR);
            }
            _ if self.starts_block_like() => self.block_like(),
            k::TILDE => {
                self.error("`~` cannot be used as a unary operator");
                self.p.bump_error();
                if self.starts_expr() {
                    self.unary();
                }
            }
            _ => {
                self.error("expected an expression");
                if !self.at_group_end()
                    && !self.at_eof()
                    && !self.at(k::COMMA)
                    && !self.at(k::FAT_ARROW)
                {
                    self.p.bump_error();
                }
            }
        }
    }

    fn ident_atom(&mut self) {
        let next = self.nth(1);
        if matches!(
            next,
            k::L_BRACE
                | k::MOVE
                | k::PIPE
                | k::UNSAFE
                | k::IDENTIFIER
                | k::INTEGER
                | k::FLOAT
                | k::STRING
                | k::L_PAREN
                | k::L_BRACKET
                | k::AMP
                | k::BOOLEAN
                | k::CHAR
        ) {
            match self.text() {
                "async" if matches!(next, k::L_BRACE | k::MOVE | k::PIPE | k::UNSAFE) => {
                    let cp = self.cp();
                    self.bump();
                    self.eat(k::MOVE);
                    if self.at(k::PIPE) {
                        return self.closure(cp);
                    }
                    self.eat(k::UNSAFE);
                    return self.block_from(cp);
                }
                "try" | "gen" if next == k::L_BRACE => {
                    let cp = self.cp();
                    self.bump();
                    return self.block_from(cp);
                }
                "yield" | "become" if next != k::PIPE => {
                    let cp = self.cp();
                    self.bump();
                    if self.starts_expr() {
                        self.expr();
                    }
                    return self.wrap(cp, k::YIELD_EXPR);
                }
                _ => {}
            }
        }
        self.path_expr();
    }

    /// A path, a macro call or a struct literal.
    fn path_expr(&mut self) {
        let cp = self.cp();
        self.path(Mode::Expr);
        if self.at(k::BANG) && self.nth_open(1) {
            self.bump();
            let brace = self.at(k::L_BRACE);
            if !brace && self.macro_args_are_exprs() {
                // (the arguments read as expressions: they are laid out as a call's or an array's)
                if self.at(k::L_PAREN) {
                    self.arg_list();
                } else {
                    self.array_expr();
                }
            } else {
                self.token_tree();
            }
            if brace {
                self.brace_macro_end = self.p.pos;
            }
            self.wrap(cp, k::MACRO_CALL);
        } else if self.at(k::L_BRACE) && !self.no_struct {
            self.struct_fields();
            self.wrap(cp, k::STRUCT_EXPR);
        }
    }

    /// Whether the tokens between the delimiters of the group at the cursor are a comma separated
    /// list of expressions (a `;` between two is the `[value; length]` form): a trial parse of
    /// them on a tree that is thrown away.
    fn macro_args_are_exprs(&self) -> bool {
        let (mut i, mut depth) = (self.p.pos, 0usize);
        loop {
            match self.p.kind_at(i) {
                k::L_PAREN | k::L_BRACKET | k::L_BRACE => depth += 1,
                k::R_PAREN | k::R_BRACKET | k::R_BRACE => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                k::EOF => return false,
                _ => {}
            }
            i += 1;
        }
        let (open, close) = (self.p.tok(self.p.pos), self.p.tok(i));
        let bracket = self.at(k::L_BRACKET);
        let sub = &self.p.src[open.end..close.start];
        let (tokens, errors) = lex(sub);
        if !errors.is_empty() {
            return false;
        }
        let mut q = P {
            p: parse::Parser::new(sub, (tokens, errors), k::TRIVIA_MASK, k::EOF),
            no_struct: false,
            pre: None,
            brace_macro_end: usize::MAX,
        };
        q.p.start(k::SOURCE_FILE);
        parse::comma_list(&mut q, k::EOF, |p| {
            p.expr_attrs();
            if bracket && p.eat(k::SEMI) {
                p.expr_attrs();
            }
        });
        q.at_eof() && q.p.errors.is_empty()
    }

    fn struct_fields(&mut self) {
        let saved = std::mem::replace(&mut self.no_struct, false);
        self.list(k::RECORD_EXPR_FIELD_LIST, k::R_BRACE, |p| {
            let cp = p.cp();
            p.attrs();
            if p.at(k::DOT_DOT) {
                p.bump();
                if p.starts_expr() {
                    p.expr();
                }
                return;
            }
            if matches!(p.cur(), k::IDENTIFIER | k::INTEGER) {
                p.bump();
                if p.eat(k::COLON) {
                    p.expr();
                }
                p.wrap(cp, k::RECORD_EXPR_FIELD);
            } else {
                p.error("expected a field name");
            }
        });
        self.no_struct = saved;
    }

    fn paren_expr(&mut self) {
        let saved = std::mem::replace(&mut self.no_struct, false);
        let cp = self.cp();
        let open = self.p.pos;
        self.bump();
        let list = parse::comma_list(self, k::R_PAREN, |p| p.expr_attrs());
        self.close(open, k::R_PAREN);
        self.no_struct = saved;
        self.wrap(
            cp,
            if list.is_paren() {
                k::PAREN_EXPR
            } else {
                k::TUPLE_EXPR
            },
        );
    }

    fn array_expr(&mut self) {
        let saved = std::mem::replace(&mut self.no_struct, false);
        self.start(k::ARRAY_EXPR);
        let open = self.p.pos;
        self.bump();
        parse::comma_list(self, k::R_BRACKET, |p| {
            p.expr_attrs();
            // `[value; length]`
            if p.eat(k::SEMI) {
                p.expr_attrs();
            }
        });
        self.close(open, k::R_BRACKET);
        self.finish();
        self.no_struct = saved;
    }

    /// `[move] |params| body`; `cp` is before the modifiers already built.
    fn closure(&mut self, cp: Checkpoint) {
        self.eat(k::MOVE);
        if self.at(k::PIPE) && self.touches(0) && self.nth(1) == k::PIPE {
            self.start(k::CLOSURE_PARAMS);
            self.bump();
            self.bump();
            self.finish();
        } else if self.at(k::PIPE) {
            self.start(k::CLOSURE_PARAMS);
            self.bump();
            parse::comma_list(self, k::PIPE, |p| {
                let pcp = p.cp();
                p.attrs();
                p.pat_single();
                if p.eat(k::COLON) {
                    p.ty_no_plus();
                }
                p.wrap(pcp, k::PARAM);
            });
            self.expect(k::PIPE, "`|` to end the closure parameters");
            self.finish();
        } else {
            self.error("expected `|`");
        }
        if self.at(k::ARROW) {
            self.ret_type();
            self.block();
        } else {
            self.expr();
        }
        self.wrap(cp, k::CLOSURE_EXPR);
    }

    fn let_expr(&mut self) {
        let cp = self.cp();
        self.bump();
        self.pat();
        if self.expect(k::ASSIGN, "`=`") {
            climb(self, 3);
        }
        self.wrap(cp, k::LET_EXPR);
    }

    /// `return`, `break` and `continue` with their label and value.
    fn jump(&mut self) {
        let cp = self.cp();
        let kind = match self.cur() {
            k::RETURN => k::RETURN_EXPR,
            k::BREAK => k::BREAK_EXPR,
            _ => k::CONTINUE_EXPR,
        };
        self.bump();
        if kind != k::RETURN_EXPR {
            self.eat(k::LIFETIME);
        }
        if kind != k::CONTINUE_EXPR && self.starts_expr() {
            self.expr();
        }
        self.wrap(cp, kind);
    }

    // Blocks and statements.

    /// Whether the expression starting here is block-like (a statement that needs no `;`).
    pub(super) fn starts_block_like(&self) -> bool {
        match self.cur() {
            k::IF | k::MATCH | k::WHILE | k::LOOP | k::FOR | k::L_BRACE => true,
            k::UNSAFE | k::CONST => self.nth(1) == k::L_BRACE,
            k::LIFETIME => self.nth(1) == k::COLON,
            k::IDENTIFIER => {
                matches!(self.text(), "async" | "try" | "gen")
                    && (self.nth(1) == k::L_BRACE
                        || (self.nth(1) == k::MOVE && self.nth(2) == k::L_BRACE))
            }
            _ => false,
        }
    }

    /// An `if`, `match`, loop or block, with the label and modifiers in front of it.
    fn block_like(&mut self) {
        if !self.enter() {
            return;
        }
        let cp = self.cp();
        if self.at(k::LIFETIME) {
            self.start(k::LABEL);
            self.bump();
            self.bump();
            self.finish();
        }
        match self.cur() {
            k::IF => self.if_expr(cp),
            k::MATCH => self.match_expr(cp),
            k::WHILE => {
                self.bump();
                self.cond();
                self.block();
                self.wrap(cp, k::WHILE_EXPR);
            }
            k::LOOP => {
                self.bump();
                self.block();
                self.wrap(cp, k::LOOP_EXPR);
            }
            k::FOR if self.nth(1) == k::LT => self.closure_for(cp),
            k::FOR => {
                self.bump();
                self.pat();
                self.expect(k::IN, "`in`");
                self.cond();
                self.block();
                self.wrap(cp, k::FOR_EXPR);
            }
            k::UNSAFE | k::CONST => {
                self.bump();
                self.block_from(cp);
            }
            k::IDENTIFIER => {
                self.bump();
                self.eat(k::MOVE);
                self.block_from(cp);
            }
            _ => self.block_from(cp),
        }
        self.leave();
    }

    /// `for<'a> |x| body`.
    fn closure_for(&mut self, cp: Checkpoint) {
        self.for_lifetimes();
        self.closure(cp);
    }

    fn if_expr(&mut self, cp: Checkpoint) {
        self.bump();
        self.cond();
        self.block();
        if self.eat(k::ELSE) {
            if self.at(k::IF) {
                let inner = self.cp();
                if self.enter() {
                    self.if_expr(inner);
                    self.leave();
                }
            } else {
                self.block();
            }
        }
        self.wrap(cp, k::IF_EXPR);
    }

    /// The head of an `if`, `while` or `for`: an expression where no struct literal starts.
    fn cond(&mut self) {
        let saved = std::mem::replace(&mut self.no_struct, true);
        self.expr();
        self.no_struct = saved;
    }

    fn match_expr(&mut self, cp: Checkpoint) {
        self.bump();
        self.cond();
        if self.at(k::L_BRACE) {
            let saved = std::mem::replace(&mut self.no_struct, false);
            self.start(k::MATCH_ARM_LIST);
            let open = self.p.pos;
            self.bump();
            self.inner_attrs();
            while !self.at_eof() && !self.at(k::R_BRACE) {
                let before = self.p.pos;
                self.match_arm();
                if self.p.pos == before {
                    if matches!(self.cur(), k::R_PAREN | k::R_BRACKET) || !self.at_group_end() {
                        self.p.stray_token("syntax-error");
                    } else {
                        break;
                    }
                }
            }
            self.close(open, k::R_BRACE);
            self.finish();
            self.no_struct = saved;
        } else {
            self.error("expected `{` after the scrutinee of `match`");
        }
        self.wrap(cp, k::MATCH_EXPR);
    }

    fn match_arm(&mut self) {
        let cp = self.cp();
        self.attrs();
        self.pat();
        if self.at(k::IF) {
            let g = self.cp();
            self.bump();
            self.expr();
            self.wrap(g, k::MATCH_GUARD);
        }
        if self.expect(k::FAT_ARROW, "`=>`") {
            let complete = self.stmt_expr();
            if !self.eat(k::COMMA) && !complete && !self.at(k::R_BRACE) {
                self.error("expected `,` after a match arm");
            }
        }
        self.wrap(cp, k::MATCH_ARM);
    }

    /// An expression in statement or arm position: a block-like one ends where it ends unless
    /// `.` or `?` goes on. `true` when it ended as a block-like one.
    pub(super) fn stmt_expr(&mut self) -> bool {
        if !self.starts_block_like() {
            self.expr();
            return self.brace_macro_end == self.p.pos;
        }
        let cp = self.cp();
        self.block_like();
        if !matches!(self.cur(), k::DOT | k::QUESTION) {
            return true;
        }
        self.postfix(cp);
        self.pre = Some(cp);
        self.expr_from(cp);
        self.pre = None;
        false
    }

    /// `{ statements }` at the current token.
    pub(super) fn block(&mut self) {
        let cp = self.cp();
        self.block_from(cp);
    }

    /// The block at the current `{`, wrapped from `cp` (modifiers and a label are in it).
    fn block_from(&mut self, cp: Checkpoint) {
        if !self.at(k::L_BRACE) {
            self.error("expected `{`");
            return self.wrap(cp, k::BLOCK);
        }
        if !self.enter() {
            return;
        }
        let saved = std::mem::replace(&mut self.no_struct, false);
        let open = self.p.pos;
        self.bump();
        self.inner_attrs();
        while !self.at_eof() && !self.at(k::R_BRACE) {
            let before = self.p.pos;
            self.stmt();
            if self.p.pos == before {
                self.p.stray_token("syntax-error");
            }
        }
        self.close(open, k::R_BRACE);
        self.no_struct = saved;
        self.wrap(cp, k::BLOCK);
        self.leave();
    }

    fn stmt(&mut self) {
        if self.at(k::SEMI) {
            return self.bump();
        }
        let (cp, start) = (self.cp(), self.p.pos);
        self.attrs();
        if self.starts_item() {
            self.item_rest(cp);
        } else if self.at(k::LET) {
            self.let_stmt(cp);
        } else {
            let complete = self.stmt_expr();
            if !self.eat(k::SEMI) && !complete && !self.at(k::R_BRACE) && !self.at_eof() {
                self.error("expected `;`");
            }
            if self.p.pos != start {
                self.wrap(cp, k::EXPR_STMT);
            }
        }
    }

    fn let_stmt(&mut self, cp: Checkpoint) {
        self.bump();
        self.pat();
        if self.eat(k::COLON) {
            self.ty();
        }
        if self.eat(k::ASSIGN) {
            self.expr();
            if self.at(k::ELSE) {
                self.start(k::LET_ELSE);
                self.bump();
                self.block();
                self.finish();
            }
        }
        if !self.eat(k::SEMI) {
            self.error("expected `;`");
        }
        self.wrap(cp, k::LET_STMT);
    }

    // Attributes and token trees.

    /// `#[...]` attributes (an inner `#![...]` too) in front of an item, statement or expression.
    pub(super) fn attrs(&mut self) {
        while self.at(k::POUND) && matches!(self.nth(1), k::L_BRACKET | k::BANG) {
            self.attr();
        }
    }

    /// The `#![...]` attributes at the start of a file or a body.
    pub(super) fn inner_attrs(&mut self) {
        while self.at(k::POUND) && self.nth(1) == k::BANG && self.nth(2) == k::L_BRACKET {
            self.attr();
        }
    }

    fn attr(&mut self) {
        self.start(k::ATTR);
        self.bump();
        self.eat(k::BANG);
        if self.at(k::L_BRACKET) {
            if self.meta_ahead() {
                self.meta_tree();
            } else {
                self.token_tree();
            }
        } else {
            self.error("expected `[` after `#`");
        }
        self.finish();
    }

    /// Does the `[..]` at the cursor hold one meta item (`name`, `name = literal`, `name(items)`)
    /// and no comment? Such an attribute is laid out as a list.
    fn meta_ahead(&self) -> bool {
        let mut n = 1;
        if !self.meta_scan(&mut n) || self.nth(n) != k::R_BRACKET {
            return false;
        }
        // (nothing but blanks stands between two tokens)
        (0..n).all(|j| {
            let (a, b) = (self.p.tok(self.p.pos + j), self.p.tok(self.p.pos + j + 1));
            self.p.src[a.end..b.start].trim().is_empty()
        })
    }

    fn meta_name(&self, n: usize) -> bool {
        self.nth_text(n)
            .starts_with(|c: char| c.is_alphabetic() || c == '_')
            && self.nth(n) != k::BOOLEAN
    }

    fn meta_literal(&self, n: usize) -> bool {
        matches!(
            self.nth(n),
            k::STRING | k::RAW_STRING | k::INTEGER | k::FLOAT | k::BOOLEAN | k::CHAR
        )
    }

    fn meta_scan(&self, n: &mut usize) -> bool {
        if !self.meta_name(*n) {
            return false;
        }
        *n += 1;
        while self.nth(*n) == k::COLON_COLON && self.meta_name(*n + 1) {
            *n += 2;
        }
        match self.nth(*n) {
            k::ASSIGN => {
                *n += 1;
                if !self.meta_literal(*n) {
                    return false;
                }
                *n += 1;
            }
            k::L_PAREN => {
                *n += 1;
                while self.nth(*n) != k::R_PAREN {
                    if self.meta_literal(*n) {
                        *n += 1;
                    } else if !self.meta_scan(n) {
                        return false;
                    }
                    match self.nth(*n) {
                        k::COMMA => *n += 1,
                        k::R_PAREN => {}
                        _ => return false,
                    }
                }
                *n += 1;
            }
            _ => {}
        }
        true
    }

    /// `[name(items)]`: the bracket group of an attribute whose meta item is parsed.
    fn meta_tree(&mut self) {
        self.start(k::TOKEN_TREE);
        let open = self.p.pos;
        self.bump();
        self.meta_item();
        self.close(open, k::R_BRACKET);
        self.finish();
    }

    fn meta_item(&mut self) {
        self.start(k::META_ITEM);
        self.bump();
        while self.at(k::COLON_COLON) {
            self.bump();
            self.bump();
        }
        if self.at(k::ASSIGN) {
            self.bump();
            self.bump();
        } else if self.at(k::L_PAREN) {
            self.list(k::META_LIST, k::R_PAREN, |p| {
                if p.meta_literal(0) {
                    p.bump();
                } else {
                    p.meta_item();
                }
            });
        }
        self.finish();
    }

    /// A delimited group of tokens: the tokens are its children, a nested group a `TokenTree`.
    pub(super) fn token_tree(&mut self) {
        if !self.enter() {
            return;
        }
        let close: SyntaxKind = match self.cur() {
            k::L_PAREN => k::R_PAREN,
            k::L_BRACKET => k::R_BRACKET,
            _ => k::R_BRACE,
        };
        self.start(k::TOKEN_TREE);
        let open = self.p.pos;
        self.bump();
        while !self.at_eof() && !self.at(close) {
            if self.at_open() {
                self.token_tree();
            } else if matches!(self.cur(), k::R_PAREN | k::R_BRACKET | k::R_BRACE) {
                break;
            } else {
                self.bump();
            }
        }
        self.close(open, close);
        self.finish();
        self.leave();
    }
}
