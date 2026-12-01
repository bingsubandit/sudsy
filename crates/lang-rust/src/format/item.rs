//! Items: the file, braced bodies, declarations with their parameters, fields and `where` clauses.
//!
//! concept: none (glue: Rust item productions on the shared block and list builders)

use super::list::{self, BASE};
use super::*;
use core_format::shapes::BracketStyle;
use core_format::shapes::{self, BlockStyle};
use core_syntax::SyntaxKind;

pub(super) fn rule(cx: &FormatCtx<'_>, node: &SyntaxNode) -> Option<R> {
    let kind = node.kind();
    Some(match kind {
        k::SOURCE_FILE => shapes::document(cx, node, cx.max_blank_lines, None),
        k::ASSOC_ITEM_LIST | k::ITEM_LIST | k::EXTERN_ITEM_LIST => braced(cx, node),
        k::RECORD_FIELD_LIST => {
            let flexible = node.parent().is_some_and(|p| p.kind() == k::VARIANT);
            let style = if flexible {
                BracketStyle {
                    pad: true,
                    cap: 35,
                    ..BASE
                }
            } else {
                BracketStyle {
                    pad: true,
                    vertical: true,
                    ..BASE
                }
            };
            list::list(cx, &kids(cx, node), &style)
        }
        k::VARIANT_LIST => list::list(
            cx,
            &kids(cx, node),
            &BracketStyle {
                vertical: true,
                ..BASE
            },
        ),
        k::USE_TREE_LIST => {
            // (a list with a list inside breaks, a path with `::` has its own line; else all items fill)
            let nested = node
                .children()
                .any(|c| c.descendants().any(|d| d.kind() == k::USE_TREE_LIST));
            // (rustfmt keeps two columns free behind the braces of a list on one line)
            let d = list::list(
                cx,
                &kids(cx, node),
                &BracketStyle {
                    vertical: nested,
                    mixed: true,
                    own_line: if nested { "::" } else { "" },
                    ..BASE
                },
            );
            d.map(|d| doc::concat(vec![d, doc::reserve(2)]))
        }
        k::TUPLE_FIELD_LIST | k::PARAM_LIST | k::GENERIC_PARAMS => {
            list::list(cx, &kids(cx, node), &BASE)
        }
        k::WHERE_CLAUSE => where_clause(cx, node),
        k::FN_ITEM | k::IMPL_ITEM => signature(cx, node),
        k::STRUCT_ITEM
        | k::ENUM_ITEM
        | k::UNION_ITEM
        | k::TRAIT_ITEM
        | k::TRAIT_ALIAS
        | k::MOD_ITEM
        | k::MOD_DECL
        | k::ATTR_EXPR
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

/// The statements or items between braces, one per line.
pub(super) fn braced(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let style = BlockStyle {
        max_blank_lines: cx.max_blank_lines,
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
    let (lead, n) = lead(cx, node, &els)?;
    Ok(doc::concat(vec![lead, head_rest(cx, node, &els[n..])?]))
}

fn head_rest(cx: &FormatCtx<'_>, node: &SyntaxNode, els: &[SyntaxElement]) -> R {
    if let Some(eq) = els.iter().position(|e| is_tok(e, "=")) {
        let rest = &els[eq + 1..];
        let (value, tail) = match rest.split_last() {
            Some((s, v)) if is_tok(s, ";") && !v.is_empty() => (v, Some(s)),
            _ => (rest, None),
        };
        if let [rhs] = value {
            let lhs = seq(cx, &els[..eq])?;
            let mut d = expr::assign(cx, node, lhs, "=", rhs)?;
            if let Some(t) = tail {
                d = doc::concat(vec![d, el(cx, t)?]);
            }
            return Ok(d);
        }
    }
    seq(cx, els)
}

/// `where` and the predicates one per line, each with a comma; a body after them starts a line.
fn where_clause(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let body = node.next_sibling().is_some_and(|n| is_body(n.kind()));
    let tail = if body { doc::hardline() } else { doc::nil() };
    shapes::clause_lines(cx, node, &|e| el(cx, e), doc::hardline(), true, tail)
}

/// A function or an `impl`: the parameters break before the return type, `where` follows the
/// `)` of parameters that stand one per line (an `impl`: the line of the header), the body brace
/// starts a line after a `where` or a header that broke, and an empty body is `{}` only when the
/// head is one line.
fn signature(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    let (lead, n) = lead(cx, node, &els)?;
    let style = |id| BracketStyle {
        id: Some(id),
        ..BASE
    };
    let body = shapes::declaration(
        cx,
        &els[n..],
        &shapes::DeclarationKinds {
            function: node.kind() == k::FN_ITEM,
            clause: k::WHERE_CLAUSE,
            params: k::PARAM_LIST,
            ret: k::RET_TYPE,
            bodies: BODIES,
        },
        &shapes::DeclarationHooks {
            print: &|e| el(cx, e),
            params: &|p, id| list::list(cx, &kids(cx, p), &style(id)),
            ret: &|r| generic(cx, r),
            plain: &|els, print| core_format::seq::plain(cx, super::ROWS.get().space(), els, print),
        },
    )?;
    Ok(doc::concat(vec![lead, body]))
}

/// The kinds of node that hold the body of an item.
const BODIES: &[SyntaxKind] = &[
    k::BLOCK,
    k::ASSOC_ITEM_LIST,
    k::ITEM_LIST,
    k::EXTERN_ITEM_LIST,
    k::RECORD_FIELD_LIST,
    k::VARIANT_LIST,
];
