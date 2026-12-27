//! The fix of an unused parameter: put the language's unused prefix in front of its name. No fix
//! when the prefixed name is already a word of the file (it would capture or shadow it), when the
//! scope calls a word that reads variables by name (`eval`), or when the name is written another
//! way than it is read (a keyword parameter `b:`, a name followed by a colon), or when the name is
//! also assigned (a block parameter that is written shadows the outer variable it would stop
//! shadowing).
//!
//! concept: unused-parameter-prefix-fix
//! what: Prefix an unused parameter with the unused-name prefix.
//! tools: rubocop Lint/UnusedMethodArgument, rubocop Lint/UnusedBlockArgument
//! reads: family:scope

use super::cx::Cx;
use crate::Edit;
use core_semantics::scopes::{Decl, Symbol};
use core_syntax::SyntaxNode;

/// Whether `word` stands in `text` as a whole word.
fn has_word(text: &str, word: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(word).any(|(i, _)| {
        !text[..i].chars().next_back().is_some_and(is_word)
            && !text[i + word.len()..].chars().next().is_some_and(is_word)
    })
}

pub(super) fn prefix_edit(
    cx: &Cx,
    scope: &SyntaxNode,
    s: &Symbol,
    d: &Decl,
    written: bool,
) -> Option<Vec<Edit>> {
    let spec = cx.lang.spec();
    let prefix = spec.unused_prefix;
    let text: &str = cx.file.text;
    let prefixed = format!("{prefix}{}", s.name);
    let scope_text = &text[scope.text_range()];
    let after = &text[usize::from(d.name.end())..];
    (!prefix.is_empty()
        && !written
        && !after.starts_with(':')
        && text[d.name] == *s.name
        && s.name.starts_with(char::is_alphabetic)
        && !has_word(text, &prefixed)
        && !spec.eval_names.iter().any(|w| has_word(scope_text, w)))
    .then(|| vec![Edit::insert(d.name.start(), prefix)])
}
