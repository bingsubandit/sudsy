//! The fix of an unused import: delete the imported name with its comma, or the whole import
//! statement when it imports nothing else. A language says what an import statement and an
//! imported name are by tags (`#import`: the statement; the names are its children of one kind).
//! No fix when a comment is in the way, when the statement shares its line with other code, or
//! when it is the only statement of its body.
//!
//! concept: unused-import-fix
//! what: Delete an unused imported name or import statement.
//! tools: ruff F401, pyflakes
//! reads: family:scope

use super::cx::Cx;
use crate::{Edit, tree::significant_range};
use core_syntax::{SyntaxNode, TextRange, TextSize};

/// The edits that remove the import of the name at `at`, when that is safe to write.
pub(super) fn remove_import(cx: &Cx, at: TextRange) -> Option<Vec<Edit>> {
    let g = cx.file.grammar;
    let text = cx.file.text;
    let start = cx.root().covering_element(at);
    let mut name = match start {
        core_syntax::SyntaxElement::Node(n) => n,
        core_syntax::SyntaxElement::Token(t) => t.parent()?,
    };
    while !name.parent().is_some_and(|p| cx.tag(&p, "import")) {
        name = name.parent()?;
    }
    let statement = name.parent()?;
    let names: Vec<SyntaxNode> = statement
        .children()
        .filter(|c| c.kind() == name.kind())
        .collect();
    let comment = |r: TextRange| {
        statement
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .any(|t| g.has_tag(t.kind(), "comment") && r.intersect(t.text_range()).is_some())
    };
    if names.len() > 1 {
        let i = names.iter().position(|n| *n == name)?;
        let me = significant_range(&name, g);
        let span = if i == 0 {
            TextRange::new(me.start(), significant_range(&names[1], g).start())
        } else {
            TextRange::new(significant_range(&names[i - 1], g).end(), me.end())
        };
        return (!comment(span)).then(|| vec![Edit::delete(span)]);
    }
    let whole = significant_range(&statement, g);
    if comment(whole) {
        return None;
    }
    let parent = statement.parent()?;
    let alone = parent.parent().is_none()
        || parent.children().filter(|c| cx.tag(c, "statement")).count() > 1;
    let line_start = text[..usize::from(whole.start())]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let rest = &text[usize::from(whole.end())..];
    let line_end = rest.find('\n').map_or(rest.len(), |i| i + 1);
    let blank = |s: &str| s.trim().is_empty();
    (alone && blank(&text[line_start..usize::from(whole.start())]) && blank(&rest[..line_end]))
        .then(|| {
            let end = usize::from(whole.end()) + line_end;
            vec![Edit::delete(TextRange::new(
                TextSize::from(line_start as u32),
                TextSize::from(end as u32),
            ))]
        })
}
