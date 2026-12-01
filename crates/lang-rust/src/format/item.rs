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
    let els = &els[n..];
    let is_fn = node.kind() == k::FN_ITEM;
    let stop = els
        .iter()
        .position(|e| e.kind() == k::WHERE_CLAUSE || is_body(e.kind()))
        .unwrap_or(els.len());
    let (pre, post) = els.split_at(stop);
    let params_id = doc::new_group_id();
    let style = BracketStyle {
        id: Some(params_id),
        ..BASE
    };
    let print = |e: &SyntaxElement| match e {
        // (no parameters: the parentheses part when the header is too long)
        SyntaxElement::Node(p) if p.kind() == k::PARAM_LIST && kids(cx, p).len() == 2 => {
            Ok(doc::group_with_id(
                params_id,
                doc::concat(vec![doc::lit("("), doc::softline(), doc::lit(")")]),
            ))
        }
        SyntaxElement::Node(p) if p.kind() == k::PARAM_LIST => {
            list::list(cx, &kids(cx, p), &style)
        }
        // (flat as long as the parameters are, so that they break before the type does)
        SyntaxElement::Node(r) if r.kind() == k::RET_TYPE => {
            let d = generic(cx, r)?;
            Ok(doc::if_break_in(params_id, d.clone(), d.flattened()))
        }
        _ => el(cx, e),
    };
    let (clause, body) = match post.first() {
        Some(SyntaxElement::Node(w)) if w.kind() == k::WHERE_CLAUSE => (Some(w), &post[1..]),
        _ => (None, post),
    };
    let empty = match body {
        [SyntaxElement::Node(b)] => b
            .text()
            .to_string()
            .chars()
            .filter(|c| !c.is_whitespace())
            .eq("{}".chars()),
        _ => false,
    };
    let has_ret = pre.iter().any(|e| e.kind() == k::RET_TYPE);
    // (an `impl` with nothing in it keeps `where` and its one line on the header)
    let snug = if is_fn { !has_ret } else { empty };
    let clause_doc = match clause {
        Some(w) => {
            let space = match (is_fn, snug) {
                (true, true) => doc::if_break_in(params_id, doc::lit(" "), doc::hardline()),
                (false, true) => doc::lit(" "),
                _ => doc::hardline(),
            };
            let semi = matches!(body, [t] if is_tok(t, ";"));
            let tail = if body.is_empty() || semi {
                doc::nil()
            } else {
                doc::hardline()
            };
            let comma = (is_fn && !semi) || (!is_fn && !empty);
            shapes::clause_lines(cx, w, &|e| el(cx, e), space, comma, tail)?
        }
        None => doc::nil(),
    };
    let braces = doc::concat(vec![doc::lit("{"), doc::hardline(), doc::lit("}")]);
    // (what follows the header: `broken` when an `impl` header moved its `for` below)
    let rest = |broken: bool| -> R {
        let mut parts = vec![clause_doc.clone()];
        if empty {
            parts.push(if clause.is_some() {
                braces.clone()
            } else if is_fn {
                doc::concat(vec![
                    doc::lit(" "),
                    doc::if_break_in(params_id, braces.clone(), doc::lit("{}")),
                ])
            } else if broken {
                doc::concat(vec![doc::hardline(), braces.clone()])
            } else {
                doc::lit(" {}")
            });
        } else if matches!(body, [t] if is_tok(t, ";")) {
            parts.push(el(cx, &body[0])?);
        } else if !body.is_empty() {
            if clause.is_none() {
                parts.push(if is_fn || !broken {
                    doc::lit(" ")
                } else {
                    doc::hardline()
                });
            }
            parts.push(seq_with(cx, body, &print)?);
        }
        Ok(doc::concat(parts))
    };
    // (an `impl` header that does not fit moves its `for` below, unless its type has at most one
    // generic argument)
    let for_at = pre
        .iter()
        .position(|e| is_tok(e, "for"))
        .filter(|_| !is_fn);
    let heads: Vec<Doc> = match for_at {
        None => vec![seq_with(cx, pre, &print)?],
        Some(at) => {
            let (left, right) = (
                seq_with(cx, &pre[..at], &print)?,
                seq_with(cx, &pre[at..], &print)?,
            );
            let flat = doc::concat(vec![left.clone(), doc::lit(" "), right.clone()]);
            if pre[at..].iter().any(|e| e.to_string().contains(',')) {
                let moved = doc::indent(doc::concat(vec![doc::hardline(), right]));
                vec![flat, doc::concat(vec![left, moved])]
            } else {
                vec![flat]
            }
        }
    };
    let mut cands = Vec::new();
    if let (false, true, Some(w)) = (is_fn, empty, clause) {
        // (an `impl` with a `where` clause and nothing in it: one line when it fits, else the
        // clause on lines of its own)
        let print_el = |e: &SyntaxElement| el(cx, e);
        let words = kids(cx, w);
        let mut one = vec![doc::lit(" "), print_el(&words[0])?, doc::lit(" ")];
        let mut preds = Vec::new();
        for e in words.iter().skip(1).filter(|e| !is_tok(e, ",")) {
            preds.push(print_el(e)?);
        }
        let preds_len = preds.len();
        one.push(doc::join(&doc::lit(", "), preds));
        let one = doc::concat(one);
        let own = shapes::clause_lines(cx, w, &print_el, doc::hardline(), true, doc::hardline())?;
        let line = doc::concat(vec![heads[0].clone(), one, doc::lit(" {}")]);
        // (only a clause of one predicate)
        cands.extend(line.try_flattened().filter(|_| preds_len == 1));
        for h in heads {
            cands.push(doc::concat(vec![h, own.clone(), braces.clone()]));
        }
    } else {
        for (i, h) in heads.into_iter().enumerate() {
            cands.push(doc::concat(vec![h, rest(i > 0)?]));
        }
    }
    let body = if cands.len() == 1 {
        cands.remove(0)
    } else {
        doc::conditional_group(cands)
    };
    Ok(doc::concat(vec![lead, body]))
}
