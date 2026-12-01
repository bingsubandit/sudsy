//! Statements: sequence, branches, loops run to a fixed point, switches, jumps and declarations.

use super::state::{Fact, INIT, St, join};
use super::{Frame, Walker};
use core_syntax::{SyntaxElement, SyntaxNode};
use rowan::NodeOrToken;

/// A statement that starts with this keyword leaves the path (its target is a label, where the facts are given up).
const GOTO: &str = "goto";
/// The most runs of a loop body to reach its fixed point.
/// Literals that make a loop test always true.
const TRUE: [&str; 3] = ["1", "true", "True"];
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
            if let Some(e) = g.slot(n, "expression") {
                self.eval(&e, st);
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
        } else if has("inert") || has("empty-statement") {
        } else if g.has_tag(n.kind(), "opaque") && n.children().any(|c| g.has_tag(c.kind(), "block")) {
            // a macro used as a statement with a body (`for_each_item(x, list) { ... }`): the body runs zero or more times
            let before = st.clone();
            for c in n.children_with_tokens() {
                match c {
                    NodeOrToken::Node(c) if g.has_tag(c.kind(), "block") => self.stmt(&c, st),
                    other => self.eval(&other, st),
                }
            }
            *st = join(before, st.take());
        } else {
            self.touch(n, st);
        }
    }

    fn forget(&mut self, st: &mut St) {
        if let Some(s) = st {
            s.iter_mut().for_each(|f| *f = Fact::UNTRACKED);
        }
    }

    fn jump(&mut self, is_break: bool, st: &mut St) {
        let state = st.take();
        let frame = self
            .frames
            .iter_mut()
            .rev()
            .find(|f| f.is_loop || is_break);
        if let Some(f) = frame {
            let slot = if is_break { &mut f.breaks } else { &mut f.continues };
            *slot = join(slot.take(), state);
        }
    }

    /// The expression of a condition node (the parentheses of `if (...)` left out).
    fn condition_expr(&self, c: &SyntaxNode) -> Option<SyntaxElement> {
        c.children_with_tokens()
            .filter(|e| match e {
                NodeOrToken::Node(n) => !self.g.is_trivia(n.kind()),
                NodeOrToken::Token(t) => {
                    !self.g.is_trivia(t.kind()) && self.is_ident(t) | self.g.has_tag(t.kind(), "literal")
                }
            })
            .next()
    }

    fn cond_of(&mut self, n: &SyntaxNode, st: St) -> (St, St) {
        let expr = match self.g.slot(n, "condition") {
            Some(NodeOrToken::Node(c)) if self.g.has_tag(c.kind(), "opaque") => self.condition_expr(&c),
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
        let post = body.as_ref().zip(header.as_ref()).is_some_and(|(b, h)| b.text_range().start() < h.text_range().start());
        let (init, test, update) = match &header {
            Some(h) if !post && self.has_separator(h) => self.split_header(h),
            Some(h) => (Vec::new(), self.condition_expr(h).into_iter().collect(), Vec::new()),
            None => (Vec::new(), Vec::new(), Vec::new()),
        };
        if let Some(h) = &header
            && !post
        {
            self.header_part(h, &init, st);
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

    fn test(&mut self, test: &[SyntaxElement], st: St) -> (St, St) {
        match test.first() {
            Some(NodeOrToken::Token(t)) if TRUE.contains(&t.text()) => (st, None),
            Some(e) => self.cond(e, st),
            // no test: the loop only ends by a jump
            None => (st, None),
        }
    }

    fn has_separator(&self, h: &SyntaxNode) -> bool {
        h.children_with_tokens()
            .any(|e| matches!(&e, NodeOrToken::Token(t) if self.g.has_tag(t.kind(), "separator")))
    }

    /// The parts of `(init; test; update)`.
    fn split_header(&self, h: &SyntaxNode) -> (Vec<SyntaxElement>, Vec<SyntaxElement>, Vec<SyntaxElement>) {
        let mut parts: Vec<Vec<SyntaxElement>> = vec![Vec::new()];
        for e in h.children_with_tokens() {
            match &e {
                NodeOrToken::Token(t) if self.g.has_tag(t.kind(), "separator") => parts.push(Vec::new()),
                NodeOrToken::Token(t) if self.g.is_trivia(t.kind()) || matches!(t.text(), "(" | ")") => {}
                NodeOrToken::Node(n) if self.g.is_trivia(n.kind()) => {}
                _ => parts.last_mut().map(|p| p.push(e.clone())).unwrap_or_default(),
            }
        }
        parts.resize(3, Vec::new());
        let mut it = parts.into_iter();
        let (a, b, c) = (it.next().unwrap_or_default(), it.next().unwrap_or_default(), it.next().unwrap_or_default());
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
                    tracked &= self.spec.known_types.iter().any(|w| w == t.text()) || self.after_tag_word(t);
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
    fn after_tag_word(&self, t: &core_syntax::SyntaxToken) -> bool {
        let mut prev = t.prev_token();
        while let Some(p) = &prev {
            if !self.g.is_trivia(p.kind()) {
                break;
            }
            prev = p.prev_token();
        }
        prev.is_some_and(|p| self.spec.tag_words.iter().any(|w| w == p.text()))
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
                NodeOrToken::Token(t) if self.is_ident(t) && name.is_none() => name = Some(t.clone()),
                NodeOrToken::Node(n) if g.has_tag(n.kind(), "assignment") => {
                    if let Some(NodeOrToken::Token(t)) = g.slot(n, "left") {
                        name = Some(t);
                    } else if let Some(NodeOrToken::Node(l)) = g.slot(n, "left") {
                        array |= g.has_tag(l.kind(), "index");
                        name = l.descendants_with_tokens().filter_map(|e| e.into_token()).find(|t| self.is_ident(t));
                    }
                    init = g.slot(n, "right");
                    other = true;
                }
                NodeOrToken::Node(n) if g.has_tag(n.kind(), "index") => {
                    array = true;
                    name = n.descendants_with_tokens().filter_map(|e| e.into_token()).find(|t| self.is_ident(t));
                }
                NodeOrToken::Node(n) if !g.is_trivia(n.kind()) => {
                    // `T x(args)`, `T x{...}`: a constructor call gives it a value
                    other = true;
                    self.eval(&c, st);
                }
                _ => {}
            }
        }
        if let Some(i) = &init {
            self.eval(i, st);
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
            Some(i) => Fact { init: INIT, null: self.null_of(i, st) },
            None if other => Fact::UNTRACKED,
            None => Fact::DECLARED,
        };
        Self::set(st, var, fact);
    }
}
