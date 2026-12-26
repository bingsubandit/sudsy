//! Expressions: reads, writes, dereferences and the conditions that tell null from not null.
//!
//! concept: value-flow-expressions
//! what: Reads, writes, dereferences and null-test refinement of one expression for the value-flow walker.
//! tools: cppcheck
//! reads: rule:uninitialized-read, rule:null-dereference, rule:unchecked-allocation

use super::state::{ALLOC, Fact, INIT, NONNULL, NULL, St, UNINIT, join};
use super::{Kind, Walker};
use core_syntax::{SyntaxElement, SyntaxNode, SyntaxToken};
use rowan::NodeOrToken;

const ADDRESS_OF: &str = "&";
const DEREF: &str = "*";
const AND: [&str; 2] = ["&&", "and"];
const OR: [&str; 2] = ["||", "or"];
const NOT: [&str; 2] = ["!", "not"];
const EQUAL: [&str; 2] = ["==", "is"];
const NOT_EQUAL: [&str; 2] = ["!=", "is not"];

impl Walker<'_> {
    pub(super) fn tag(&self, n: &SyntaxNode, tag: &str) -> bool {
        self.g.has_tag(n.kind(), tag)
    }

    pub(super) fn is_ident(&self, t: &SyntaxToken) -> bool {
        self.g.has_tag(t.kind(), "identifier")
    }

    pub(super) fn var(&self, t: &SyntaxToken) -> Option<usize> {
        self.is_ident(t)
            .then(|| self.names.get(t.text()).copied())
            .flatten()
    }

    fn slot(&self, n: &SyntaxNode, label: &str) -> Option<SyntaxElement> {
        self.g.slot(n, label)
    }

    /// The text of a token, or of a node that is one name.
    pub(super) fn word(e: &SyntaxElement) -> String {
        match e {
            NodeOrToken::Token(t) => t.text().to_string(),
            NodeOrToken::Node(n) => n.text().to_string().trim().to_string(),
        }
    }

    fn operator(&self, n: &SyntaxNode) -> String {
        self.slot(n, "operator")
            .map(|e| Self::word(&e))
            .unwrap_or_default()
    }

    pub(super) fn in_list(list: &[String], name: &str) -> bool {
        list.iter().any(|n| n == name)
    }

    /// The last name of a callee (`std::malloc` is `malloc`).
    fn callee_name(e: &SyntaxElement) -> String {
        let text = Self::word(e);
        text.rsplit("::").next().unwrap_or(&text).to_string()
    }

    /// Strips parentheses.
    fn inner(&self, e: &SyntaxElement) -> SyntaxElement {
        match e {
            NodeOrToken::Node(n) if self.tag(n, "parenthesized") => self
                .slot(n, "expression")
                .map_or_else(|| e.clone(), |i| self.inner(&i)),
            _ => e.clone(),
        }
    }

    /// The tracked local an element names.
    fn var_elem(&self, e: &SyntaxElement) -> Option<(usize, SyntaxToken)> {
        match self.inner(e) {
            NodeOrToken::Token(t) => self.var(&t).map(|v| (v, t)),
            NodeOrToken::Node(_) => None,
        }
    }

    pub(super) fn read(&mut self, var: usize, t: &SyntaxToken, st: &St) {
        if Self::fact(st, var).init == UNINIT {
            self.report(Kind::Uninitialized, t.text_range(), t.text());
        }
    }

    fn deref(&mut self, var: usize, t: &SyntaxToken, st: &St) {
        if !self.ptr[var] {
            return;
        }
        let null = Self::fact(st, var).null;
        if null & ALLOC != 0 {
            self.report(Kind::UncheckedAllocation, t.text_range(), t.text());
        } else if null == NULL {
            self.report(Kind::NullDereference, t.text_range(), t.text());
        }
    }

    /// Something not followed may have written the local: it is initialized, nothing is known of it.
    fn unknown(st: &mut St, var: usize) {
        Self::set(st, var, Fact::UNTRACKED);
    }

    /// Every tracked local that `n` names becomes unknown (text the parser did not understand).
    pub(super) fn touch(&mut self, n: &SyntaxNode, st: &mut St) {
        for t in n.descendants_with_tokens().filter_map(|e| e.into_token()) {
            if let Some(v) = self.var(&t) {
                Self::unknown(st, v);
            }
        }
    }

    pub(super) fn eval(&mut self, e: &SyntaxElement, st: &mut St) {
        self.steps += 1;
        if st.is_none() || self.steps > super::BUDGET {
            return;
        }
        match e {
            NodeOrToken::Token(t) => {
                if let Some(v) = self.var(t) {
                    self.read(v, t, st);
                }
            }
            NodeOrToken::Node(n) => self.eval_node(n, st),
        }
    }

    /// Elements the parser left flat (an initializer list, a cast, a macro's arguments): a name after `.`
    /// or `->` is a field, after `&` it may be written, after `struct` it is a tag, and the group after
    /// an operator that does not evaluate its operand is skipped.
    fn eval_children(&mut self, n: &SyntaxNode, st: &mut St) {
        let mut prev = String::new();
        let mut skip_group = false;
        for c in n.children_with_tokens() {
            match &c {
                NodeOrToken::Token(t) if self.g.is_trivia(t.kind()) => continue,
                NodeOrToken::Node(d) if self.g.is_trivia(d.kind()) => continue,
                NodeOrToken::Token(t) => {
                    if let Some(v) = self.var(t) {
                        match prev.as_str() {
                            "." | "->" => {}
                            "&" => Self::unknown(st, v),
                            _ if self.after_tag_word(t) => {}
                            _ => self.read(v, t, st),
                        }
                    }
                    skip_group = Self::in_list(&self.spec.unevaluated, t.text());
                    prev = t.text().to_string();
                }
                NodeOrToken::Node(d) => {
                    if !skip_group
                        && !(d.text().to_string().starts_with('[')
                            && !self.tag(d, "index")
                            && !self.tag(d, "function"))
                    {
                        self.eval(&c, st);
                    }
                    skip_group = false;
                    prev.clear();
                }
            }
        }
    }

    fn eval_node(&mut self, n: &SyntaxNode, st: &mut St) {
        let g = self.g;
        let has = |t: &str| g.has_tag(n.kind(), t);
        if has("parenthesized") {
            if let Some(e) = self.slot(n, "expression") {
                self.eval(&e, st);
            }
        } else if has("assignment") {
            self.assign(n, st);
        } else if has("unary") {
            self.unary(n, st);
        } else if has("binary") {
            let op = self.operator(n);
            let (l, r) = (self.slot(n, "left"), self.slot(n, "right"));
            if let Some(l) = &l {
                self.eval(l, st);
            }
            // `stream >> value` writes the value
            if op == ">>"
                && let Some((v, _)) = r.as_ref().and_then(|r| self.var_elem(r))
            {
                return Self::unknown(st, v);
            }
            if let Some(r) = &r {
                if Self::in_list_str(&AND, &op) || Self::in_list_str(&OR, &op) {
                    let mut skipped = st.clone();
                    self.eval(r, &mut skipped);
                    *st = join(st.take(), skipped);
                } else {
                    self.eval(r, st);
                }
            }
        } else if has("conditional") {
            let Some(c) = self.slot(n, "condition") else {
                return self.eval_children(n, st);
            };
            let (mut t, mut f) = self.cond(&c, st.take());
            for (label, s) in [("then", &mut t), ("else", &mut f)] {
                if let Some(e) = self.slot(n, label) {
                    self.eval(&e, s);
                }
            }
            *st = join(t, f);
        } else if has("call") {
            self.call(n, st);
        } else if has("member-access") || has("index") {
            self.access(n, st);
        } else if has("function") {
            self.touch(n, st);
        } else if has("block") {
            // a statement expression (`({ T x; ...; x; })`): its declarations come first
            self.stmt(n, st);
        } else {
            self.eval_children(n, st);
        }
    }

    fn in_list_str(list: &[&str], text: &str) -> bool {
        list.contains(&text)
    }

    fn unary(&mut self, n: &SyntaxNode, st: &mut St) {
        let op = self.operator(n);
        let Some(operand) = self.slot(n, "operand") else {
            return self.eval_children(n, st);
        };
        if Self::in_list(&self.spec.unevaluated, &op) {
            return;
        }
        if op == ADDRESS_OF {
            self.address_of(&operand, st);
        } else if op == DEREF {
            match self.var_elem(&operand) {
                Some((v, t)) => {
                    self.read(v, &t, st);
                    self.deref(v, &t, st);
                }
                None => self.eval(&operand, st),
            }
        } else {
            self.eval(&operand, st);
        }
    }

    /// `&x`, `&x.f`, `&x[i]`: the local may be written through the address.
    fn address_of(&mut self, operand: &SyntaxElement, st: &mut St) {
        if let Some((v, _)) = self.var_elem(operand) {
            return Self::unknown(st, v);
        }
        let inner = self.inner(operand);
        if let NodeOrToken::Node(n) = &inner
            && (self.tag(n, "member-access") || self.tag(n, "index"))
            && let Some(base) = self.slot(n, "object")
        {
            if self.tag(n, "index")
                && let Some(args) = self.slot(n, "arguments")
            {
                self.eval(&args, st);
            }
            return self.address_of(&base, st);
        }
        self.eval(&inner, st);
    }

    fn access(&mut self, n: &SyntaxNode, st: &mut St) {
        if let Some(object) = self.slot(n, "object") {
            match self.var_elem(&object) {
                Some((v, t)) => {
                    self.read(v, &t, st);
                    self.deref(v, &t, st);
                }
                None => self.eval(&object, st),
            }
        }
        if self.tag(n, "index")
            && let Some(args) = self.slot(n, "arguments")
        {
            self.eval(&args, st);
        }
    }

    /// The local at the root of `a.b.c`.
    fn struct_base(&self, n: &SyntaxNode) -> Option<(usize, SyntaxToken)> {
        match self.slot(n, "object")? {
            NodeOrToken::Node(o) if self.tag(&o, "member-access") => self.struct_base(&o),
            o => self.var_elem(&o),
        }
    }

    /// Is the previous element (trivia left out) a string literal?
    fn after_string(&self, n: &SyntaxNode) -> bool {
        let mut prev = n.prev_sibling_or_token();
        while let Some(NodeOrToken::Token(t)) = &prev {
            if !self.g.is_trivia(t.kind()) {
                return self.g.has_tag(t.kind(), "string");
            }
            prev = t.prev_sibling_or_token();
        }
        false
    }

    /// `__common_field`, `READ_BCR`: names that are macros by their spelling.
    fn is_macro_name(name: &str) -> bool {
        name.starts_with("__") || (!name.is_empty() && !name.chars().any(|c| c.is_lowercase()))
    }

    fn call(&mut self, n: &SyntaxNode, st: &mut St) {
        if self.expand_use(n, st) {
            return;
        }
        let callee = self.slot(n, "callee");
        if let Some(c) = &callee
            && Self::in_list(&self.spec.unevaluated, &Self::callee_name(c))
        {
            return;
        }
        if let Some(c) = &callee
            && Self::is_macro_name(&Self::callee_name(c))
        {
            // a macro may assign any local it expands to
            if let Some(s) = st {
                s.iter_mut().for_each(|f| f.init = INIT);
            }
        }
        if let Some(NodeOrToken::Node(c)) = &callee
            && (self.tag(c, "member-access") || self.tag(c, "index") || self.tag(c, "call"))
        {
            self.eval_node(c, st);
        }
        if let Some(NodeOrToken::Node(args)) = self.slot(n, "arguments") {
            self.call_args(&args, st);
        }
        if let Some(c) = &callee
            && Self::in_list(&self.spec.noreturn, &Self::callee_name(c))
        {
            *st = None;
        }
    }

    /// The arguments of a call or of a macro used as a statement.
    pub(super) fn call_args(&mut self, args: &SyntaxNode, st: &mut St) {
        {
            for a in args.children_with_tokens() {
                // a plain name passed on is not read by the call as far as the analysis can tell; the call
                // (a macro, a reference parameter, an asm operand) may write it
                if let NodeOrToken::Token(t) = &a
                    && self.is_ident(t)
                {
                    if let Some(v) = self.var(t) {
                        Self::unknown(st, v);
                    }
                    continue;
                }
                // `[name]`: the symbolic name of an asm operand
                if let NodeOrToken::Node(m) = &a
                    && !self.tag(m, "index")
                    && !self.tag(m, "function")
                    && m.text().to_string().starts_with('[')
                {
                    continue;
                }
                // `"=r" (x)`: the operand of an asm statement is written
                if let NodeOrToken::Node(m) = &a
                    && self.tag(m, "parenthesized")
                    && self.after_string(m)
                {
                    self.touch(m, st);
                    continue;
                }
                // `f(s.field)` may fill the field of a struct value
                if let NodeOrToken::Node(m) = &a
                    && self.tag(m, "member-access")
                    && let Some((v, _)) = self.struct_base(m)
                    && !self.ptr[v]
                {
                    Self::unknown(st, v);
                    continue;
                }
                self.eval(&a, st);
            }
        }
    }

    /// What is known of the null state of the value of `e`.
    pub(super) fn null_of(&self, e: &SyntaxElement, st: &St) -> u8 {
        match self.inner(e) {
            NodeOrToken::Token(t) => {
                if Self::in_list(&self.spec.null_names, t.text()) {
                    NULL
                } else {
                    self.var(&t).map_or(0, |v| Self::fact(st, v).null)
                }
            }
            NodeOrToken::Node(n) if self.tag(&n, "call") => self
                .slot(&n, "callee")
                .filter(|c| Self::in_list(&self.spec.allocators, &Self::callee_name(c)))
                .map_or(0, |_| ALLOC),
            NodeOrToken::Node(n) if self.tag(&n, "unary") && self.operator(&n) == ADDRESS_OF => {
                NONNULL
            }
            // `(type *) value`: the last part is the value
            NodeOrToken::Node(n) if self.tag(&n, "opaque") => n
                .children_with_tokens()
                .filter(|c| match c {
                    NodeOrToken::Token(t) => !self.g.is_trivia(t.kind()),
                    NodeOrToken::Node(n) => !self.g.is_trivia(n.kind()),
                })
                .last()
                .filter(|last| !matches!(last, NodeOrToken::Token(t) if t.text() == ")"))
                .map_or(0, |last| self.null_of(&last, st)),
            NodeOrToken::Node(_) => 0,
        }
    }

    fn assign(&mut self, n: &SyntaxNode, st: &mut St) {
        let (left, right) = (self.slot(n, "left"), self.slot(n, "right"));
        let plain = self.operator(n) == "=";
        if let Some(r) = &right {
            self.eval(r, st);
        }
        let Some(l) = left else {
            return;
        };
        let null = match (&right, plain) {
            (Some(r), true) => self.null_of(r, st),
            _ => 0,
        };
        self.store(&l, plain, null, st);
    }

    /// The write of `left`: a plain assignment replaces what is known; the part of a compound one is read first.
    pub(super) fn store(&mut self, left: &SyntaxElement, plain: bool, null: u8, st: &mut St) {
        if let Some((v, t)) = self.var_elem(left) {
            if !plain {
                self.read(v, &t, st);
            }
            let init = if plain { INIT } else { Self::fact(st, v).init };
            return Self::set(st, v, Fact { init, null });
        }
        let inner = self.inner(left);
        match &inner {
            NodeOrToken::Node(n) if self.tag(n, "member-access") || self.tag(n, "index") => {
                let Some(base) = self.slot(n, "object") else {
                    return;
                };
                match self.var_elem(&base) {
                    // `p->f = v` reads and dereferences `p`; `s.f = v` gives the struct a value
                    Some((v, t)) if self.ptr[v] => {
                        self.read(v, &t, st);
                        self.deref(v, &t, st);
                    }
                    Some((v, _)) => {
                        let null = Self::fact(st, v).null;
                        Self::set(st, v, Fact { init: INIT, null });
                    }
                    None => self.store(&base, true, 0, st),
                }
                if self.tag(n, "index")
                    && let Some(args) = self.slot(n, "arguments")
                {
                    self.eval(&args, st);
                }
            }
            NodeOrToken::Node(n) if self.tag(n, "unary") && self.operator(n) == DEREF => {
                self.eval_node(n, st);
            }
            _ => self.eval(&inner, st),
        }
    }

    /// The states after `e` where it is true and where it is false.
    pub(super) fn cond(&mut self, e: &SyntaxElement, mut st: St) -> (St, St) {
        if st.is_none() {
            return (None, None);
        }
        let inner = self.inner(e);
        match &inner {
            NodeOrToken::Token(t) => {
                if let Some(v) = self.var(t) {
                    self.read(v, t, &st);
                    return self.split(v, st, NONNULL, NULL);
                }
            }
            NodeOrToken::Node(n)
                if self.tag(n, "unary") && Self::in_list_str(&NOT, &self.operator(n)) =>
            {
                if let Some(o) = self.slot(n, "operand") {
                    let (t, f) = self.cond(&o, st);
                    return (f, t);
                }
            }
            NodeOrToken::Node(n) if self.tag(n, "binary") => {
                let op = self.operator(n);
                let (l, r) = (self.slot(n, "left"), self.slot(n, "right"));
                if let (Some(l), Some(r)) = (l, r) {
                    if Self::in_list_str(&AND, &op) {
                        let (t1, f1) = self.cond(&l, st);
                        let (t2, f2) = self.cond(&r, t1);
                        return (t2, join(f1, f2));
                    }
                    if Self::in_list_str(&OR, &op) {
                        let (t1, f1) = self.cond(&l, st);
                        let (t2, f2) = self.cond(&r, f1);
                        return (join(t1, t2), f2);
                    }
                    let eq = Self::in_list_str(&EQUAL, &op);
                    if eq || Self::in_list_str(&NOT_EQUAL, &op) {
                        // a name against null, in either order
                        let (name, other) = if self.is_null(&r) { (&l, &r) } else { (&r, &l) };
                        if self.is_null(other) {
                            self.eval(name, &mut st);
                            if let Some(v) = self.checked_var(name) {
                                return if eq {
                                    self.split(v, st, NULL, NONNULL)
                                } else {
                                    self.split(v, st, NONNULL, NULL)
                                };
                            }
                            return (st.clone(), st);
                        }
                    }
                }
            }
            NodeOrToken::Node(n) if self.tag(n, "assignment") => {
                self.assign(n, &mut st);
                if let Some(v) = self.slot(n, "left").and_then(|l| self.checked_var(&l)) {
                    return self.split(v, st, NONNULL, NULL);
                }
                return (st.clone(), st);
            }
            _ => {}
        }
        self.eval(&inner, &mut st);
        (st.clone(), st)
    }

    fn is_null(&self, e: &SyntaxElement) -> bool {
        matches!(self.inner(e), NodeOrToken::Token(t) if Self::in_list(&self.spec.null_names, t.text()))
    }

    /// The pointer a condition tests: a name, or the target of an assignment inside parentheses.
    fn checked_var(&self, e: &SyntaxElement) -> Option<usize> {
        match self.inner(e) {
            NodeOrToken::Node(n) if self.tag(&n, "assignment") => {
                self.slot(&n, "left").and_then(|l| self.checked_var(&l))
            }
            other => self
                .var_elem(&other)
                .map(|(v, _)| v)
                .filter(|&v| self.ptr[v]),
        }
    }

    /// `st` twice, with the pointer `var` having the null state `yes` in the first and `no` in the second.
    fn split(&self, var: usize, st: St, yes: u8, no: u8) -> (St, St) {
        if !self.ptr[var] {
            return (st.clone(), st);
        }
        let known = Self::fact(&st, var).null;
        // a branch that needs a value the pointer cannot have on this path is not taken
        let with = |null: u8| {
            let possible = if null == NULL {
                NULL | ALLOC
            } else {
                NONNULL | ALLOC
            };
            if known != 0 && known & possible == 0 {
                return None;
            }
            let mut s = st.clone();
            let init = Self::fact(&s, var).init;
            Self::set(&mut s, var, Fact { init, null });
            Some(s)
        };
        (with(yes).flatten(), with(no).flatten())
    }
}
