//! The children of a node as a sequence: the helpers every layout over children needs (`kids`,
//! `flat`, `first`, `last`, `el`) and [`plain`], the children one after the other with the blanks
//! of the `[space]` rows and nothing else (no line breaks, no hanging; see
//! `shapes::flow::Flow` for those).
//!
//! concept: node-sequence
//! what: The children of a node as a sequence: kids, flat, first, last helpers and the plain layout.
//! tools: none (internal)
//! reads: tag:wrapper, option:stacked_flush_kinds, option:declarator_own_line_kinds

use crate::FormatCtx;
use crate::comments;
use crate::doc::{self, Doc};
use crate::error::FormatError;
use crate::spacing::SpaceRules;
use core_syntax::{SyntaxElement, SyntaxNode, SyntaxToken, TextRange};

/// The children that are not trivia (zero-width ones included: the end-of-file token carries
/// the trivia at the end of a file).
pub fn children(cx: &FormatCtx<'_>, node: &SyntaxNode) -> Vec<SyntaxElement> {
    node.children_with_tokens()
        .filter(|e| !cx.grammar.is_trivia(e.kind()))
        .collect()
}

/// [`children`] without the empty ones (parsers leave zero-width nodes).
pub fn kids(cx: &FormatCtx<'_>, node: &SyntaxNode) -> Vec<SyntaxElement> {
    let mut els = children(cx, node);
    els.retain(|e| !e.text_range().is_empty());
    els
}

/// [`kids`], with the nodes tagged `#wrapper` (a grammar's structuring nodes that stand for their
/// children) replaced by their own children.
pub fn flat(cx: &FormatCtx<'_>, node: &SyntaxNode) -> Vec<SyntaxElement> {
    let mut out = Vec::new();
    for e in kids(cx, node) {
        match &e {
            SyntaxElement::Node(n) if cx.grammar.has_tag(n.kind(), "wrapper") => {
                out.extend(flat(cx, n));
            }
            _ => out.push(e),
        }
    }
    out
}

pub fn first(cx: &FormatCtx<'_>, e: &SyntaxElement) -> Option<SyntaxToken> {
    match e {
        SyntaxElement::Token(t) => Some(t.clone()),
        SyntaxElement::Node(n) => cx.first_token(n),
    }
}

pub fn last(cx: &FormatCtx<'_>, e: &SyntaxElement) -> Option<SyntaxToken> {
    match e {
        SyntaxElement::Token(t) => Some(t.clone()),
        SyntaxElement::Node(n) => cx.last_token(n),
    }
}

/// A token with its comments, line comments after a closer staying at the end of its line
/// ([`token_deferring_comments`] with the closers of the comment style).
pub fn tok_deferring(cx: &FormatCtx<'_>, t: &SyntaxToken) -> Doc {
    token_deferring_comments(cx, t, cx.comment_style.trailing_counts_after)
}

/// [`el`] printing tokens by [`tok_deferring`].
pub fn el_deferring(cx: &FormatCtx<'_>, e: &SyntaxElement) -> Result<Doc, FormatError> {
    match e {
        SyntaxElement::Node(n) => cx.format(n),
        SyntaxElement::Token(t) => Ok(tok_deferring(cx, t)),
    }
}

/// Is the element a token with exactly this text?
pub fn is_tok(e: &SyntaxElement, text: &str) -> bool {
    matches!(e, SyntaxElement::Token(t) if t.text() == text)
}

/// The element as a document: a node formatted, a token with its comments.
pub fn el(cx: &FormatCtx<'_>, e: &SyntaxElement) -> Result<Doc, FormatError> {
    match e {
        SyntaxElement::Node(n) => cx.format(n),
        SyntaxElement::Token(t) => Ok(cx.token(t)),
    }
}

/// A statement of a kind of `stacked_flush_kinds` that is the body of one of the same kind stays
/// on the next line at the level of its parent (`using (a)` then `using (b)`).
pub fn stacked_flush(cx: &FormatCtx<'_>, parent: &SyntaxNode, body: &SyntaxNode) -> bool {
    parent.kind() == body.kind()
        && cx.options.list_has(
            core_config::opt::STACKED_FLUSH_KINDS,
            cx.grammar.name(body.kind()),
        )
}

/// The items after the first of a declaration (`int a, b;`, kinds of `declarator_own_line_kinds`)
/// stand on lines of their own, unless the declaration sits in a parent of
/// `declarator_own_line_except_kinds` (a `for` header). `prev` is the element in front of the item.
pub fn own_line_declarator(cx: &FormatCtx<'_>, decl: &SyntaxNode, prev: &SyntaxElement) -> bool {
    let name = |n: &SyntaxNode| cx.grammar.name(n.kind());
    matches!(prev, SyntaxElement::Token(t) if t.text() == ",")
        && cx
            .options
            .list_has(core_config::opt::DECLARATOR_OWN_LINE_KINDS, name(decl))
        && !decl.parent().is_some_and(|p| {
            cx.options
                .list_has(core_config::opt::DECLARATOR_OWN_LINE_EXCEPT_KINDS, name(&p))
        })
}

/// Does a comment or a preprocessor directive (tag `directive`) stand anywhere in `node`?
pub fn has_comment_or_directive(cx: &FormatCtx<'_>, node: &SyntaxNode) -> bool {
    node.descendants_with_tokens().any(|e| match e {
        SyntaxElement::Token(t) => cx.grammar.has_tag(t.kind(), "comment"),
        SyntaxElement::Node(n) => cx.grammar.has_tag(n.kind(), "directive"),
    })
}

/// Does the source have a line break after the element?
pub fn break_after(cx: &FormatCtx<'_>, e: &SyntaxElement) -> bool {
    last(cx, e).is_some_and(|t| comments::break_after(cx.grammar, &t))
}

/// Does the source have a line break between the first and the last token of the node?
pub fn multiline(cx: &FormatCtx<'_>, node: &SyntaxNode) -> bool {
    match (cx.first_token(node), cx.last_token(node)) {
        (Some(a), Some(b)) if a != b => cx.has_line_break(
            node,
            TextRange::new(a.text_range().start(), b.text_range().start()),
        ),
        _ => false,
    }
}

/// Whether a line comment follows the token on its line, so what comes next starts a new one.
pub fn line_comment_after(cx: &FormatCtx<'_>, t: &SyntaxToken) -> bool {
    !matches!(t.text(), ")" | ";" | "]" | "}")
        && comments::trailing_comments(cx.grammar, t)
            .iter()
            .any(|c| c.kind != comments::CommentKind::Block)
}

/// The blank after a token: a line break when a line comment follows it on its line.
pub fn gap(cx: &FormatCtx<'_>, t: &SyntaxToken) -> Doc {
    if line_comment_after(cx, t) {
        doc::hardline()
    } else {
        doc::lit(" ")
    }
}

/// The elements one after the other, `doc` laying each out, a [`gap`] where the `[space]` rows
/// of `rows` say `yes`.
pub fn plain(
    cx: &FormatCtx<'_>,
    rows: &SpaceRules,
    els: &[SyntaxElement],
    doc: impl Fn(&SyntaxElement) -> Result<Doc, FormatError>,
) -> Result<Doc, FormatError> {
    let mut parts = Vec::with_capacity(els.len() * 2);
    let mut prev: Option<SyntaxToken> = None;
    // (no blank after an element that ends in a line break: it would start the next line)
    let mut on_new_line = false;
    for e in els {
        let d = doc(e)?;
        let next_line = d.ends_in_hardline();
        let (Some(a), Some(b)) = (prev.take(), first(cx, e)) else {
            prev = last(cx, e).or(prev);
            parts.push(d);
            on_new_line = next_line;
            continue;
        };
        if rows.spaced(&a, &b) && !on_new_line {
            parts.push(gap(cx, &a));
        }
        parts.push(d);
        on_new_line = next_line;
        prev = last(cx, e);
    }
    Ok(doc::concat(parts))
}

/// A token with its comments: a line comment after it moves to the end of the line without
/// breaking the group around it when the token ends a construct (`closers`, which also count the
/// comment's width in the line) or the next token closes one; after any other token it breaks the
/// group (the list goes on below it).
pub fn token_deferring_comments(cx: &FormatCtx<'_>, t: &SyntaxToken, closers: &[&str]) -> Doc {
    use crate::comments::CommentKind;
    let trailing = comments::trailing_comments(cx.grammar, t);
    if trailing.is_empty() {
        return cx.token(t);
    }
    let lead = if cx.is_held_leading(t) {
        Doc::Nil
    } else {
        cx.leading_comments_doc(t)
    };
    let mut parts = vec![lead, cx.token_text(t)];
    let ends = closers.contains(&t.text())
        && !(cx.comment_style.annotation_free
            && t.parent_ancestors().any(|p| {
                cx.grammar.has_tag(p.kind(), "annotation")
                    && cx.last_token(&p).is_some_and(|l| l == *t)
            }));
    for c in &trailing {
        let text = doc::text(cx.comment_style.line_text(c).into_owned());
        if c.kind == CommentKind::Block {
            parts.push(doc::lit(" "));
            parts.push(text);
        } else {
            parts.push(doc::line_suffix(doc::concat(vec![doc::lit(" "), text])));
            if ends {
                parts.push(doc::reserve(
                    1 + cx.comment_style.line_text(c).chars().count(),
                ));
            }
            if !ends && !closes_next(t, closers) {
                parts.push(doc::break_parent());
            }
        }
    }
    doc::concat(parts)
}

/// Whether the next token that is not a comment is one of `closers`.
fn closes_next(t: &SyntaxToken, closers: &[&str]) -> bool {
    let mut next = t.next_token();
    while let Some(n) = next {
        let s = n.text();
        if !s.trim().is_empty() && !s.starts_with("//") && !s.starts_with("/*") {
            return closers.contains(&s);
        }
        next = n.next_token();
    }
    false
}
