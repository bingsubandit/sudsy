//! Class members that repeat: methods and fields of one name.
//!
//! concept: no-duplicate-keys, no-duplicate-case

use super::{Check, has_own, span};
use crate::generated::kind as k;
use core_rules::RuleContext;
use core_rules::names::static_name;
use core_syntax::{SyntaxKind, SyntaxNode, TextRange};
use std::collections::HashMap;

/// `get` and `set` accessors pair up; anything else (a value, a method, a field) conflicts with
/// every earlier use of the name.
fn members(
    c: &Check,
    n: &SyntaxNode,
    ctx: &mut RuleContext<'_>,
    kinds: &[SyntaxKind],
    class: bool,
) {
    // name -> (init, get, set) seen, first range
    let mut seen: HashMap<String, (u8, TextRange)> = HashMap::new();
    for m in n.children().filter(|m| kinds.contains(&m.kind())) {
        let Some(key) = m.children().next() else {
            continue;
        };
        // A method without a body is a TypeScript overload signature.
        if m.kind() == k::METHOD_DEFINITION
            && !(m.children().find(|f| f.kind() == k::FUNCTION))
                .is_some_and(|f| f.children().any(|b| b.kind() == k::FUNCTION_BODY))
        {
            continue;
        }
        let Some(name) = static_name(ctx.file.grammar, &key) else {
            continue;
        };
        let kind = if has_own(&m, "get") {
            2
        } else if has_own(&m, "set") {
            4
        } else {
            1
        };
        let key_node = key.clone();
        let key = if class && has_own(&m, "static") {
            format!("static {name}")
        } else {
            name.clone()
        };
        let range = span(ctx, &m);
        let entry = seen.entry(key).or_insert((0, range));
        let clash = if kind == 1 {
            entry.0 != 0
        } else {
            entry.0 & (kind | 1) != 0
        };
        let first = entry.1;
        entry.0 |= kind;
        if clash {
            // an object's accessor is reported at its key (ESLint), a class member at its start
            let at = if class { range } else { span(ctx, &key_node) };
            c.hit(ctx, at, &name).related(first, "first defined here");
        }
    }
}

pub(super) fn dupe_class_members(c: &Check, n: &SyntaxNode, ctx: &mut RuleContext<'_>) {
    members(
        c,
        n,
        ctx,
        &[k::METHOD_DEFINITION, k::PROPERTY_DEFINITION],
        true,
    );
}
