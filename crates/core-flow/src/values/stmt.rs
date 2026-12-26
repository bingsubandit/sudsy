//! Statements: sequence, branches, loops run to a fixed point, switches, jumps and declarations.
//!
//! concept: value-flow-statements
//! what: Statement walk of the value-flow analysis: branches, loops to a fixed point, switches, jumps, declarations.
//! tools: cppcheck
//! reads: rule:uninitialized-read, rule:null-dereference, rule:unchecked-allocation

use super::state::{Fact, INIT, St, join};
use super::{Frame, Walker};
use core_syntax::{SyntaxElement, SyntaxNode};
use rowan::NodeOrToken;

/// A statement that starts with this keyword leaves the path (its target is a label, where the facts are given up).
const GOTO: &str = "goto";
/// The most runs of a loop body to reach its fixed point.
/// Literals that make a loop test always true.
const TRUE: [&str; 3] = ["1", "true", "True"];
/// Literals that make a loop test always false: a `do { } while (0)` body runs once.
const FALSE: [&str; 3] = ["0", "false", "False"];
const LOOP_RUNS: usize = 4;

impl Walker<'_> {
    fn nodes(&self, n: &SyntaxNode, label: &str) -> Vec<SyntaxNode> {
        self.g
            .slots(n, label)
            .filter_map(|e| e.into_node())
            .collect()
    }

    fn first_word(&self, n: &SyntaxNode) -> String {
        n.descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .find(|t| !self.g.is_trivia(t.kind()))
            .map(|t| t.text().to_string())
            .unwrap_or_default()
    }

    pub(super) fn stmt(&mut self, n: &SyntaxNode, st: &mut St) {
        self.steps += 1;
        if st.is_none() || self.steps > super::BUDGET {
            return;
        }
        let g = self.g;
        let has = |t: &str| g.has_tag(n.kind(), t);
        if has("block") {
            for c in n.children() {
                self.stmt(&c, st);
            }
        } else if has("expression-statement") {
            // `a = 1, b = 2;` has several expressions
            for e in n.children_with_tokens() {
                if !matches!(&e, NodeOrToken::Token(t) if g.is_trivia(t.kind()) || g.has_tag(t.kind(), "separator"))
                {
                    self.eval(&e, st);
                }
            }
        } else if has("function") || has("type-declaration") {
            // a nested function or type is analyzed on its own
        } else if has("declaration") {
            self.declaration(n, st);
        } else if has("return") {
            if let Some(v) = g.slot(n, "value") {
                self.eval(&v, st);
            }
            *st = None;
        } else if has("break") || has("continue") {
            self.jump(has("break"), st);
        } else if has("loop") {
            self.looping(n, st);
        } else if has("conditional") {
            self.branch(n, st);
        } else if has("switch") {
            self.switch(n, st);
        } else if has("goto-target") {
            // the paths that jump here are not followed: nothing is known after the label
            self.forget(st);
        } else if self.first_word(n) == GOTO {
            *st = None;
        } else if has("directive") {
            self.define_shadow(n, st);
        } else if has("empty-statement") {
        } else if self.spec.alternatives.iter().any(|a| a == g.name(n.kind())) {
            self.alternatives(n, st);
        } else if has("inert") && self.expand_use(n, st) {
        } else if has("inert") {
            // a macro statement may write or check any local it names (an assert): its arguments
            // are read as a call's are, then the locals it names become unknown
            if let Some(args) = n.children().find(|c| !g.is_trivia(c.kind())) {
                self.call_args(&args, st);
            }
            self.touch(n, st);
            if let Some(s) = st {
                s.iter_mut().for_each(|f| f.init = INIT);
            }
        } else if g.has_tag(n.kind(), "opaque")
            && n.children().any(|c| g.has_tag(c.kind(), "block"))
        {
            // a macro used as a statement with a body (`for_each_item(x, list) { ... }`): the body
            // runs zero or more times, so it is a loop with a fixed point like any other
            self.macro_loop(n, st);
        } else {
            self.touch(n, st);
        }
    }

    /// A macro statement with a body: the body runs zero or more times, the state that comes back
    /// from one run is the start of the next (a reset at the end of the body, `ps = s`, counts).
    fn macro_loop(&mut self, n: &SyntaxNode, st: &mut St) {
        let entry = st.clone();
        let mut head = entry.clone();
        self.quiet += 1;
        for _ in 0..LOOP_RUNS {
            let (back, _) = self.macro_run(n, head.clone());
            let merged = join(entry.clone(), back);
            if merged == head {
                break;
            }
            head = merged;
        }
        self.quiet -= 1;
        let (back, exit) = self.macro_run(n, head.clone());
        *st = join(head, join(back, exit));
    }

    /// One run of the body of a macro loop from `s`: the state that comes back and the state of its breaks.
    fn macro_run(&mut self, n: &SyntaxNode, mut s: St) -> (St, St) {
        let g = self.g;
        self.frames.push(Frame {
            is_loop: true,
            breaks: None,
            continues: None,
        });
        for c in n.children_with_tokens() {
            match c {
                NodeOrToken::Node(c) if g.has_tag(c.kind(), "block") => self.stmt(&c, &mut s),
                // the macro may assign its arguments (the cursor of an iterator)
                NodeOrToken::Node(c) => self.touch(&c, &mut s),
                NodeOrToken::Token(t) => {
                    if let Some(v) = self.var(&t) {
                        Self::set(&mut s, v, Fact::UNTRACKED);
                    }
                }
            }
        }
        let frame = self.frames.pop();
        match frame {
            Some(f) => (join(s, f.continues), f.breaks),
            None => (s, None),
        }
    }

    /// A conditional-compilation group: every branch is read from the state at its start (as a
    /// checker that reads each configuration does). After a group with a default branch the state is
    /// that branch's, as for a build that defines nothing; after one without, any branch or none.
    fn alternatives(&mut self, n: &SyntaxNode, st: &mut St) {
        let entry = st.clone();
        let mut ends = Vec::new();
        let mut default = false;
        for b in n
            .children()
            .filter(|b| !self.g.has_tag(b.kind(), "directive"))
        {
            let mut s = entry.clone();
            default = self.starts_with_else(&b);
            for c in b.children() {
                self.stmt(&c, &mut s);
            }
            if self.halts(&b) {
                s = None;
            }
            ends.push(s);
        }
        *st = if default {
            ends.pop().flatten()
        } else {
            ends.into_iter().fold(entry, join)
        };
    }

    /// `#define p ...` inside a function: `p` is a macro from here on, not the local of that name.
    fn define_shadow(&mut self, n: &SyntaxNode, st: &mut St) {
        let mut words = n
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| !self.g.is_trivia(t.kind()) && t.text() != "#");
        let defines = words
            .next()
            .is_some_and(|t| Self::in_list(&self.spec.define_words, t.text()));
        if let Some(v) = words.next().filter(|_| defines).and_then(|t| self.var(&t)) {
            Self::set(st, v, Fact::UNTRACKED);
        }
    }

    /// Does a directive of `branch` stop the build (`#error`): no path leaves the branch?
    fn halts(&self, branch: &SyntaxNode) -> bool {
        branch
            .children()
            .filter(|d| self.g.has_tag(d.kind(), "directive"))
            .any(|d| {
                d.descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| !self.g.is_trivia(t.kind()) && t.text() != "#")
                    .is_some_and(|t| Self::in_list(&self.spec.halt_words, t.text()))
            })
    }

    /// Does the first directive of `branch` start with an `else` word (`#else`)?
    fn starts_with_else(&self, branch: &SyntaxNode) -> bool {
        branch
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| !self.g.is_trivia(t.kind()) && t.text() != "#")
            .take(1)
            .any(|t| self.spec.else_words.iter().any(|w| w == t.text()))
    }

    fn forget(&mut self, st: &mut St) {
        if let Some(s) = st {
            s.iter_mut().for_each(|f| *f = Fact::UNTRACKED);
        }
    }

    fn jump(&mut self, is_break: bool, st: &mut St) {
        let state = st.take();
        let frame = self.frames.iter_mut().rev().find(|f| f.is_loop || is_break);
        if let Some(f) = frame {
            let slot = if is_break {
                &mut f.breaks
            } else {
                &mut f.continues
            };
            *slot = join(slot.take(), state);
        }
    }

    /// The expression of a condition node (the parentheses of `if (...)` left out).
    fn condition_expr(&self, c: &SyntaxNode) -> Option<SyntaxElement> {
        c.children_with_tokens().find(|e| match e {
            NodeOrToken::Node(n) => !self.g.is_trivia(n.kind()),
            NodeOrToken::Token(t) => {
                !self.g.is_trivia(t.kind())
                    && self.is_ident(t) | self.g.has_tag(t.kind(), "literal")
            }
        })
    }

    fn cond_of(&mut self, n: &SyntaxNode, st: St) -> (St, St) {
        if let Some(NodeOrToken::Node(c)) = self.g.slot(n, "condition")
            && c.children().any(|d| {
                self.g.has_tag(d.kind(), "declarator") || self.g.has_tag(d.kind(), "declaration")
            })
        {
            // `if (T x = f(args))`: the call may write its arguments
            let mut st = st;
            self.touch(&c, &mut st);
            return (st.clone(), st);
        }
        let expr = match self.g.slot(n, "condition") {
            Some(NodeOrToken::Node(c)) if self.g.has_tag(c.kind(), "opaque") => {
                self.condition_expr(&c)
            }
            other => other,
        };
        match expr {
            Some(e) => self.cond(&e, st),
            None => (st.clone(), st),
        }
    }

    fn branch(&mut self, n: &SyntaxNode, st: &mut St) {
        let (mut t, mut f) = self.cond_of(n, st.take());
        if let Some(then) = self.nodes(n, "then").first() {
            self.stmt(then, &mut t);
        }
        if let Some(other) = self.nodes(n, "else").first() {
            self.stmt(other, &mut f);
        }
        *st = join(t, f);
    }

    fn looping(&mut self, n: &SyntaxNode, st: &mut St) {
        let g = self.g;
        let body = self.nodes(n, "body").into_iter().next();
        let header = g.slot(n, "condition").and_then(|e| e.into_node());
        let post = body
            .as_ref()
            .zip(header.as_ref())
            .is_some_and(|(b, h)| b.text_range().start() < h.text_range().start());
        let (init, test, update) = match &header {
            Some(h) if !post && self.has_separator(h) => self.split_header(h),
            Some(h) => (
                Vec::new(),
                self.condition_expr(h).into_iter().collect(),
                Vec::new(),
            ),
            None => (Vec::new(), Vec::new(), Vec::new()),
        };
        if let Some(h) = &header
            && !post
        {
            self.header_part(h, &init, st);
        }
        if post && matches!(test.first(), Some(NodeOrToken::Token(t)) if FALSE.contains(&t.text()))
        {
            // the macro idiom: no fixed point, the body runs once from the state at the loop
            self.frames.push(Frame {
                is_loop: true,
                breaks: None,
                continues: None,
            });
            if let Some(b) = &body {
                self.stmt(b, st);
            }
            if let Some(f) = self.frames.pop() {
                *st = join(join(st.take(), f.continues), f.breaks);
            }
            return;
        }
        let entry = st.clone();
        let mut head = entry.clone();
        self.quiet += 1;
        for _ in 0..LOOP_RUNS {
            let (next, _) = self.run_body(body.as_ref(), &test, &update, head.clone(), post);
            let merged = join(entry.clone(), next);
            if merged == head {
                break;
            }
            head = merged;
        }
        self.quiet -= 1;
        let (back, exit) = self.run_body(body.as_ref(), &test, &update, head, post);
        let _ = back;
        *st = exit;
    }

    /// One run of a loop from the state `head` at its test: the state that comes back, and the state at its exit.
    fn run_body(
        &mut self,
        body: Option<&SyntaxNode>,
        test: &[SyntaxElement],
        update: &[SyntaxElement],
        head: St,
        post: bool,
    ) -> (St, St) {
        self.frames.push(Frame {
            is_loop: true,
            breaks: None,
            continues: None,
        });
        let run = |w: &mut Self, mut s: St| {
            if let Some(b) = body {
                w.stmt(b, &mut s);
            }
            s
        };
        let (mut back, mut exit);
        if post {
            let after = run(self, head);
            let frame_continue = self.frames.last_mut().and_then(|f| f.continues.take());
            let mut at_test = join(after, frame_continue);
            (back, exit) = self.test(test, at_test.take());
        } else {
            let (go, out) = self.test(test, head);
            exit = out;
            let after = run(self, go);
            let frame_continue = self.frames.last_mut().and_then(|f| f.continues.take());
            back = join(after, frame_continue);
            for u in update {
                self.eval(u, &mut back);
            }
        }
        let frame = self.frames.pop();
        if let Some(f) = frame {
            exit = join(exit, f.breaks);
        }
        (back, exit)
    }

    fn test(&mut self, test: &[SyntaxElement], mut st: St) -> (St, St) {
        // `a = f(), b < n`: the parts before the last comma only run
        let parts: Vec<&SyntaxElement> = test
            .iter()
            .filter(|e| !matches!(e, NodeOrToken::Token(t) if t.text() == ","))
            .collect();
        for e in parts.iter().take(parts.len().saturating_sub(1)) {
            self.eval(e, &mut st);
        }
        match parts.last().copied() {
            Some(NodeOrToken::Token(t)) if TRUE.contains(&t.text()) => (st, None),
            Some(e) => self.cond(e, st),
            // no test: the loop only ends by a jump
            None => (st, None),
        }
    }

    fn has_separator(&self, h: &SyntaxNode) -> bool {
        h.children_with_tokens()
            .any(|e| matches!(&e, NodeOrToken::Token(t) if t.text() == ";"))
    }

    /// The parts of `(init; test; update)`.
    fn split_header(
        &self,
        h: &SyntaxNode,
    ) -> (Vec<SyntaxElement>, Vec<SyntaxElement>, Vec<SyntaxElement>) {
        let mut parts: Vec<Vec<SyntaxElement>> = vec![Vec::new()];
        for e in h.children_with_tokens() {
            match &e {
                NodeOrToken::Token(t) if t.text() == ";" => parts.push(Vec::new()),
                NodeOrToken::Token(t)
                    if self.g.is_trivia(t.kind()) || matches!(t.text(), "(" | ")") => {}
                NodeOrToken::Node(n) if self.g.is_trivia(n.kind()) => {}
                _ => parts
                    .last_mut()
                    .map(|p| p.push(e.clone()))
                    .unwrap_or_default(),
            }
        }
        parts.resize(3, Vec::new());
        let mut it = parts.into_iter();
        let (a, b, c) = (
            it.next().unwrap_or_default(),
            it.next().unwrap_or_default(),
            it.next().unwrap_or_default(),
        );
        (a, b, c)
    }

    /// The init part of a `for` header: the declarators of a declaration (`int i = 0`) or expressions.
    fn header_part(&mut self, header: &SyntaxNode, parts: &[SyntaxElement], st: &mut St) {
        let declarators: Vec<SyntaxNode> = parts
            .iter()
            .filter_map(|e| e.as_node())
            .filter(|n| self.tag(n, "declarator"))
            .cloned()
            .collect();
        if declarators.is_empty() {
            for e in parts {
                self.eval(e, st);
            }
            return;
        }
        let tracked = self.tracked_type(header);
        for d in declarators {
            let ptr = self.ptr_before(&d);
            self.declarator(&d, tracked, ptr, st);
        }
    }

    fn switch(&mut self, n: &SyntaxNode, st: &mut St) {
        let g = self.g;
        let mut entry = st.take();
        if let Some(NodeOrToken::Node(c)) = g.slot(n, "subject")
            && let Some(e) = self.condition_expr(&c)
        {
            self.eval(&e, &mut entry);
        }
        self.frames.push(Frame {
            is_loop: false,
            breaks: None,
            continues: None,
        });
        let mut cur: St = None;
        let mut has_default = false;
        if let Some(block) = self.nodes(n, "cases").into_iter().next() {
            for c in block.children() {
                if g.has_tag(c.kind(), "case") {
                    has_default |= g.slot(&c, "test").is_none();
                    cur = join(cur, entry.clone());
                    for b in self.nodes(&c, "body") {
                        self.stmt(&b, &mut cur);
                    }
                } else {
                    self.stmt(&c, &mut cur);
                }
            }
        }
        let frame = self.frames.pop();
        let mut out = join(cur, frame.and_then(|f| f.breaks));
        if !has_default {
            out = join(out, entry);
        }
        *st = out;
    }

    /// Does the type written before the declarators of `n` name something the analysis follows (a
    /// plain value, a pointer or a struct, not a class with a constructor)?
    pub(super) fn tracked_type(&self, n: &SyntaxNode) -> bool {
        let g = self.g;
        let mut tracked = true;
        for c in n.children_with_tokens() {
            match &c {
                NodeOrToken::Node(d) if g.has_tag(d.kind(), "declarator") => break,
                NodeOrToken::Node(d) => tracked &= g.is_trivia(d.kind()),
                NodeOrToken::Token(t) if g.is_trivia(t.kind()) => {}
                NodeOrToken::Token(t) if g.has_tag(t.kind(), "keyword") => {
                    tracked &= !self.spec.skip_words.iter().any(|w| w == t.text());
                }
                NodeOrToken::Token(t) if self.is_ident(t) => {
                    tracked &= self.spec.known_types.iter().any(|w| w == t.text())
                        || self.after_tag_word(t);
                }
                _ => {}
            }
        }
        tracked
    }

    /// Is the declarator preceded by a `*` that belongs to it?
    pub(super) fn ptr_before(&self, d: &SyntaxNode) -> bool {
        let mut prev = d.prev_sibling_or_token();
        while let Some(p) = &prev {
            if !matches!(p, NodeOrToken::Token(t) if self.g.is_trivia(t.kind())) {
                break;
            }
            prev = p.prev_sibling_or_token();
        }
        matches!(prev, Some(NodeOrToken::Token(t)) if t.text() == "*")
    }

    fn declaration(&mut self, n: &SyntaxNode, st: &mut St) {
        let tracked = self.tracked_type(n);
        for d in self.nodes(n, "declarators") {
            let ptr = self.ptr_before(&d);
            self.declarator(&d, tracked, ptr, st);
        }
    }

    /// Is the identifier the tag of `struct tag` (the word before it is a keyword other than a plain type word)?
    pub(super) fn after_tag_word(&self, t: &core_syntax::SyntaxToken) -> bool {
        let mut prev = t.prev_token();
        while let Some(p) = &prev {
            if !self.g.is_trivia(p.kind()) {
                break;
            }
            prev = p.prev_token();
        }
        prev.is_some_and(|p| self.spec.tag_words.iter().any(|w| w == p.text()))
    }

    /// Does the group hold parameter declarations: an item that starts with a type word followed
    /// by a name, a `*` or a type word (`int i`, `void *p`), which no expression has?
    fn declares_names(&self, n: &SyntaxNode) -> bool {
        let g = self.g;
        let mut start = true;
        let mut type_word = false;
        for t in n.descendants_with_tokens().filter_map(|e| e.into_token()) {
            if g.is_trivia(t.kind()) {
                continue;
            }
            if type_word && (g.has_tag(t.kind(), "keyword") || t.text() == "*" || self.is_ident(&t))
            {
                return true;
            }
            type_word = start
                && g.has_tag(t.kind(), "keyword")
                && !Self::in_list(&self.spec.unevaluated, t.text())
                && !Self::in_list(&self.spec.tag_words, t.text());
            start = matches!(t.text(), "(" | ",");
        }
        false
    }

    fn declarator(&mut self, d: &SyntaxNode, tracked: bool, ptr: bool, st: &mut St) {
        let g = self.g;
        let mut name = None;
        let mut init: Option<SyntaxElement> = None;
        let mut star = ptr;
        let mut array = false;
        let mut other = false;
        for c in d.children_with_tokens() {
            match &c {
                NodeOrToken::Token(t) if t.text() == "*" => star = true,
                // the last name wins: words before it (`__user *p`) are annotations
                NodeOrToken::Token(t) if self.is_ident(t) => name = Some(t.clone()),
                NodeOrToken::Node(n) if g.has_tag(n.kind(), "assignment") => {
                    if let Some(NodeOrToken::Token(t)) = g.slot(n, "left") {
                        name = Some(t);
                    } else if let Some(NodeOrToken::Node(l)) = g.slot(n, "left") {
                        array |= g.has_tag(l.kind(), "index");
                        name = l
                            .descendants_with_tokens()
                            .filter_map(|e| e.into_token())
                            .find(|t| self.is_ident(t));
                    }
                    init = g.slot(n, "right");
                    other = true;
                }
                NodeOrToken::Node(n) if g.has_tag(n.kind(), "index") => {
                    array = true;
                    name = n
                        .descendants_with_tokens()
                        .filter_map(|e| e.into_token())
                        .find(|t| self.is_ident(t));
                }
                // a function pointer or prototype: its parameter names are not reads
                NodeOrToken::Node(n) if g.has_tag(n.kind(), "parameter-list") => other = true,
                NodeOrToken::Node(n) if !g.is_trivia(n.kind()) => {
                    // `T x(args)`, `T x{...}`: a constructor call gives it a value; the group of a
                    // prototype (`int h(int i, void *p)`) declares names and reads nothing
                    other = true;
                    if !self.declares_names(n) {
                        self.eval(&c, st);
                    }
                }
                _ => {}
            }
        }
        if let Some(i) = &init {
            match i {
                // `u64 *a = s.arr;`: a member of an array type decays to its address, no value is read
                NodeOrToken::Node(m) if star && !array && g.has_tag(m.kind(), "member-access") => {
                    self.touch(m, st)
                }
                _ => self.eval(i, st),
            }
        }
        let Some(name) = name else {
            return;
        };
        let text = name.text().to_string();
        if !tracked || array {
            self.names.remove(&text);
            return;
        }
        let var = *self.names.entry(text).or_insert_with(|| {
            self.ptr.push(false);
            self.ptr.len() - 1
        });
        self.ptr[var] = star;
        let fact = match &init {
            Some(i) => Fact {
                init: INIT,
                null: self.null_of(i, st),
            },
            None if other => Fact::UNTRACKED,
            None => Fact::DECLARED,
        };
        Self::set(st, var, fact);
    }
}
