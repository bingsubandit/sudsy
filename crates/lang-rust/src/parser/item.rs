//! Items: functions, types, traits, impls, modules, uses, statics, constants, macros.
//!
//! concept: none (the productions of Rust on the parser kit of core_syntax::parse)

use super::P;
use super::ty::{Mode, is_segment};
use crate::generated::kind as k;
use core_syntax::{Checkpoint, SyntaxKind};

impl P<'_> {
    /// Items up to a `}` or the end of the file.
    pub(super) fn items(&mut self) {
        while !self.at_eof() && !self.at(k::R_BRACE) {
            let before = self.p.pos;
            let cp = self.cp();
            self.attrs();
            if self.at_eof() || self.at(k::R_BRACE) {
                self.error("expected an item after the attributes");
                break;
            }
            self.item_rest(cp);
            if self.p.pos == before {
                self.p.stray_token("syntax-error");
            }
        }
    }

    /// Whether an item (not an expression) starts at the current token.
    pub(super) fn starts_item(&self) -> bool {
        match self.cur() {
            k::PUB
            | k::FN
            | k::STRUCT
            | k::ENUM
            | k::TRAIT
            | k::IMPL
            | k::MOD
            | k::USE
            | k::TYPE
            | k::EXTERN => true,
            k::STATIC => !matches!(self.nth(1), k::PIPE | k::MOVE),
            k::UNSAFE => {
                matches!(self.nth(1), k::FN | k::IMPL | k::TRAIT | k::EXTERN | k::MOD)
                    || self.nth_word(1, "auto")
            }
            k::CONST => matches!(
                self.nth(1),
                k::FN | k::UNSAFE | k::EXTERN | k::IDENTIFIER | k::UNDERSCORE
            ),
            k::IDENTIFIER => match self.nth(1) {
                k::IDENTIFIER => {
                    matches!(self.text(), "union" | "macro")
                        || (self.text() == "default" && self.nth_word(1, "async"))
                }
                k::BANG => self.text() == "macro_rules",
                k::FN => matches!(self.text(), "async" | "default" | "safe"),
                k::TRAIT => self.text() == "auto",
                k::IMPL | k::CONST | k::TYPE => self.text() == "default",
                k::STATIC => self.text() == "safe",
                k::UNSAFE => {
                    matches!(self.text(), "async" | "default" | "safe") && self.nth(2) != k::L_BRACE
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// The item after its attributes (built from `cp`); `false` when none starts here.
    pub(super) fn item_rest(&mut self, cp: Checkpoint) -> bool {
        if self.at(k::PUB) {
            self.visibility();
        }
        self.item_modifiers();
        let kind = match self.cur() {
            k::FN => self.fn_item(),
            k::STRUCT => self.struct_item(k::STRUCT_ITEM),
            k::ENUM => self.enum_item(),
            k::TRAIT => self.trait_item(),
            k::IMPL => self.impl_item(),
            k::MOD => self.mod_item(),
            k::USE => self.use_item(),
            k::TYPE => self.type_alias(),
            k::STATIC => self.static_item(),
            k::CONST => self.const_item(),
            k::EXTERN => self.extern_crate(),
            k::L_BRACE => {
                self.assoc_items(k::EXTERN_ITEM_LIST);
                k::EXTERN_BLOCK
            }
            k::IDENTIFIER if self.at_word("union") && self.nth(1) == k::IDENTIFIER => {
                self.struct_item(k::UNION_ITEM)
            }
            k::IDENTIFIER if self.at_word("macro_rules") && self.nth(1) == k::BANG => {
                self.macro_rules()
            }
            k::IDENTIFIER if self.at_word("macro") && self.nth(1) == k::IDENTIFIER => {
                self.macro_def()
            }
            kind if is_segment(kind) || kind == k::COLON_COLON => self.macro_item(),
            _ => {
                self.error("expected an item");
                return false;
            }
        };
        self.wrap(cp, kind);
        true
    }

    /// `pub`, `pub(crate)`, `pub(in path)`.
    pub(super) fn visibility(&mut self) {
        self.start(k::VISIBILITY);
        self.bump();
        let scoped = self.at(k::L_PAREN)
            && ((matches!(self.nth(1), k::CRATE | k::SELF_VALUE | k::SUPER)
                && self.nth(2) == k::R_PAREN)
                || self.nth(1) == k::IN);
        if scoped {
            self.bump();
            if self.eat(k::IN) {
                self.path(Mode::Plain);
            } else {
                self.bump();
            }
            self.expect(k::R_PAREN, "`)`");
        }
        self.finish();
    }

    /// `default`, `const`, `async`, `unsafe`, `safe`, `auto` and `extern "abi"` in front of the
    /// keyword of an item.
    fn item_modifiers(&mut self) {
        loop {
            match self.cur() {
                k::UNSAFE
                    if matches!(
                        self.nth(1),
                        k::FN | k::IMPL | k::TRAIT | k::EXTERN | k::MOD | k::STATIC | k::IDENTIFIER
                    ) =>
                {
                    self.bump()
                }
                k::CONST
                    if matches!(self.nth(1), k::FN | k::UNSAFE | k::EXTERN)
                        || self.nth_word(1, "async") =>
                {
                    self.bump()
                }
                k::IDENTIFIER
                    if matches!(self.text(), "async" | "default" | "safe" | "auto")
                        && matches!(
                            self.nth(1),
                            k::FN
                                | k::UNSAFE
                                | k::IMPL
                                | k::TRAIT
                                | k::CONST
                                | k::TYPE
                                | k::STATIC
                                | k::IDENTIFIER
                                | k::EXTERN
                        ) =>
                {
                    self.bump()
                }
                k::EXTERN if self.nth(1) != k::CRATE => self.abi(),
                _ => break,
            }
        }
    }

    fn name(&mut self) {
        if self.at(k::IDENTIFIER) {
            self.bump();
        } else {
            self.error("expected a name");
        }
    }

    fn fn_item(&mut self) -> SyntaxKind {
        self.bump();
        self.name();
        if self.at(k::LT) {
            self.generic_params();
        }
        if self.at(k::L_PAREN) {
            self.list(k::PARAM_LIST, k::R_PAREN, |p| p.param());
        } else {
            self.error("expected `(` for the parameters");
        }
        if self.at(k::ARROW) {
            self.ret_type();
        }
        self.where_clause();
        if self.at(k::L_BRACE) {
            self.block();
        } else if !self.eat(k::SEMI) {
            self.error("expected `{` or `;`");
        }
        k::FN_ITEM
    }

    fn param(&mut self) {
        let cp = self.cp();
        self.attrs();
        let mut i = 0;
        if self.nth(i) == k::AMP {
            i += 1;
            if self.nth(i) == k::LIFETIME {
                i += 1;
            }
        }
        if self.nth(i) == k::MUT {
            i += 1;
        }
        if self.nth(i) == k::SELF_VALUE && self.nth(i + 1) != k::COLON_COLON {
            for _ in 0..=i {
                self.bump();
            }
            if self.eat(k::COLON) {
                self.ty();
            }
            return self.wrap(cp, k::SELF_PARAM);
        }
        if self.at(k::DOT_DOT_DOT) {
            self.bump();
            return self.wrap(cp, k::PARAM);
        }
        self.pat_single();
        if self.expect(k::COLON, "`:` and a type") {
            if self.at(k::DOT_DOT_DOT) {
                self.bump();
            } else {
                self.ty();
            }
        }
        self.wrap(cp, k::PARAM);
    }

    fn struct_item(&mut self, kind: SyntaxKind) -> SyntaxKind {
        self.bump();
        self.name();
        if self.at(k::LT) {
            self.generic_params();
        }
        self.where_clause();
        match self.cur() {
            k::L_BRACE => self.record_fields(),
            k::L_PAREN => {
                self.tuple_fields();
                self.where_clause();
                self.expect(k::SEMI, "`;`");
            }
            _ => {
                self.expect(k::SEMI, "`{`, `(` or `;`");
            }
        }
        kind
    }

    fn record_fields(&mut self) {
        self.list(k::RECORD_FIELD_LIST, k::R_BRACE, |p| {
            let cp = p.cp();
            p.attrs();
            if p.at(k::PUB) {
                p.visibility();
            }
            p.name();
            if p.expect(k::COLON, "`:`") {
                p.ty();
            }
            if p.eat(k::ASSIGN) {
                p.expr();
            }
            p.wrap(cp, k::RECORD_FIELD);
        });
    }

    fn tuple_fields(&mut self) {
        self.list(k::TUPLE_FIELD_LIST, k::R_PAREN, |p| {
            let cp = p.cp();
            p.attrs();
            if p.at(k::PUB) {
                p.visibility();
            }
            p.ty();
            p.wrap(cp, k::TUPLE_FIELD);
        });
    }

    fn enum_item(&mut self) -> SyntaxKind {
        self.bump();
        self.name();
        if self.at(k::LT) {
            self.generic_params();
        }
        self.where_clause();
        if self.at(k::L_BRACE) {
            self.list(k::VARIANT_LIST, k::R_BRACE, |p| {
                let cp = p.cp();
                p.attrs();
                if p.at(k::PUB) {
                    p.visibility();
                }
                p.name();
                match p.cur() {
                    k::L_BRACE => p.record_fields(),
                    k::L_PAREN => p.tuple_fields(),
                    _ => {}
                }
                if p.eat(k::ASSIGN) {
                    p.expr();
                }
                p.wrap(cp, k::VARIANT);
            });
        } else {
            self.error("expected `{` for the variants");
        }
        k::ENUM_ITEM
    }

    fn trait_item(&mut self) -> SyntaxKind {
        self.bump();
        self.name();
        if self.at(k::LT) {
            self.generic_params();
        }
        if self.eat(k::COLON) {
            self.bounds();
        }
        if self.at(k::ASSIGN) {
            self.bump();
            self.bounds();
            self.where_clause();
            self.expect(k::SEMI, "`;`");
            return k::TRAIT_ALIAS;
        }
        self.where_clause();
        self.assoc_items(k::ASSOC_ITEM_LIST);
        k::TRAIT_ITEM
    }

    fn impl_item(&mut self) -> SyntaxKind {
        self.bump();
        if self.at(k::LT) && self.generics_follow() {
            self.generic_params();
        }
        self.eat(k::CONST);
        self.eat(k::BANG);
        self.ty();
        if self.eat(k::FOR) {
            self.ty();
        }
        self.where_clause();
        self.assoc_items(k::ASSOC_ITEM_LIST);
        k::IMPL_ITEM
    }

    /// `impl<` starts generic parameters, not a qualified path.
    fn generics_follow(&self) -> bool {
        match self.nth(1) {
            k::GT | k::LIFETIME | k::CONST | k::POUND => true,
            k::IDENTIFIER => matches!(self.nth(2), k::COMMA | k::GT | k::COLON | k::ASSIGN),
            _ => false,
        }
    }

    /// `{ items }` of a trait, an impl or an extern block.
    fn assoc_items(&mut self, kind: SyntaxKind) {
        if !self.at(k::L_BRACE) {
            self.error("expected `{`");
            return;
        }
        self.body(kind);
    }

    /// A braced list of items (`{` inner attributes, items `}`) in a node of `kind`.
    fn body(&mut self, kind: SyntaxKind) {
        if !self.enter() {
            return;
        }
        self.start(kind);
        let open = self.p.pos;
        self.bump();
        self.inner_attrs();
        self.items();
        self.close(open, k::R_BRACE);
        self.finish();
        self.leave();
    }

    fn mod_item(&mut self) -> SyntaxKind {
        self.bump();
        self.name();
        if self.at(k::L_BRACE) {
            self.body(k::ITEM_LIST);
        } else if self.eat(k::SEMI) {
            return k::MOD_DECL;
        } else {
            self.error("expected `{` or `;`");
        }
        k::MOD_ITEM
    }

    fn use_item(&mut self) -> SyntaxKind {
        self.bump();
        self.use_tree();
        self.expect(k::SEMI, "`;`");
        k::USE_ITEM
    }

    fn use_tree(&mut self) {
        if !self.enter() {
            return;
        }
        self.start(k::USE_TREE);
        self.eat(k::COLON_COLON);
        loop {
            match self.cur() {
                k::L_BRACE => {
                    self.list(k::USE_TREE_LIST, k::R_BRACE, |p| p.use_tree());
                    break;
                }
                k::OPERATOR if self.at_op("*") => {
                    self.bump();
                    break;
                }
                kind if is_segment(kind) => {
                    self.bump();
                    if self.eat(k::COLON_COLON) {
                        continue;
                    }
                    if self.eat(k::AS) && !self.eat(k::UNDERSCORE) {
                        self.name();
                    }
                    break;
                }
                _ => {
                    self.error("expected a path in `use`");
                    break;
                }
            }
        }
        self.finish();
        self.leave();
    }

    fn extern_crate(&mut self) -> SyntaxKind {
        self.bump();
        if self.expect(k::CRATE, "`crate`") {
            if !self.eat(k::SELF_VALUE) {
                self.name();
            }
            if self.eat(k::AS) && !self.eat(k::UNDERSCORE) {
                self.name();
            }
        }
        self.expect(k::SEMI, "`;`");
        k::EXTERN_CRATE
    }

    fn type_alias(&mut self) -> SyntaxKind {
        self.bump();
        self.name();
        if self.at(k::LT) {
            self.generic_params();
        }
        if self.eat(k::COLON) {
            self.bounds();
        }
        self.where_clause();
        if self.eat(k::ASSIGN) {
            self.ty();
        }
        self.where_clause();
        self.expect(k::SEMI, "`;`");
        k::TYPE_ALIAS
    }

    fn static_item(&mut self) -> SyntaxKind {
        self.bump();
        self.eat(k::MUT);
        self.value_item();
        k::STATIC_ITEM
    }

    fn const_item(&mut self) -> SyntaxKind {
        self.bump();
        if !self.eat(k::UNDERSCORE) {
            self.name();
        }
        if self.at(k::LT) {
            self.generic_params();
        }
        self.value_item_rest();
        k::CONST_ITEM
    }

    /// The name, type and value of a static.
    fn value_item(&mut self) {
        self.name();
        self.value_item_rest();
    }

    fn value_item_rest(&mut self) {
        if self.eat(k::COLON) {
            self.ty();
        } else {
            self.error("expected `:` and a type");
        }
        if self.eat(k::ASSIGN) {
            self.expr();
        }
        self.where_clause();
        self.expect(k::SEMI, "`;`");
    }

    fn macro_rules(&mut self) -> SyntaxKind {
        self.bump();
        self.bump();
        self.name();
        if self.at_open() {
            let brace = self.at(k::L_BRACE);
            self.token_tree();
            if !self.eat(k::SEMI) && !brace {
                self.error("expected `;` after the macro");
            }
        } else {
            self.error("expected the body of the macro");
        }
        k::MACRO_RULES
    }

    fn macro_def(&mut self) -> SyntaxKind {
        self.bump();
        self.name();
        if self.at(k::L_PAREN) {
            self.token_tree();
        }
        if self.at(k::L_BRACE) {
            self.token_tree();
        } else {
            self.error("expected the body of the macro");
        }
        k::MACRO_DEF
    }

    /// `path! { ... }` or `path!(...);` in item position.
    fn macro_item(&mut self) -> SyntaxKind {
        self.path(Mode::Plain);
        if self.eat(k::BANG) {
            if self.at(k::IDENTIFIER) {
                self.bump();
            }
            if self.at_open() {
                let brace = self.at(k::L_BRACE);
                self.token_tree();
                if !self.eat(k::SEMI) && !brace {
                    self.error(
                        "macros that expand to items must be delimited with braces or followed by a semicolon",
                    );
                }
            } else {
                self.error("expected `(`, `[` or `{` after `!`");
            }
        } else {
            self.error("expected `!` or `::` after a name in item position");
        }
        k::MACRO_CALL
    }
}
