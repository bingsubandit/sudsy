//! The fix of a comparison of two literals, or of two equal operands (`x == x`): it is replaced by
//! its result. The operands are read
//! from the grammar slots `left`, `operator` and `right`; numbers, plain strings (no escape) and
//! the words `true`, `false` and `null` are compared; operands of two kinds, or a spelling the fix
//! does not know, give no fix. The words the language writes for true and false are the string
//! options `true_literal` and `false_literal`.
//!
//! concept: literal-comparison-fix
//! what: Replace a comparison of two literals, or of an operand with itself, by its result.
//! tools: eslint no-constant-binary-expression, ruff PLR0133
//! reads: rule:no-constant-comparison

use crate::{Edit, tree::significant_range};
use core_syntax::{Grammar, SyntaxElement, SyntaxNode};
use std::cmp::Ordering;

/// A literal operand.
#[derive(PartialEq)]
enum Value<'a> {
    Number(f64),
    Text(&'a str),
    Word(&'a str),
}

fn value(text: &str) -> Option<Value<'_>> {
    let text = text.trim();
    let first = text.chars().next()?;
    if matches!(first, '"' | '\'') {
        let inner = text.strip_prefix(first)?.strip_suffix(first)?;
        let plain = inner.is_ascii() && !inner.contains(['\\', first]);
        return plain.then_some(Value::Text(inner));
    }
    if matches!(
        text,
        "true" | "false" | "null" | "nil" | "None" | "True" | "False"
    ) {
        return Some(Value::Word(text));
    }
    let digits = text.replace('_', "");
    let number = match digits.get(..2).map(str::to_ascii_lowercase).as_deref() {
        Some("0x") => i64::from_str_radix(&digits[2..], 16).ok().map(|n| n as f64),
        Some("0b") => i64::from_str_radix(&digits[2..], 2).ok().map(|n| n as f64),
        _ if digits
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-')) =>
        {
            digits.parse().ok()
        }
        _ => None,
    };
    number.map(Value::Number)
}

fn slot_text<'t>(node: &SyntaxNode, g: &Grammar, text: &'t str, name: &str) -> Option<&'t str> {
    let range = match g.slot(node, name)? {
        SyntaxElement::Node(n) => significant_range(&n, g),
        SyntaxElement::Token(t) => t.text_range(),
    };
    Some(&text[range])
}

/// The result of a comparison of the same code on both sides: the operators that hold for equal
/// values are true.
pub fn reflexive(op: &str) -> Option<bool> {
    match op {
        "==" | "===" | "<=" | ">=" => Some(true),
        "!=" | "!==" | "<" | ">" => Some(false),
        _ => None,
    }
}

/// The result of the comparison `node`, when both sides are literals of one kind.
pub fn result(node: &SyntaxNode, g: &Grammar, text: &str) -> Option<bool> {
    let op = slot_text(node, g, text, "operator")?.trim();
    let (left, right) = (
        slot_text(node, g, text, "left")?,
        slot_text(node, g, text, "right")?,
    );
    if left.trim() == right.trim() {
        return reflexive(op);
    }
    let (left, right) = (value(left)?, value(right)?);
    let order = match (&left, &right) {
        (Value::Number(a), Value::Number(b)) => a.partial_cmp(b)?,
        (Value::Text(a), Value::Text(b)) => a.cmp(b),
        (Value::Word(a), Value::Word(b)) => {
            let same = a.eq_ignore_ascii_case(b)
                || [a, b]
                    .iter()
                    .all(|w| w.eq_ignore_ascii_case("null") || matches!(**w, "nil" | "None"));
            return match op {
                "==" | "===" => Some(same),
                "!=" | "!==" => Some(!same),
                _ => None,
            };
        }
        _ => return None,
    };
    Some(match op {
        "==" | "===" => order == Ordering::Equal,
        "!=" | "!==" => order != Ordering::Equal,
        "<" => order == Ordering::Less,
        ">" => order == Ordering::Greater,
        "<=" => order != Ordering::Greater,
        ">=" => order != Ordering::Less,
        _ => return None,
    })
}

/// The edit that replaces the comparison `node` by `yes` or `no`.
pub fn replace_by_result(
    node: &SyntaxNode,
    g: &Grammar,
    text: &str,
    yes: &str,
    no: &str,
) -> Option<Vec<Edit>> {
    let r = result(node, g, text)?;
    Some(vec![Edit::replace(
        significant_range(node, g),
        if r { yes } else { no }.to_string(),
    )])
}
