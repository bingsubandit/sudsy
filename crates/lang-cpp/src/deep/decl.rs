//! Declarations: a type and its declarators, functions with their parameters and bodies, classes,
//! enums, namespaces and templates. A line is a declaration when a type (a name path or builtin
//! words, with `*` `&` and `const`) is followed by a name and then by what can follow a declarator.
//!
//! concept: hand-written-parser-kit

use super::expr::is_builtin;
use super::{BODY, CLASS, Cx, ENUM, NONE, SCOPE};
use crate::generated::kind as k;
use core_syntax::{SyntaxKind, spans};

type Read = (usize, Option<SyntaxKind>);

/// Words in front of a declaration that are no part of its type.
const SPECIFIERS: &[&str] = &[
    "static",
    "inline",
    "constexpr",
    "consteval",
    "constinit",
    "extern",
    "virtual",
    "explicit",
    "friend",
    "typedef",
    "thread_local",
    "mutable",
    "register",
    "export",
    "_Noreturn",
    "restrict",
    "__inline",
    "__inline__",
    "__extension__",
    "_Thread_local",
];

/// Words that start an attribute whose arguments are a group.
const ATTRIBUTES: &[&str] = &[
    "alignas",
    "_Alignas",
    "__attribute__",
    "__declspec",
    "__asm__",
    "asm",
];

impl Cx<'_> {
    fn builtin(&self, i: usize, b: usize) -> bool {
        self.is(i, b, k::KEYWORD) && is_builtin(self.text(i))
    }

    /// A declaration, or none when the tokens are an expression.
    pub(super) fn declaration(&mut self, a: usize, b: usize, scope: u8) -> Option<Read> {
        let s = self.specifiers(a, b);
        if self.word(s, b, "template") {
            return Some(self.template(s, b, scope));
        }
        if (self.word(s, b, "namespace")
            || (self.word(s, b, "extern")
                && self.is(s + 1, b, k::STRING)
                && self.is(s + 2, b, k::LBRACE)))
            && let Some(r) = self.namespace(s, b)
        {
            return Some(r);
        }
        if (self.word(s, b, "class") || self.word(s, b, "struct") || self.word(s, b, "union"))
            && let Some(r) = self.class_specifier(s, b)
        {
            return Some(r);
        }
        if self.word(s, b, "enum")
            && let Some(r) = self.enum_specifier(s, b)
        {
            return Some(r);
        }
        if self.word(s, b, "using") {
            let end = self.simple_end(a, b);
            // (the operand of a `decltype` in an alias is an expression)
            for i in a..end {
                if self.type_operator(i, end) && self.open(i + 1, end, k::LPAR) {
                    self.operand_group(i + 1);
                }
            }
            return Some((
                end,
                (!self.has_block(a, end)).then_some(k::SIMPLE_DECLARATION),
            ));
        }
        if let Some((q, id)) = self.declarators_of(s, b) {
            // `type name (` in a declaration scope is a function.
            // (a macro body is a body, and `type name(params) {` in it is a function, never a variable)
            // (`void f(T &x);` in a body declares a function: no variable has the type `void`)
            let defines = scope == BODY
                && (self.is(self.skip(id), b, k::LBRACE)
                    || (self.word(s, b, "void") && q == s + 1));
            // (`DEFINE_PER_CPU(int, x) = {0};` declares a variable)
            let valued =
                self.is(self.skip(id), b, k::EQUAL) && self.is(self.skip(id) + 1, b, k::LBRACE);
            if (scope != BODY || defines)
                && !valued
                && self.open(id, b, k::LPAR)
                && self.params_like(id)
            {
                // (`RANGES_FUNC(count)(params)`: a macro call names the function)
                let (next, (lo, hi)) = (self.skip(id), self.inner(id));
                let named = hi == lo + 1 && self.open(next, b, k::LPAR) && self.params_like(next);
                return Some(self.function(if named { next } else { id }, b));
            }
            return Some(self.variables(q, b));
        }
        if scope != BODY {
            return self.constructor_like(s, b, scope);
        }
        None
    }

    /// The words in front of a type, and attributes: where the type starts.
    pub(super) fn specifiers(&mut self, a: usize, b: usize) -> usize {
        let mut p = a;
        loop {
            if p >= b {
                return p;
            }
            let t = self.c[p];
            match t.kind {
                k::KEYWORD | k::IDENT => {
                    let w = self.text(p);
                    if t.kind == k::KEYWORD
                        && SPECIFIERS.contains(&w)
                        && !(w == "extern"
                            && self.is(p + 1, b, k::STRING)
                            && self.is(p + 2, b, k::LBRACE))
                    {
                        // (`extern "C" void f()`: the linkage string goes with `extern`)
                        p += 1 + usize::from(w == "extern" && self.is(p + 1, b, k::STRING));
                    } else if (ATTRIBUTES.contains(&w)
                        || w == "template" // (`template(typename T)(requires C<T>)`: a macro)
                        || (t.kind == k::IDENT && w.starts_with("__")))
                        && self.open(p + 1, b, k::LPAR)
                    {
                        p = self.skip(p + 1);
                        while w == "template" && self.open(p, b, k::LPAR) {
                            p = self.skip(p);
                        }
                    } else if t.kind == k::IDENT
                        && ((crate::structure::macro_name(w)
                            && self.name_like(p + 1, b)
                            && !self.open(p + 2, b, k::LPAR)
                            && !self.word(p + 1, b, "operator"))
                            // (`noinline void f()`, `asmlinkage __visible int f()`: before a builtin type or `__attr`)
                            || self.builtin(p + 1, b)
                            // (`CPP_member constexpr auto f()`: a macro before a specifier)
                            || (self.is(p + 1, b, k::KEYWORD) && SPECIFIERS.contains(&self.text(p + 1)))
                            || (self.is(p + 1, b, k::IDENT)
                                && self.text(p + 1).starts_with("__")
                                && (self.is(p + 2, b, k::IDENT) || self.builtin(p + 2, b))))
                    {
                        p += 1;
                    } else {
                        return p;
                    }
                }
                k::LSQB if self.groups.is_open(p) => p = self.skip(p),
                _ => return p,
            }
        }
    }

    /// If the tokens from `a` are a type and the start of a declarator, where the declarator
    /// starts (after the type and the `*` `&` that belong to it).
    pub(super) fn declarators_of(&mut self, a: usize, b: usize) -> Option<(usize, usize)> {
        self.quiet = true;
        let probe = self.probe_declarators(a, b);
        self.quiet = false;
        // Once it is one, the names of its type are read again, this time with their nodes.
        probe.and_then(|_| self.probe_declarators(a, b))
    }

    /// [`Self::declarators_of`] where the token after the declarator's name satisfies `after` (its nodes are made only then).
    pub(super) fn declarators_before(
        &mut self,
        a: usize,
        b: usize,
        after: impl Fn(&Self, usize) -> bool,
    ) -> Option<(usize, usize)> {
        self.quiet = true;
        let probe = self.probe_declarators(a, b);
        self.quiet = false;
        probe
            .filter(|&(_, id)| after(self, id))
            .and_then(|_| self.probe_declarators(a, b))
    }

    fn probe_declarators(&mut self, a: usize, b: usize) -> Option<(usize, usize)> {
        let q = self.type_end(a, b)?;
        // (`auto [a, b]`: only `auto` takes a structured binding; `r[i] = x` is an expression)
        if self.open(q, b, k::LSQB) && !(a..q).any(|i| self.word(i, b, "auto")) {
            return None;
        }
        let id = self.declarator_id(q, b)?;
        let follows = id >= b
            || matches!(
                self.c[id].kind,
                k::SEMI | k::EQUAL | k::COMMA | k::LPAR | k::LBRACE | k::LSQB | k::COLON | k::RPAR
            )
            || self.word(id, b, "const")
            || self.word(id, b, "override")
            || self.word(id, b, "final")
            // (`void (*f)(void) __initdata = x;`: an attribute macro behind the declarator)
            || (self.open(q, b, k::LPAR) && self.is(id, b, k::IDENT) && self.text(id).starts_with("__"));
        follows.then_some((q, id))
    }

    /// The end of a type: `const`, builtin words or a name path with template arguments, then
    /// `*` `&` `&&` and `const`.
    fn type_end(&mut self, a: usize, b: usize) -> Option<usize> {
        let mut q = a;
        while self.word(q, b, "const")
            || self.word(q, b, "volatile")
            || self.word(q, b, "typename")
            || self.word(q, b, "struct")
            || self.word(q, b, "class")
            || self.word(q, b, "union")
            || self.word(q, b, "enum")
        {
            q += 1;
        }
        let mut builtin = false;
        while self.is(q, b, k::KEYWORD)
            && (is_builtin(self.text(q)) || matches!(self.text(q), "const" | "volatile"))
        {
            builtin |= is_builtin(self.text(q));
            q += 1;
        }
        if !builtin {
            if self.type_operator(q, b) && self.open(q + 1, b, k::LPAR) {
                q = self.operand_group(q + 1);
            } else if self.is(q, b, k::IDENT)
                && crate::structure::macro_name(self.text(q))
                && self.open(q + 1, b, k::LPAR)
                && (self.is(self.skip(q + 1), b, k::STAR) || self.is(self.skip(q + 1), b, k::AMP))
                && self.is(self.skip(q + 1) + 1, b, k::IDENT)
            {
                // (`STACK_OF(X) *sk = ...`: a type macro with arguments)
                q = self.skip(q + 1);
            } else {
                if !(self.is(q, b, k::IDENT) || self.is(q, b, k::COLON_COLON)) {
                    return None;
                }
                let e = self.name_end(q, b, true);
                if e == q {
                    return None;
                }
                q = e;
            }
        }
        loop {
            if self.is(q, b, k::STAR)
                || self.is(q, b, k::AMP)
                || self.is(q, b, k::AMP_AMP)
                || self.word(q, b, "const")
                || self.word(q, b, "volatile")
                || self.word(q, b, "restrict")
                || self.word(q, b, "__restrict")
            {
                q += 1;
            } else if self.is(q, b, k::IDENT)
                && self.text(q).starts_with("__")
                && ((q + 1 < b && matches!(self.c[q + 1].kind, k::IDENT | k::STAR | k::AMP))
                    || self.word(q + 1, b, "operator")
                    || (self.open(q + 1, b, k::LPAR) && self.is(self.inner(q + 1).0, b, k::STAR)))
            {
                // (`void __init name(`, `void __iomem *name(`, `void *__init name(`: an attribute macro behind the type)
                q += 1;
            } else if self.is(q, b, k::IDENT)
                && self.is(q + 1, b, k::IDENT)
                && self.text(q + 1).starts_with("__")
                && matches!(
                    self.c.get(q + 2).map(|t| t.kind),
                    Some(k::EQUAL | k::SEMI | k::COMMA | k::LSQB)
                )
            {
                // (`u64 size __initdata = 1;`: the name, then an attribute macro that declares nothing)
                q += 1;
            } else if self.is(q, b, k::IDENT)
                && self.is(q + 1, b, k::IDENT)
                && !self.word(q + 1, b, "operator")
                && (builtin || crate::structure::macro_name(self.text(q)))
            {
                // (`int SQLITE_API name(`, `void noinline name(`: a macro between a type and the name it declares)
                q += 1;
            } else {
                return Some(q);
            }
        }
    }

    /// The end of the name a declarator declares, or of `(*name)`, `[a, b]`.
    fn declarator_id(&mut self, q: usize, b: usize) -> Option<usize> {
        if self.open(q, b, k::LPAR) {
            let (lo, hi) = self.inner(q);
            if lo < hi && matches!(self.c[lo].kind, k::STAR | k::AMP | k::CARET) {
                let e = self.skip(q);
                if self.open(e, b, k::LPAR) || self.open(e, b, k::LSQB) {
                    return Some(self.skip(e));
                }
                return None;
            }
            // `int(name)(params)`: the name is in parentheses.
            if hi == lo + 1 && self.c[lo].kind == k::IDENT && self.open(self.skip(q), b, k::LPAR) {
                return Some(self.skip(q));
            }
            return None;
        }
        if self.open(q, b, k::LSQB) {
            return Some(self.skip(q));
        }
        if !(self.is(q, b, k::IDENT)
            || self.is(q, b, k::COLON_COLON)
            || self.is(q, b, k::TILDE)
            || self.word(q, b, "operator"))
        {
            return None;
        }
        let e = self.name_end(q, b, false);
        (e > q).then_some(e)
    }

    /// The declarators of a declaration of variables, `x = 1, *p, a[3], b{2}`.
    pub(super) fn declarators(&mut self, mut q: usize, b: usize) -> usize {
        loop {
            let first = q;
            // (`u8 a, __user *p`: an attribute macro in front of the marks)
            while self.is(q, b, k::IDENT)
                && self.text(q).starts_with("__")
                && (self.is(q + 1, b, k::STAR) || self.is(q + 1, b, k::AMP))
            {
                q += 1;
            }
            while self.is(q, b, k::STAR)
                || self.is(q, b, k::AMP)
                || self.is(q, b, k::AMP_AMP)
                || self.word(q, b, "const")
            {
                q += 1;
            }
            // `Ret (*f)(int* a)`: the group after a declarator group lists parameters.
            let fp = self.open(q, b, k::LPAR) && self.group_kind(q) == Some(k::DECLARATOR_GROUP);
            let after = if fp { self.skip(q) } else { q };
            if fp && self.open(after, b, k::LPAR) && self.closed(after) && !self.crosses_in(after) {
                self.retag(after, k::PARAMETER_LIST);
                self.parameters(after);
                q = self.skip(after);
            }
            // `int (*p)[3]`: the array bounds after the declarator group.
            if fp && self.open(after, b, k::LSQB) && self.closed(after) {
                q = after;
                while self.open(q, b, k::LSQB) && self.closed(q) {
                    self.args(q, k::ARGUMENTS);
                    q = self.skip(q);
                }
            }
            let e = if fp && q > after {
                q
            } else {
                self.expression(q, b)
            };
            q = if e > q {
                e
            } else {
                self.skip(q.min(b.saturating_sub(1))).max(q + 1)
            };
            // `Ret (*f)(int){nullptr}`: braces after the declarator.
            if self.open(q, b, k::LBRACE) && self.group_kind(q) != Some(k::BLOCK) {
                self.args(q, k::ARGUMENTS);
                q = self.skip(q);
            }
            if self.is(q, b, k::COLON) {
                q += 1;
                let e = self.expression(q, b);
                q = e.max(q);
            }
            // A declarator takes the comma after it, so the declarators follow one another.
            let comma = self.is(q, b, k::COMMA);
            if let Some((a, z)) = spans::list_item(first, q, comma) {
                self.emit(a, z, k::DECLARATOR);
            }
            if comma {
                q += 1;
                continue;
            }
            return q;
        }
    }

    fn variables(&mut self, q: usize, b: usize) -> Read {
        let end = self.simple_end(q, b);
        let semi = end > q && self.c[end - 1].kind == k::SEMI;
        let stop = if semi { end - 1 } else { end };
        self.declarators(q, stop);
        (
            end,
            (!self.has_block(q, stop)).then_some(k::SIMPLE_DECLARATION),
        )
    }

    /// A function whose parameter list is the group at `lp`: parameters, trailing specifiers,
    /// constructor initializers and the body or `;`.
    /// `decltype`, `typeof` and `__typeof__` stand for a type.
    pub(super) fn type_operator(&self, q: usize, b: usize) -> bool {
        self.word(q, b, "decltype") || self.word(q, b, "typeof") || self.word(q, b, "__typeof__")
    }

    /// The `( )` of a type operator at `lp` holds an expression (casts in it are read); the token after it.
    pub(super) fn operand_group(&mut self, lp: usize) -> usize {
        let (lo, hi) = self.inner(lp);
        self.list(lo, hi);
        self.skip(lp)
    }

    fn function(&mut self, lp: usize, b: usize) -> Read {
        if self.closed(lp) && !self.crosses_in(lp) {
            self.retag(lp, k::PARAMETER_LIST);
        } else {
            return (self.simple_end(lp, b), None);
        }
        self.parameters(lp);
        let mut q = self.skip(lp);
        loop {
            if self.word(q, b, "noexcept") || self.word(q, b, "throw") {
                let noexcept = self.word(q, b, "noexcept");
                q += 1;
                if noexcept && self.open(q, b, k::LPAR) {
                    q = self.operand_group(q);
                } else if self.open(q, b, k::LPAR) {
                    q = self.skip(q);
                }
            } else if self.word(q, b, "const")
                || self.word(q, b, "volatile")
                || self.word(q, b, "override")
                || self.word(q, b, "final")
                || self.is(q, b, k::AMP)
                || self.is(q, b, k::AMP_AMP)
            {
                q += 1;
            } else if self.is(q, b, k::LSQB) && self.groups.is_open(q) {
                q = self.skip(q);
            } else if self.is(q, b, k::IDENT)
                && (self.text(q).starts_with("__") || crate::structure::macro_name(self.text(q)))
                && (q + 1 >= b || self.open(q + 1, b, k::LPAR) || self.c[q + 1].kind != k::IDENT)
            {
                // (`void f(void) __acquires(lock)`: an attribute macro behind the parameters)
                q += 1;
                if self.open(q, b, k::LPAR) {
                    q = self.skip(q);
                }
            } else if self.is(q, b, k::ARROW) {
                q += 1;
                while q < b
                    && !matches!(self.c[q].kind, k::SEMI | k::EQUAL)
                    && !(self.c[q].kind == k::LBRACE && self.groups.is_open(q))
                {
                    q = if self.type_operator(q, b) && self.open(q + 1, b, k::LPAR) {
                        self.operand_group(q + 1)
                    } else {
                        self.skip(q)
                    };
                }
            } else if self.word(q, b, "requires") {
                q += 1;
                while q < b
                    && !matches!(self.c[q].kind, k::SEMI)
                    && !(self.c[q].kind == k::LBRACE && self.groups.is_open(q))
                {
                    q = self.skip(q);
                }
            } else {
                break;
            }
        }
        if self.is(q, b, k::EQUAL) {
            q = (q + 2).min(b);
        }
        if self.is(q, b, k::COLON) {
            q = self.initializers(q, b);
        }
        if self.is(q, b, k::LBRACE) && self.groups.is_open(q) {
            if self.closed(q) && self.group_kind(q) != Some(k::BLOCK) {
                self.retag(q, k::BLOCK);
            }
            self.own_block(q, BODY);
            q = self.skip(q);
        } else if self.is(q, b, k::SEMI) {
            q += 1;
        }
        (q, Some(k::FUNCTION_DECLARATION))
    }

    /// `: a(1), b{2}` before the body of a constructor.
    fn initializers(&mut self, colon: usize, b: usize) -> usize {
        let mut q = colon + 1;
        loop {
            let first = q;
            let e = self.name_end(q, b, false);
            if e == q {
                break;
            }
            q = e;
            if self.open(q, b, k::LPAR) || self.open(q, b, k::LBRACE) {
                self.args(q, k::ARGUMENTS);
                q = self.skip(q);
            }
            if self.is(q, b, k::ELLIPSIS) {
                q += 1;
            }
            // An initializer takes the comma after it, so the initializers follow one another.
            let comma = self.is(q, b, k::COMMA);
            if let Some((a, z)) = spans::list_item(first, q, comma) {
                self.emit(a, z, k::INITIALIZER);
            }
            if !comma {
                break;
            }
            q += 1;
        }
        self.emit(colon, q - 1, k::CONSTRUCTOR_INITIALIZERS);
        q
    }

    /// `Name(...)`, `~Name()`, `Name::Name(...)` without a return type: a constructor or a
    /// destructor when a body, initializers or `= default` follow (or in a class, a `;`).
    fn constructor_like(&mut self, s: usize, b: usize, scope: u8) -> Option<Read> {
        let e = self.declarator_id(s, b)?;
        if !self.open(e, b, k::LPAR) {
            return None;
        }
        let mut q = self.skip(e);
        while self.word(q, b, "noexcept")
            || self.word(q, b, "const")
            || self.word(q, b, "override")
            || self.word(q, b, "final")
            || self.is(q, b, k::AMP)
            || self.is(q, b, k::AMP_AMP)
        {
            q += 1;
            if self.open(q, b, k::LPAR) {
                q = self.skip(q);
            }
        }
        if !self.params_like(e) {
            return None;
        }
        // (`A(T x) -> A<T>;`: a deduction guide)
        let body = self.is(q, b, k::COLON)
            || self.is(q, b, k::LBRACE)
            // (`DEFINE_PER_CPU(int, x) = {0};` is a variable, not `= default`)
            || (self.is(q, b, k::EQUAL) && !self.is(q + 1, b, k::LBRACE))
            || self.is(q, b, k::ARROW);
        let tilde = self.is(s, b, k::TILDE);
        if body || tilde || (scope == CLASS && self.is(q, b, k::SEMI)) {
            return Some(self.function(e, b));
        }
        None
    }

    /// The group at `lp` can be a parameter list: empty, or every parameter starts with a name,
    /// a keyword, `::` or `...` and holds no literal before its default value.
    fn params_like(&self, lp: usize) -> bool {
        let (lo, hi) = self.inner(lp);
        let mut p = lo;
        while p < hi {
            // (`[[maybe_unused]] int a`: an attribute starts a parameter)
            while self.open(p, hi, k::LSQB) && self.is(p + 1, hi, k::LSQB) {
                p = self.skip(p);
            }
            if p >= hi
                || !matches!(
                    self.c[p].kind,
                    k::IDENT | k::KEYWORD | k::COLON_COLON | k::ELLIPSIS
                )
            {
                return false;
            }
            while p < hi && self.c[p].kind != k::COMMA && self.c[p].kind != k::EQUAL {
                if matches!(self.c[p].kind, k::NUMBER | k::STRING | k::CHAR) {
                    return false;
                }
                if self.c[p].kind == k::LESS
                    && let Some(e) = self.template_end(p, hi, false)
                {
                    p = e;
                } else {
                    p = self.skip(p);
                }
            }
            while p < hi && self.c[p].kind != k::COMMA {
                p = self.skip(p);
            }
            p += 1;
        }
        true
    }

    /// `(params)`: one `Parameter` node per parameter, default values read.
    pub(super) fn parameters(&mut self, lp: usize) {
        let (lo, hi) = self.inner(lp);
        let mut p = lo;
        while p < hi {
            let start = p;
            let mut q = p;
            let mut eq = NONE as usize;
            while q < hi && self.c[q].kind != k::COMMA {
                if self.c[q].kind == k::EQUAL && eq == NONE as usize {
                    eq = q;
                }
                if self.c[q].kind == k::LESS
                    && q > 0
                    && self.c[q - 1].kind == k::IDENT
                    && let Some(e) = self.template_end(q, hi, false)
                {
                    q = e;
                    continue;
                }
                q = self.skip(q);
            }
            if q > start {
                if eq != NONE as usize && eq > start {
                    // (an unnamed parameter `T<A> = v` has no name in front of the `=`)
                    let name = self.c[eq - 1].kind == k::IDENT;
                    self.expression(if name { eq - 1 } else { eq }, q);
                }
                self.emit(start, q - 1, k::PARAMETER);
            }
            p = q + 1;
        }
    }

    /// `template <...> declaration`.
    fn template(&mut self, t: usize, b: usize, scope: u8) -> Read {
        let mut q = t + 1;
        if self.is(q, b, k::LESS)
            && let Some(e) = self.template_end(q, b, true)
        {
            self.emit(q, e - 1, k::TEMPLATE_PARAMETERS);
            q = e;
        }
        let (end, kind) = self.statement(q, b, scope);
        if let Some(kind) = kind {
            self.emit(q, end.max(q + 1) - 1, kind);
        }
        (end.max(q), Some(k::TEMPLATE_DECLARATION))
    }

    /// `namespace a::b { }`, `extern "C" { }`; a namespace alias is a declaration.
    fn namespace(&mut self, s: usize, b: usize) -> Option<Read> {
        let mut q = s + 1;
        while q < b
            && !matches!(self.c[q].kind, k::SEMI | k::EQUAL)
            && !(self.c[q].kind == k::LBRACE)
        {
            q = self.skip(q);
        }
        if !(self.is(q, b, k::LBRACE) && self.groups.is_open(q)) {
            return None;
        }
        if self.closed(q) {
            self.retag(q, k::BLOCK);
        }
        self.own_block(q, SCOPE);
        let end = self.skip(q);
        let linkage = self.word(s, b, "extern");
        Some((
            end,
            Some(if linkage {
                k::LINKAGE_SPECIFICATION
            } else {
                k::NAMESPACE_DECLARATION
            }),
        ))
    }

    /// `class A : public B { }` with the declarators that may follow; none when no body follows.
    fn class_specifier(&mut self, s: usize, b: usize) -> Option<Read> {
        let (body, base) = self.type_body(s, b)?;
        if let Some(c) = base {
            self.emit(c, body - 1, k::BASE_CLAUSE);
        }
        self.own_block(body, CLASS);
        if self.closed(body) {
            self.retag(body, k::BLOCK);
        }
        let mut end = self.skip(body);
        if end < b && self.c[end].kind != k::SEMI {
            self.declarators(end, b);
        }
        end = self.simple_end(end.min(b), b).max(end);
        Some((end, Some(k::CLASS_SPECIFIER)))
    }

    fn enum_specifier(&mut self, s: usize, b: usize) -> Option<Read> {
        let (body, base) = self.type_body(s, b)?;
        if let Some(c) = base {
            self.emit(c, body - 1, k::BASE_CLAUSE);
        }
        self.own_block(body, ENUM);
        if self.closed(body) {
            self.retag(body, k::BLOCK);
        }
        let mut end = self.skip(body);
        if end < b && self.c[end].kind != k::SEMI {
            self.declarators(end, b);
        }
        end = self.simple_end(end.min(b), b).max(end);
        Some((end, Some(k::ENUM_SPECIFIER)))
    }

    /// The `{` of a class or enum that starts at `s`, and its base clause (`:`) if any.
    fn type_body(&mut self, s: usize, b: usize) -> Option<(usize, Option<usize>)> {
        let mut q = s + 1;
        let mut base = None;
        while q < b {
            match self.c[q].kind {
                k::LBRACE => {
                    return (self.groups.is_open(q)).then_some((q, base));
                }
                k::SEMI | k::EQUAL => return None,
                k::COLON if base.is_none() => base = Some(q),
                k::LPAR => {
                    let attr = q > 0 && matches!(self.c[q - 1].kind, k::KEYWORD | k::IDENT) && {
                        let w = self.text(q - 1);
                        ATTRIBUTES.contains(&w) || (w.starts_with("__") && w.ends_with("__"))
                    };
                    if !attr && base.is_none() {
                        return None;
                    }
                }
                _ => {}
            }
            q = self.skip(q);
        }
        None
    }
}
