//! Rules about single statements and expressions: `no-duplicate-enum-values`, `no-unsafe-finally` and `require-yield`.
//!
//! concept: unique-names, new no-unsafe-finally, new require-yield
//! what: no-unsafe-finally: Control flow statements inside a finally block.
//! what: require-yield: A generator function without a yield.

use super::{Check, code_text, has_own, span};
use crate::generated::kind as k;
use core_rules::RuleContext;
use core_syntax::{Grammar, SyntaxNode};
use std::collections::HashSet;

/// The value of a constant enum initializer, written so equal values read equal.
fn enum_value(init: &SyntaxNode) -> Option<String> {
    let text = code_text(init);
    match init.kind() {
        k::STRING_LITERAL => Some(format!("s{}", &text[1..text.len() - 1])),
        k::TEMPLATE_LITERAL if !text.contains("${") => {
            Some(format!("s{}", &text[1..text.len() - 1]))
        }
        k::NUMERIC_LITERAL => {
            let t = text.replace('_', "").to_ascii_lowercase();
            let radix = |p: &str, r| {
                t.strip_prefix(p)
                    .and_then(|d| u64::from_str_radix(d, r).ok())
                    .map(|v| v as f64)
            };
            let v = radix("0x", 16)
                .or_else(|| radix("0o", 8))
                .or_else(|| radix("0b", 2))
                .or_else(|| t.parse::<f64>().ok())?;
            Some(format!("n{v}"))
        }
        _ => None,
    }
}

/// `no-duplicate-enum-values`
pub(super) fn duplicate_enum_values(c: &Check, n: &SyntaxNode, ctx: &mut RuleContext<'_>) {
    let mut seen = HashSet::new();
    for member in n.descendants().filter(|m| m.kind() == k::TS_ENUM_MEMBER) {
        if !has_own(&member, "=") {
            continue;
        }
        let Some(value) = member.children().last().and_then(|i| enum_value(&i)) else {
            continue;
        };
        if !seen.insert(value.clone()) {
            c.hit(ctx, span(ctx, &member), &value[1..]);
        }
    }
}

fn label_of(n: &SyntaxNode) -> Option<String> {
    n.children()
        .find(|l| l.kind() == k::LABEL_IDENTIFIER)
        .map(|l| code_text(&l))
}

/// Is `block` the `finally` block of a `try`?
fn is_finalizer(block: &SyntaxNode, g: &Grammar) -> bool {
    let after_finally =
        std::iter::successors(block.prev_sibling_or_token(), |e| e.prev_sibling_or_token())
            .find(|e| !e.as_token().is_some_and(|t| g.is_trivia(t.kind())))
            .is_some_and(|e| e.as_token().is_some_and(|t| t.text() == "finally"));
    after_finally && block.parent().is_some_and(|p| p.kind() == k::TRY_STATEMENT)
}

/// `return`, `throw`, and a `break` or `continue` that leaves the `finally` block.
pub(super) fn unsafe_finally(c: &Check, n: &SyntaxNode, ctx: &mut RuleContext<'_>) {
    let g = ctx.file.grammar;
    let label = label_of(n);
    let jump = n.kind();
    let mut current = n.clone();
    while let Some(p) = current.parent() {
        match p.kind() {
            kind if g.has_tag(kind, "function") || kind == k::CLASS => return,
            kind if g.has_tag(kind, "loop")
                && label.is_none()
                && matches!(jump, k::BREAK_STATEMENT | k::CONTINUE_STATEMENT) =>
            {
                return;
            }
            k::SWITCH_STATEMENT if label.is_none() && jump == k::BREAK_STATEMENT => return,
            k::LABELED_STATEMENT if label.is_some() && label_of(&p) == label => return,
            k::BLOCK_STATEMENT if is_finalizer(&p, g) => {
                c.hit(ctx, span(ctx, n), g.name(jump));
                return;
            }
            _ => {}
        }
        current = p;
    }
}

fn has_yield(n: &SyntaxNode) -> bool {
    n.children()
        .any(|c| c.kind() == k::YIELD_EXPRESSION || (c.kind() != k::FUNCTION && has_yield(&c)))
}

/// A generator with a body and no `yield`.
pub(super) fn require_yield(c: &Check, n: &SyntaxNode, ctx: &mut RuleContext<'_>) {
    let method = n
        .parent()
        .filter(|p| matches!(p.kind(), k::METHOD_DEFINITION | k::OBJECT_PROPERTY));
    let generator = has_own(n, "*") || method.is_some_and(|m| has_own(&m, "*"));
    let Some(body) = n.children().find(|b| b.kind() == k::FUNCTION_BODY) else {
        return;
    };
    if generator && body.children().next().is_some() && !has_yield(&body) {
        c.hit(ctx, span(ctx, n), "");
    }
}
