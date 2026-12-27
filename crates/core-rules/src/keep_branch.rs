//! The fix of a conditional whose test is a constant: the `if` or the ternary is replaced by the
//! branch that runs (a statement that never runs is deleted). The test is the grammar slot
//! `condition`, the branches `then` and `else`; no fix when the grammar has no such slots, when a
//! comment is inside, or when the test is not one of the spellings the language lists.
//!
//! concept: keep-branch-fix
//! what: Replace a conditional with a constant test by the branch that runs.
//! tools: eslint no-constant-condition (suggestion), ruff PLW0125
//! reads: tag:statement

use crate::{Edit, remove_node, tree::significant_range};
use core_syntax::{Grammar, SyntaxElement, SyntaxNode, TextRange};

/// The range of the branch in the grammar slot `name`: a node, or a single token (`1` in `a ? 1 : 2`).
fn slot_range(node: &SyntaxNode, g: &Grammar, name: &str) -> Option<TextRange> {
    match g.slot(node, name)? {
        SyntaxElement::Node(n) => Some(significant_range(&n, g)),
        SyntaxElement::Token(t) => Some(t.text_range()),
    }
}

/// Whether the text of a test is a constant that is true (`Some(true)`), false, or unknown:
/// `truth` decides from the text without its parentheses.
pub type Truth<'a> = &'a dyn Fn(&str) -> Option<bool>;

/// The edit that replaces the conditional `node` by its branch that runs.
pub fn replace_by_branch(
    node: &SyntaxNode,
    g: &Grammar,
    text: &str,
    truth: Truth<'_>,
) -> Option<Vec<Edit>> {
    let test = match g.slot(node, "condition")? {
        SyntaxElement::Node(cond) => text[significant_range(&cond, g)].to_string(),
        SyntaxElement::Token(t) => t.text().to_string(),
    };
    let test = test.trim_matches(|c: char| c == '(' || c == ')' || c.is_whitespace());
    let keep_then = truth(test)?;
    let then = slot_range(node, g, "then")?;
    let whole = significant_range(node, g);
    let has_comment = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .any(|t| g.has_tag(t.kind(), "comment"));
    if has_comment {
        return None;
    }
    let statement = g.has_tag(node.kind(), "statement");
    let kept = if keep_then {
        then
    } else {
        match slot_range(node, g, "else") {
            Some(e) => e,
            None if statement => return remove_node::statement(node, g, text),
            None => return None,
        }
    };
    let code = text[kept].trim();
    let atom = code
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '"' | '\''));
    let code = if statement || atom {
        code.to_string()
    } else {
        format!("({code})")
    };
    Some(vec![Edit::replace(whole, code)])
}
