//! The fix of `prefer-const`-like rules: the keyword of a binding that is never reassigned
//! (`let`, `var`) becomes the immutable one (`const`, `val`). The language gives the facts
//! ([`Facts`]: the node kinds and slots of its declarations and the two keywords); the rule
//! decides which binding is meant. Only a declaration of one plain name with a value (or a
//! `for-in`/`for-of` head) is changed: another shape needs a different edit.
//!
//! concept: binding-keyword-fix
//! what: Replace the mutable declaration keyword of a binding that is never reassigned with the immutable one.
//! tools: ESLint prefer-const, ruff, rustc unused_mut
//! reads: rule:prefer-const

use crate::Edit;
use core_syntax::{Grammar, SyntaxKind, SyntaxNode, SyntaxNodeExt};

/// What a language says about its declarations.
pub struct Facts<'a> {
    /// The node of one declared name (`VariableDeclarator`); its parent is the declaration.
    pub declarator: SyntaxKind,
    /// The field of the declarator holding the declared name, and the kind a plain name has.
    pub name: &'a str,
    pub plain_name: SyntaxKind,
    /// The field holding the value.
    pub value: &'a str,
    /// Kinds of the statements whose declaration has no value (`for (let x of xs)`).
    pub heads: &'a [SyntaxKind],
    /// The keyword of the declaration and the one that replaces it.
    pub keyword: &'a str,
    pub replacement: &'a str,
}

/// The edit that makes the declaration of `declarator` immutable, when it can be done.
pub fn immutable_keyword(g: &Grammar, declarator: &SyntaxNode, facts: &Facts) -> Option<Edit> {
    let declaration = declarator.parent()?;
    let head = declaration
        .parent()
        .is_some_and(|p| facts.heads.contains(&p.kind()));
    let single = declaration
        .children()
        .filter(|c| c.kind() == facts.declarator)
        .count()
        == 1;
    let plain = g
        .slot(declarator, facts.name)
        .and_then(|n| n.into_node())
        .is_some_and(|n| n.kind() == facts.plain_name);
    let value = g.slot(declarator, facts.value).is_some();
    if !(single && plain && (value || head)) {
        return None;
    }
    let keyword = declaration.tokens().find(|t| t.text() == facts.keyword)?;
    Some(Edit::replace(keyword.text_range(), facts.replacement))
}
