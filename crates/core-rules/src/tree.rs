//! Helpers over the shared tree that several languages' rules need.
//!
//! concept: role-accessors
//! what: Accessors over the shared tree that several languages rules need: ranges, separators, reordering.
//! tools: none (internal)

use core_syntax::{Grammar, SyntaxKind, SyntaxNode, SyntaxToken, TextRange};
use std::cell::{Cell, OnceCell, RefCell};

/// The span of a node from its first token that is not trivia to the end of its last one:
/// comments and blank space around the node are not part of it. Found from the two ends, so it
/// costs the trivia at the edges rather than the size of the node.
pub fn significant_range(node: &SyntaxNode, grammar: &Grammar) -> TextRange {
    core_syntax::code_span(node, grammar).unwrap_or_else(|| node.text_range())
}

/// `name` in ASCII lowercase; no copy when it already is.
/// Whether `at` stands in the parenthesized arguments of a call that starts with `opener`
/// (`:extend(`), found by counting parentheses back to its last occurrence.
pub fn in_call_arguments(text: &str, at: usize, opener: &str) -> bool {
    let before = &text[..at];
    before.rfind(opener).is_some_and(|i| {
        let depth = before[i + opener.len()..].chars().fold(1, |d, c| match c {
            '(' => d + 1,
            ')' => d - 1,
            _ => d,
        });
        depth > 0
    })
}

pub fn lower_ascii(name: &str) -> std::borrow::Cow<'_, str> {
    if name.bytes().any(|b| b.is_ascii_uppercase()) {
        name.to_ascii_lowercase().into()
    } else {
        name.into()
    }
}

/// The ranges of the tokens whose kind name is in `kinds` (the option `ignore_kinds` of a
/// text rule), in source order.
pub fn token_ranges(root: &SyntaxNode, grammar: &Grammar, kinds: &[&str]) -> Vec<TextRange> {
    if kinds.is_empty() {
        return Vec::new();
    }
    root.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| kinds.contains(&grammar.name(t.kind())))
        .map(|t| t.text_range())
        .collect()
}

/// One kept answer: (asker, node kind, node range) and the answer.
type Answer = ((usize, u32, TextRange), bool);

/// What the rules run on one file share: the last [`significant_range`] computed (the rules a
/// node is dispatched to ask for it one after the other; it depends on the node's range only, so
/// equal ranges share the answer) and whether the file text is ASCII.
#[derive(Default)]
pub struct TraversalCache {
    range: Cell<Option<(TextRange, TextRange)>>,
    /// The byte runs of the file text that are not ASCII, scanned on the first ask.
    non_ascii: OnceCell<Vec<(u32, u32)>>,
    seen: RefCell<Vec<(&'static str, TextRange)>>,
    /// Every node of the file by kind, in document order, built on the first ask.
    by_kind: OnceCell<Vec<Vec<SyntaxNode>>>,
    /// Answers of yes/no questions about one node, by (asker, node kind, node range): a rule's
    /// `has` on a large node (the document) asked again for every node it is dispatched to.
    answers: RefCell<Vec<Answer>>,
}

impl TraversalCache {
    /// A cache whose nodes by kind (by kind index) were found by the caller's own walk: it holds
    /// the kinds the asking rules need.
    pub fn with_index(index: Vec<Vec<SyntaxNode>>) -> Self {
        let cache = TraversalCache::default();
        let _ = cache.by_kind.set(index);
        cache
    }

    /// The nodes of the file of the given kinds, in document order: one walk of the file answers
    /// every rule that looks for kinds.
    pub fn nodes(&self, root: &SyntaxNode, kinds: &[SyntaxKind]) -> Vec<SyntaxNode> {
        let index = self.by_kind.get_or_init(|| {
            let mut by: Vec<Vec<SyntaxNode>> = Vec::new();
            for n in root.descendants() {
                let at = n.kind().index() as usize;
                if at >= by.len() {
                    by.resize_with(at + 1, Vec::new);
                }
                by[at].push(n);
            }
            by
        });
        let mut found: Vec<SyntaxNode> = kinds
            .iter()
            .filter_map(|k| index.get(k.index() as usize))
            .flatten()
            .cloned()
            .collect();
        if kinds.len() > 1 {
            found.sort_by_key(|n| n.text_range().start());
        }
        found
    }

    /// The answer of `asker` (an address that names the question) about `node`: asked once per
    /// file. `compute` gives `None` when its answer is not to be trusted; that one is not kept.
    pub fn answer(
        &self,
        asker: usize,
        node: &SyntaxNode,
        compute: impl FnOnce() -> Option<bool>,
    ) -> bool {
        let key = (asker, node.kind().index(), node.text_range());
        if let Some(&(_, known)) = self.answers.borrow().iter().find(|(k, _)| *k == key) {
            return known;
        }
        let found = compute();
        if let Some(known) = found {
            self.answers.borrow_mut().push((key, known));
        }
        found.unwrap_or(false)
    }

    pub fn significant_range(&self, node: &SyntaxNode, grammar: &Grammar) -> TextRange {
        let whole = node.text_range();
        match self.range.get() {
            Some((key, range)) if key == whole => range,
            _ => {
                let range = significant_range(node, grammar);
                self.range.set(Some((whole, range)));
                range
            }
        }
    }

    /// Is this the first ask of rule `id` about `range` in the file?
    pub fn first(&self, id: &'static str, range: TextRange) -> bool {
        let mut seen = self.seen.borrow_mut();
        let new = !seen.contains(&(id, range));
        if new {
            seen.push((id, range));
        }
        new
    }

    fn non_ascii(&self, text: &str) -> &[(u32, u32)] {
        self.non_ascii.get_or_init(|| {
            let mut runs: Vec<(u32, u32)> = Vec::new();
            if text.is_ascii() {
                return runs; // the usual file, found by the fast check
            }
            let bytes = text.as_bytes();
            let mut at = 0;
            while at < bytes.len() {
                // Blocks of ASCII are skipped by the fast check; a block with a non-ASCII byte is read by byte.
                let block = &bytes[at..bytes.len().min(at + 64)];
                if block.is_ascii() {
                    at += block.len();
                    continue;
                }
                let start = at + block.iter().position(|b| !b.is_ascii()).unwrap_or(0);
                let len = bytes[start..].iter().take_while(|b| !b.is_ascii()).count();
                runs.push((start as u32, (start + len) as u32));
                at = start + len;
            }
            runs
        })
    }

    /// Is the file's `text` ASCII? Scanned on the first ask.
    pub fn ascii(&self, text: &str) -> bool {
        self.non_ascii(text).is_empty()
    }

    /// Is the part `range` of the file's `text` ASCII? One scan of the file, then a search
    /// per ask, so that a large node of a file with a few non-ASCII bytes is not scanned.
    pub fn ascii_in(&self, text: &str, range: TextRange) -> bool {
        let runs = self.non_ascii(text);
        if runs.is_empty() {
            return true;
        }
        if range.len() <= 1024.into() {
            return text[range].is_ascii(); // a short part: one scan, as a short text is checked
        }
        let (start, end) = (u32::from(range.start()), u32::from(range.end()));
        let i = runs.partition_point(|&(_, e)| e <= start);
        runs.get(i).is_none_or(|&(s, _)| s >= end)
    }
}

/// The start of the first token of `node` that is code: not trivia, and not a token of a
/// structured trivia node (a directive, a documentation comment), which [`significant_range`]
/// counts as code.
pub fn code_start(node: &SyntaxNode, grammar: &Grammar) -> core_syntax::TextSize {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| {
            !grammar.is_trivia(t.kind())
                && !t.text_range().is_empty()
                && !t
                    .parent_ancestors()
                    .take_while(|a| a != node)
                    .any(|a| grammar.is_trivia(a.kind()))
        })
        .map_or_else(
            || significant_range(node, grammar).start(),
            |t| t.text_range().start(),
        )
}

/// [`significant_range`] (from [`code_start`]) plus the comments that follow on the same line: what moves along when an
/// entry (a key, a using directive) is reordered. A comment on a line of its own stays where it is.
pub fn entry_range(node: &SyntaxNode, grammar: &Grammar) -> TextRange {
    let significant = significant_range(node, grammar);
    // The first token is code unless it belongs to a structured trivia node (rare).
    let in_trivia = node
        .token_at_offset(significant.start())
        .right_biased()
        .is_some_and(|t| {
            t.parent_ancestors()
                .take_while(|a| a != node)
                .any(|a| grammar.is_trivia(a.kind()))
        });
    let significant = if in_trivia {
        TextRange::new(code_start(node, grammar), significant.end())
    } else {
        significant
    };
    let last = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !grammar.is_trivia(t.kind()) && !t.text_range().is_empty())
        .last();
    let mut end = significant.end();
    let mut next = last.and_then(|t| t.next_token());
    while let Some(token) = next {
        if !grammar.is_trivia(token.kind()) || token.text().contains(['\n', '\r']) {
            break;
        }
        if grammar.has_tag(token.kind(), "comment") {
            end = token.text_range().end();
        }
        next = token.next_token();
    }
    TextRange::new(significant.start(), end)
}

/// Are the entries of `container` separated by a token (`#separator`, a comma)?
pub fn has_separator(container: &SyntaxNode, grammar: &Grammar) -> bool {
    container
        .children_with_tokens()
        .filter_map(|e| e.into_token())
        .any(|t| grammar.has_tag(t.kind(), "separator"))
}

/// The range of `entry` that moves when the entries of its container are reordered.
/// `separated` is [`has_separator`] of the container: entries separated by a token move without
/// a trailing comment, which would swallow the separator that ends up behind it; entries without
/// separators (block style) take the comment after them along ([`entry_range`]).
pub fn reorder_range(entry: &SyntaxNode, separated: bool, grammar: &Grammar) -> TextRange {
    if separated {
        significant_range(entry, grammar)
    } else {
        entry_range(entry, grammar)
    }
}

/// Fix edits that put `items` (ranges of nodes in the source) into the order `sorted`, which lists
/// indices into `items`: each position takes the text of the item that belongs there.
pub fn reorder_edits(text: &str, items: &[TextRange], sorted: &[usize]) -> Vec<crate::Edit> {
    items
        .iter()
        .zip(sorted)
        .enumerate()
        .filter(|(i, (_, s))| i != *s)
        .map(|(_, (&at, &s))| {
            let from = items[s];
            crate::Edit::replace(at, &text[from])
        })
        .collect()
}

/// The structured trivia node (documentation comment, directive) around `token`; its children
/// need not be trivia themselves (a documentation comment's XML).
pub fn structured_trivia(token: &SyntaxToken, grammar: &Grammar) -> Option<SyntaxNode> {
    token
        .parent_ancestors()
        .find(|n| grammar.is_trivia(n.kind()))
}

/// Is `token` code: neither trivia nor inside a structured trivia node?
pub fn is_code(token: &SyntaxToken, grammar: &Grammar) -> bool {
    !grammar.is_trivia(token.kind()) && structured_trivia(token, grammar).is_none()
}

/// Whether the node's parent is of a kind whose grammar name is in `names` (a rule's list option
/// of places a rewrite is left alone).
pub fn parent_named_in(node: &SyntaxNode, grammar: &Grammar, names: &[&str]) -> bool {
    node.parent()
        .is_some_and(|p| names.contains(&grammar.name(p.kind())))
}
