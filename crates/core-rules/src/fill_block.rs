//! The fix of an empty braced body: a block comment that says the emptiness is meant goes between
//! the braces. No fix when the body is not `{ }` with only blank space inside, or when the grammar
//! has no block comment.
//!
//! concept: fill-block-fix
//! what: Put a comment between the braces of an empty body.
//! tools: eslint no-empty, no-empty-function, clippy
//! reads: tag:comment

use crate::Edit;
use core_syntax::{Grammar, SyntaxElement, SyntaxNode, TextRange};

/// The edit that writes `comment` between the braces of the body of `node` (the node itself, or
/// its child in the grammar slot `field`).
pub fn comment_between_braces(
    node: &SyntaxNode,
    field: Option<&str>,
    g: &Grammar,
    text: &str,
    comment: &str,
) -> Option<Vec<Edit>> {
    let body = match field {
        Some(f) => match g.slot(node, f)? {
            SyntaxElement::Node(n) => n,
            SyntaxElement::Token(_) => return None,
        },
        None => node.clone(),
    };
    let (open, close) = g.comments.block.as_ref()?;
    let mut tokens = body
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !g.is_trivia(t.kind()) && !t.text().is_empty());
    let first = tokens.next()?;
    let last = tokens.last()?;
    if first.text() != "{" || last.text() != "}" {
        return None;
    }
    let inner = TextRange::new(first.text_range().end(), last.text_range().start());
    text[inner]
        .trim()
        .is_empty()
        .then(|| vec![Edit::replace(inner, format!(" {open} {comment} {close} "))])
}
