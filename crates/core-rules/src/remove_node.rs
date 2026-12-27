//! The edits that delete a node and leave the rest parsing: an item of a list or mapping with the
//! separator next to it, or a statement on lines of its own. No edit when a comment is in the
//! way or when the node is the only one of its body. A node of a sequence without separators (an
//! attribute of a tag) goes with the blank space before it.
//!
//! concept: remove-node-fix
//! what: Delete a list item with its separator, a statement with its lines, or move a statement before the first earlier one that blocks it.
//! tools: eslint no-debugger, ruff F401, yamllint key-duplicates
//! reads: tag:statement, tag:item, tag:member

use crate::{Edit, tree::significant_range};
use core_syntax::{Grammar, SyntaxNode, TextRange, TextSize};

/// Whether a comment token lies inside `range` below `scope`.
fn comment_in(scope: &SyntaxNode, range: TextRange, g: &Grammar) -> bool {
    scope
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .any(|t| g.has_tag(t.kind(), "comment") && range.intersect(t.text_range()).is_some())
}

/// Deletes the code of `node` (its text without trailing blanks) and the blank space before it.
pub fn with_blank_before(node: &SyntaxNode, text: &str) -> Edit {
    let r = node.text_range();
    let len = TextSize::of(text[r].trim_end());
    let before = &text[..r.start().into()];
    let blank = TextSize::of(&before[before.trim_end().len()..]);
    Edit::delete(TextRange::new(r.start() - blank, r.start() + len))
}

/// Deletes `items[i]` of a list (`items` are the sibling nodes of one list, in order) with the
/// separator after it, or before it for the last: `[a, b]` without `a` is `[b]`.
pub fn from_list(items: &[SyntaxNode], i: usize, g: &Grammar) -> Option<Vec<Edit>> {
    run_from_list(items, i, i, g)
}

/// Deletes `items[first..=last]` of a list with one separator: the one before the run, or after
/// it for a run at the start. No edit when the run is the whole list or a comment is in the way.
pub fn run_from_list(
    items: &[SyntaxNode],
    first: usize,
    last: usize,
    g: &Grammar,
) -> Option<Vec<Edit>> {
    let start = significant_range(items.get(first)?, g);
    let end = significant_range(items.get(last)?, g);
    let span = match first {
        0 => TextRange::new(
            start.start(),
            significant_range(items.get(last + 1)?, g).start(),
        ),
        _ => TextRange::new(significant_range(&items[first - 1], g).end(), end.end()),
    };
    let scope = items[first].parent()?;
    (!comment_in(&scope, span, g)).then(|| vec![Edit::delete(span)])
}

/// Deletes the list item that a report at `range` covers, with its separator ([`from_list`]);
/// `root` is the file's tree. No edit when `range` is not exactly one node, or it is the only item.
pub fn list_item_at(root: &SyntaxNode, range: TextRange, g: &Grammar) -> Option<Vec<Edit>> {
    let mut node = match root.covering_element(range) {
        core_syntax::SyntaxElement::Node(n) => n,
        core_syntax::SyntaxElement::Token(t) => t.parent()?,
    };
    while let Some(p) = node.parent().filter(|p| significant_range(p, g) == range) {
        node = p;
    }
    if significant_range(&node, g) != range {
        return None;
    }
    let items: Vec<SyntaxNode> = node.parent()?.children().collect();
    let at = items.iter().position(|n| *n == node)?;
    from_list(&items, at, g)
}

/// Whether the children of `n` are statements: a `#statements` or `#block` node.
fn is_body(n: &SyntaxNode, g: &Grammar) -> bool {
    g.has_tag(n.kind(), "statements") || g.has_tag(n.kind(), "block")
}

/// The statement that holds `node`: the nearest `#statement` node above it (or itself), or the
/// child of a body node.
pub fn enclosing(node: &SyntaxNode, g: &Grammar) -> Option<SyntaxNode> {
    node.ancestors()
        .find(|n| g.has_tag(n.kind(), "statement") || n.parent().is_some_and(|p| is_body(&p, g)))
}

/// Deletes the statement whose code is exactly what a report at `range` covers (up to a closing
/// `;`), as [`statement`] does; `root` is the file's tree.
pub fn statement_at(
    root: &SyntaxNode,
    range: TextRange,
    g: &Grammar,
    text: &str,
) -> Option<Vec<Edit>> {
    let at = match root.covering_element(range) {
        core_syntax::SyntaxElement::Node(n) => n,
        core_syntax::SyntaxElement::Token(t) => t.parent()?,
    };
    let node = enclosing(&at, g)?;
    let outer = significant_range(&node, g);
    let tail = text.get(usize::from(range.end())..usize::from(outer.end()))?;
    (outer.start() == range.start() && matches!(tail.trim(), "" | ";"))
        .then(|| statement(&node, g, text))
        .flatten()
}

/// Deletes the item (`#item`, `#member` or statement) that starts where a report at `range` starts
/// and holds it, with the blank space before it; no edit when a comment is inside it.
pub fn item_at(root: &SyntaxNode, range: TextRange, g: &Grammar, text: &str) -> Option<Vec<Edit>> {
    let at = match root.covering_element(range) {
        core_syntax::SyntaxElement::Node(n) => n,
        core_syntax::SyntaxElement::Token(t) => t.parent()?,
    };
    let node = at.ancestors().find(|n| {
        ["item", "member", "statement"]
            .iter()
            .any(|t| g.has_tag(n.kind(), t))
    })?;
    let whole = significant_range(&node, g);
    (whole.start() == range.start() && !comment_in(&node, whole, g)).then(|| {
        vec![before_semicolon(whole, text).unwrap_or_else(|| with_blank_before(&node, text))]
    })
}

/// For a statement followed by `;` and another statement on its line (`pass; x = 1`): the
/// statement, the `;` and the blanks after it.
fn before_semicolon(whole: TextRange, text: &str) -> Option<Edit> {
    let after = &text[usize::from(whole.end())..];
    let rest = after.trim_start_matches([' ', '\t']).strip_prefix(';')?;
    let rest = rest.trim_start_matches([' ', '\t']);
    (!rest.starts_with(['\n', '\r']) && !rest.is_empty()).then(|| {
        let end = text.len() - rest.len();
        Edit::delete(TextRange::new(whole.start(), TextSize::from(end as u32)))
    })
}

/// Deletes the statement `node` with its lines, when it stands alone on them and its body has
/// other statements (or it is at the top level).
pub fn statement(node: &SyntaxNode, g: &Grammar, text: &str) -> Option<Vec<Edit>> {
    let parent = node.parent()?;
    let siblings = match is_body(&parent, g) {
        true => parent.children().count(),
        false => parent
            .children()
            .filter(|c| g.has_tag(c.kind(), "statement"))
            .count(),
    };
    let alone = parent.parent().is_none() || siblings > 1;
    alone.then(|| lines(node, g, text)).flatten()
}

/// Moves the statement `node` (alone on its lines) to the line of the earlier statement `target`,
/// which must begin its line: the text goes before it, the old lines are deleted.
pub fn move_before(
    node: &SyntaxNode,
    target: &SyntaxNode,
    g: &Grammar,
    text: &str,
) -> Option<Vec<Edit>> {
    let (at, whole) = (significant_range(target, g), significant_range(node, g));
    let line_start = text[..usize::from(at.start())]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let begins = text[line_start..usize::from(at.start())].trim().is_empty();
    let delete = lines(node, g, text)?;
    (begins && at.end() <= whole.start()).then(|| {
        let line = format!("{}\n", text[whole].trim_end());
        vec![
            Edit::insert(TextSize::from(line_start as u32), line),
            delete[0].clone(),
        ]
    })
}

/// Deletes the lines of `node` when it stands alone on them (no comment inside).
pub fn lines(node: &SyntaxNode, g: &Grammar, text: &str) -> Option<Vec<Edit>> {
    let whole = significant_range(node, g);
    if comment_in(node, whole, g) {
        return None;
    }
    let line_start = text[..usize::from(whole.start())]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let rest = &text[usize::from(whole.end())..];
    let line_end = rest.find('\n').map_or(rest.len(), |i| i + 1);
    let blank = |s: &str| s.trim().is_empty();
    (blank(&text[line_start..usize::from(whole.start())]) && blank(&rest[..line_end])).then(|| {
        let end = usize::from(whole.end()) + line_end;
        vec![Edit::delete(TextRange::new(
            TextSize::from(line_start as u32),
            TextSize::from(end as u32),
        ))]
    })
}
