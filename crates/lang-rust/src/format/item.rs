//! Items: the file, braced bodies, declarations with their parameters, fields and `where` clauses.
//!
//! concept: none (glue: Rust item productions on the shared block and list builders)

use super::list::{self, Style};
use super::*;
use core_format::shapes::{self, BlockStyle};
use core_syntax::SyntaxKind;

pub(super) fn rule(cx: &FormatCtx<'_>, node: &SyntaxNode) -> Option<R> {
    let kind = node.kind();
    Some(match kind {
        k::SOURCE_FILE => shapes::document(cx, node, max_blank(cx), None),
        k::ASSOC_ITEM_LIST | k::ITEM_LIST | k::EXTERN_ITEM_LIST => braced(cx, node),
        k::RECORD_FIELD_LIST => {
            let flexible = node.parent().is_some_and(|p| p.kind() == k::VARIANT);
            let style = if flexible {
                Style {
                    pad: true,
                    cap: 35,
                    ..Style::default()
                }
            } else {
                Style {
                    pad: true,
                    vertical: true,
                    ..Style::default()
                }
            };
            list::list(cx, &kids(cx, node), &style)
        }
        k::VARIANT_LIST => list::list(
            cx,
            &kids(cx, node),
            &Style {
                vertical: true,
                ..Style::default()
            },
        ),
        k::USE_TREE_LIST => {
            // (a list with a list inside has one item per line, any other fills the lines)
            let nested = node
                .children()
                .any(|c| c.descendants().any(|d| d.kind() == k::USE_TREE_LIST));
            list::list(
                cx,
                &kids(cx, node),
                &Style {
                    vertical: nested,
                    mixed: !nested,
                    ..Style::default()
                },
            )
        }
        k::TUPLE_FIELD_LIST | k::PARAM_LIST | k::GENERIC_PARAMS => {
            list::list(cx, &kids(cx, node), &Style::default())
        }
        k::WHERE_CLAUSE => where_clause(cx, node),
        k::FN_ITEM
        | k::STRUCT_ITEM
        | k::ENUM_ITEM
        | k::UNION_ITEM
        | k::TRAIT_ITEM
        | k::TRAIT_ALIAS
        | k::IMPL_ITEM
        | k::MOD_ITEM
        | k::USE_ITEM
        | k::EXTERN_CRATE
        | k::EXTERN_BLOCK
        | k::CONST_ITEM
        | k::STATIC_ITEM
        | k::TYPE_ALIAS
        | k::MACRO_RULES
        | k::MACRO_DEF
        | k::VARIANT
        | k::RECORD_FIELD
        | k::TUPLE_FIELD
        | k::PARAM
        | k::SELF_PARAM
        | k::TYPE_PARAM
        | k::LIFETIME_PARAM
        | k::CONST_PARAM => head(cx, node),
        _ => return None,
    })
}

fn max_blank(cx: &FormatCtx<'_>) -> usize {
    cx.options.uint(core_config::opt::MAX_BLANK_LINES, 1)
}

/// The statements or items between braces, one per line.
pub(super) fn braced(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let style = BlockStyle {
        max_blank_lines: max_blank(cx),
        ..BlockStyle::default()
    };
    shapes::block(cx, node, &style)
}

fn is_body(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        k::BLOCK
            | k::ASSOC_ITEM_LIST
            | k::ITEM_LIST
            | k::EXTERN_ITEM_LIST
            | k::RECORD_FIELD_LIST
            | k::VARIANT_LIST
    )
}

/// An item: attributes on lines of their own, the words and parts with the spacing rows, a
/// `where` clause on a line of its own, and `=` with its right side as an assignment.
fn head(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    let inline_attrs = matches!(
        node.kind(),
        k::PARAM | k::SELF_PARAM | k::TYPE_PARAM | k::LIFETIME_PARAM | k::CONST_PARAM
    );
    let na = els.iter().take_while(|e| e.kind() == k::ATTR).count();
    if na > 0 && na < els.len() && !inline_attrs {
        let (attrs, rest) = els.split_at(na);
        return Ok(doc::concat(vec![
            head_els(cx, attrs, false)?,
            doc::hardline(),
            head_rest(cx, rest, inline_attrs)?,
        ]));
    }
    head_rest(cx, &els, inline_attrs)
}

fn head_rest(cx: &FormatCtx<'_>, els: &[SyntaxElement], inline_attrs: bool) -> R {
    if let Some(eq) = els.iter().position(|e| is_tok(e, "=")) {
        let rest = &els[eq + 1..];
        let (value, tail) = match rest.split_last() {
            Some((s, v)) if is_tok(s, ";") && !v.is_empty() => (v, Some(s)),
            _ => (rest, None),
        };
        if let [rhs] = value {
            let lhs = head_els(cx, &els[..eq], inline_attrs)?;
            let mut d = expr::assign(cx, lhs, "=", rhs)?;
            if let Some(t) = tail {
                d = doc::concat(vec![d, el(cx, t)?]);
            }
            return Ok(d);
        }
    }
    head_els(cx, els, inline_attrs)
}

pub(super) fn head_els(cx: &FormatCtx<'_>, els: &[SyntaxElement], inline_attrs: bool) -> R {
    let mut parts = Vec::new();
    let mut prev: Option<SyntaxToken> = None;
    let mut force: Option<Doc> = None;
    for (i, e) in els.iter().enumerate() {
        let is_attr = e.kind() == k::ATTR;
        let sep = match (&prev, first(cx, e)) {
            _ if e.kind() == k::WHERE_CLAUSE => None,
            _ if force.is_some() => force.take(),
            (Some(a), Some(b)) if ROWS.get().space().spaced(a, &b) => {
                Some(core_format::seq::gap(cx, a))
            }
            _ => None,
        };
        if let Some(s) = sep {
            parts.push(s);
        }
        parts.push(el(cx, e)?);
        prev = last(cx, e);
        if is_attr && !inline_attrs {
            force = Some(doc::hardline());
        } else if is_attr {
            force = Some(doc::lit(" "));
        }
        if e.kind() == k::WHERE_CLAUSE {
            if els.get(i + 1).is_some_and(|n| is_body(n.kind())) {
                force = Some(doc::hardline());
            } else if els.get(i + 1).is_some_and(|n| is_tok(n, ";")) {
                prev = None;
            }
        }
    }
    Ok(doc::concat(parts))
}

/// `where` and the predicates one per line, each with a comma.
fn where_clause(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    let mut preds = Vec::new();
    for (i, e) in els.iter().enumerate().skip(1) {
        if is_tok(e, ",") {
            continue;
        }
        let comma = match els.get(i + 1) {
            Some(SyntaxElement::Token(t)) if t.text() == "," => tok(cx, t),
            _ => doc::lit(","),
        };
        preds.push(doc::concat(vec![el(cx, e)?, comma]));
    }
    let Some(w) = els.first() else {
        return generic(cx, node);
    };
    let sep = doc::hardline();
    let mut inner = vec![sep.clone()];
    inner.push(doc::join(&sep, preds));
    // (the line break in front of `where` belongs to the item's own layout)
    Ok(doc::concat(vec![
        doc::hardline(),
        el(cx, w)?,
        ind(doc::concat(inner)),
    ]))
}
