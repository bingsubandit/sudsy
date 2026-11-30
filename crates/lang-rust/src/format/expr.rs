//! Statements and expressions: `let`, calls and method chains, operators, `if`, `match`, closures.
//!
//! concept: none (glue: Rust expression productions on the shared document builders)

use super::list::{self, Style};
use super::*;
use core_format::shapes;
use core_syntax::SyntaxKind;

/// rustfmt's `fn_call_width`, `array_width`, `struct_lit_width` and `chain_width`.
const CALL_WIDTH: usize = 60;
const STRUCT_WIDTH: usize = 18;
const CHAIN_WIDTH: usize = 60;
/// The longest parent of a chain whose first call stays on its line.
const SHORT_PARENT: usize = 4;

pub(super) fn rule(cx: &FormatCtx<'_>, node: &SyntaxNode) -> Option<R> {
    Some(match node.kind() {
        k::BLOCK => block_expr(cx, node),
        k::TOKEN_TREE => token_tree(cx, node),
        k::LET_STMT => let_stmt(cx, node),
        k::ARG_LIST => args(cx, node),
        k::METHOD_CALL_EXPR | k::FIELD_EXPR | k::TRY_EXPR | k::AWAIT_EXPR => chain(cx, node),
        k::BINARY_EXPR => binary(cx, node),
        k::ASSIGN_EXPR => assign_expr(cx, node),
        k::IF_EXPR => if_expr(cx, node),
        k::MATCH_ARM_LIST => item::braced(cx, node),
        k::MATCH_ARM => match_arm(cx, node),
        k::CLOSURE_EXPR => closure(cx, node).map(|c| c.plain),
        k::CLOSURE_PARAMS => closure_params(cx, node),
        k::RECORD_EXPR_FIELD_LIST | k::RECORD_PAT_FIELD_LIST => list::list(
            cx,
            &kids(cx, node),
            &Style {
                pad: true,
                cap: if node.kind() == k::RECORD_EXPR_FIELD_LIST {
                    STRUCT_WIDTH
                } else {
                    0
                },
                ..Style::default()
            },
        ),
        k::TUPLE_EXPR | k::ARRAY_EXPR | k::TUPLE_TYPE | k::TUPLE_PAT | k::SLICE_PAT => {
            list::list(
                cx,
                &kids(cx, node),
                &Style {
                    single: !matches!(node.kind(), k::ARRAY_EXPR | k::SLICE_PAT)
                        && !node.parent().is_some_and(|p| p.kind() == k::TUPLE_STRUCT_PAT),
                    cap: CALL_WIDTH,
                    ..Style::default()
                },
            )
        }
        k::GENERIC_ARGS => list::list(cx, &kids(cx, node), &Style::default()),
        _ => return None,
    })
}

/// A block-like expression stays on the line of what precedes it.
fn block_like(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        k::IF_EXPR
            | k::MATCH_EXPR
            | k::BLOCK
            | k::LOOP_EXPR
            | k::WHILE_EXPR
            | k::FOR_EXPR
            | k::CLOSURE_EXPR
    )
}

/// `lhs op rhs`: the right side moves below the operator when it fits there on one line and does
/// not fit on the line of the operator.
pub(super) fn assign(cx: &FormatCtx<'_>, lhs: Doc, op: &str, rhs: &SyntaxElement) -> R {
    let r = el(cx, rhs)?;
    let same = doc::concat(vec![lhs.clone(), doc::text(format!(" {op} ")), r.clone()]);
    if block_like(rhs.kind()) {
        return Ok(same);
    }
    let Some(w) = r.flat_width() else {
        return Ok(same);
    };
    let id = doc::new_group_id();
    Ok(doc::group_with_id(
        id,
        doc::concat(vec![
            lhs.clone(),
            doc::if_break_in(
                id,
                doc::concat(vec![
                    doc::text(format!(" {op}")),
                    doc::fits_below(
                        1,
                        w,
                        ind(doc::concat(vec![doc::line(), r.clone()])),
                        doc::concat(vec![doc::lit(" "), r.clone()]),
                    ),
                ]),
                doc::concat(vec![doc::text(format!(" {op} ")), r]),
            ),
        ]),
    ))
}

fn let_stmt(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    let Some(eq) = els.iter().position(|e| is_tok(e, "=")) else {
        return seq(cx, &els);
    };
    let end = els.len() - usize::from(els.last().is_some_and(|e| is_tok(e, ";")));
    if eq + 1 >= end {
        return seq(cx, &els);
    }
    let lhs = seq(cx, &els[..eq])?;
    let mut d = assign(cx, lhs, "=", &els[eq + 1])?;
    let mut parts = Vec::new();
    for e in &els[eq + 2..] {
        if !is_tok(e, ";") {
            parts.push(doc::lit(" "));
        }
        parts.push(el(cx, e)?);
    }
    if !parts.is_empty() {
        d = doc::concat(vec![d, doc::concat(parts)]);
    }
    Ok(d)
}

fn assign_expr(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    match els.as_slice() {
        [l, op, r] if matches!(op, SyntaxElement::Token(_)) => {
            let lhs = el(cx, l)?;
            let text = match op {
                SyntaxElement::Token(t) => t.text().to_string(),
                _ => String::new(),
            };
            assign(cx, lhs, &text, r)
        }
        _ => generic(cx, node),
    }
}

fn op_text(e: &SyntaxElement) -> &str {
    match e {
        SyntaxElement::Token(t) => t.text(),
        SyntaxElement::Node(_) => "",
    }
}

/// `a + b + c`: a chain of one operator breaks before every operator at once.
fn binary(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    let [l, op, r] = els.as_slice() else {
        return generic(cx, node);
    };
    let text = op_text(op).to_string();
    let mut operands = vec![r.clone()];
    let mut ops = vec![op.clone()];
    let mut cur = l.clone();
    loop {
        let next = match &cur {
            SyntaxElement::Node(n) if n.kind() == k::BINARY_EXPR => {
                let e = kids(cx, n);
                match e.as_slice() {
                    [a, o, b] if op_text(o) == text => Some((a.clone(), o.clone(), b.clone())),
                    _ => None,
                }
            }
            _ => None,
        };
        match next {
            Some((a, o, b)) => {
                operands.push(b);
                ops.push(o);
                cur = a;
            }
            None => break,
        }
    }
    operands.push(cur);
    operands.reverse();
    ops.reverse();
    let mut rest = Vec::new();
    for (o, e) in ops.iter().zip(&operands[1..]) {
        rest.push(doc::line());
        rest.push(el(cx, o)?);
        rest.push(doc::lit(" "));
        rest.push(el(cx, e)?);
    }
    Ok(doc::group(doc::concat(vec![
        el(cx, &operands[0])?,
        ind(doc::concat(rest)),
    ])))
}

/// `if cond {`: the brace moves to a line of its own when the condition does not fit on one line.
fn if_expr(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    let mut parts = Vec::new();
    let mut i = 0;
    while i < els.len() {
        let e = &els[i];
        if is_tok(e, "if") && i + 2 < els.len() {
            let id = doc::new_group_id();
            let cond = el(cx, &els[i + 1])?;
            parts.push(doc::group_with_id(
                id,
                doc::concat(vec![el(cx, e)?, doc::lit(" "), cond]),
            ));
            parts.push(doc::if_break_in(id, doc::hardline(), doc::lit(" ")));
            parts.push(el(cx, &els[i + 2])?);
            i += 3;
            continue;
        }
        if i > 0 {
            parts.push(doc::lit(" "));
        }
        parts.push(el(cx, e)?);
        i += 1;
    }
    Ok(doc::concat(parts))
}

fn arm_extends(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        k::IF_EXPR
            | k::MATCH_EXPR
            | k::BLOCK
            | k::LOOP_EXPR
            | k::WHILE_EXPR
            | k::FOR_EXPR
            | k::CLOSURE_EXPR
            | k::ARRAY_EXPR
            | k::CALL_EXPR
            | k::METHOD_CALL_EXPR
            | k::MACRO_CALL
            | k::STRUCT_EXPR
            | k::TUPLE_EXPR
    )
}

fn match_arm(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    let Some(arrow) = els.iter().position(|e| is_tok(e, "=>")) else {
        return generic(cx, node);
    };
    let Some(body) = els.get(arrow + 1) else {
        return generic(cx, node);
    };
    let head = seq(cx, &els[..=arrow])?;
    let b = el(cx, body)?;
    let comma = els[arrow + 2..].iter().find(|e| is_tok(e, ","));
    if body.kind() == k::BLOCK {
        return Ok(doc::concat(vec![head, doc::lit(" "), b]));
    }
    let comma_doc = match comma {
        Some(c) => el(cx, c)?,
        None => doc::lit(","),
    };
    let flat = doc::concat(vec![head.clone(), doc::lit(" "), b.clone(), comma_doc]);
    if arm_extends(body.kind()) {
        return Ok(flat);
    }
    let wrapped = doc::concat(vec![
        head,
        doc::lit(" {"),
        ind(doc::concat(vec![doc::hardline(), b])),
        doc::hardline(),
        doc::lit("}"),
    ]);
    Ok(doc::conditional_group(vec![flat, wrapped]))
}

/// A closure: `plain` as the closure stands, `block` with its body in braces on lines of its own.
struct Closure {
    plain: Doc,
    block: Doc,
}

fn closure(cx: &FormatCtx<'_>, node: &SyntaxNode) -> Result<Closure, FormatError> {
    let els = kids(cx, node);
    let Some((body, head)) = els.split_last() else {
        return Ok(Closure {
            plain: generic(cx, node)?,
            block: doc::nil(),
        });
    };
    let head_doc = seq(cx, head)?;
    let b = el(cx, body)?;
    if body.kind() == k::BLOCK {
        let d = doc::concat(vec![head_doc, doc::lit(" "), b]);
        return Ok(Closure {
            plain: d.clone(),
            block: d,
        });
    }
    let block = doc::concat(vec![
        head_doc.clone(),
        doc::lit(" {"),
        ind(doc::concat(vec![doc::hardline(), b.clone()])),
        doc::hardline(),
        doc::lit("}"),
    ]);
    let flat = doc::concat(vec![head_doc, doc::lit(" "), b]);
    let multi_ok = matches!(
        body.kind(),
        k::MATCH_EXPR | k::LOOP_EXPR | k::STRUCT_EXPR | k::IF_EXPR | k::WHILE_EXPR | k::FOR_EXPR
    );
    let plain = if multi_ok {
        flat
    } else {
        doc::conditional_group(vec![flat, block.clone()])
    };
    Ok(Closure { plain, block })
}

fn closure_params(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    let n = els.len();
    if n < 2 {
        return generic(cx, node);
    }
    let mut parts = vec![el(cx, &els[0])?];
    for (i, e) in els[1..n - 1].iter().enumerate() {
        if is_tok(e, ",") {
            parts.push(el(cx, e)?);
            parts.push(doc::lit(" "));
        } else {
            let _ = i;
            parts.push(el(cx, e)?);
        }
    }
    parts.push(el(cx, &els[n - 1])?);
    Ok(doc::concat(parts))
}

/// The arguments of a call: on one line within `fn_call_width`, the last one (a closure or a
/// block) running over the lines, or one per line.
fn args(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    let style = Style {
        cap: CALL_WIDTH,
        ..Style::default()
    };
    let its = list::items(&els);
    let overflow = match its.last().and_then(|i| i.els.as_slice().first()) {
        Some(SyntaxElement::Node(n)) if its.last().is_some_and(|i| i.els.len() == 1) => {
            match n.kind() {
                k::CLOSURE_EXPR => Some(closure(cx, n)?.block),
                k::BLOCK => Some(cx.format(n)?),
                k::MATCH_EXPR
                | k::IF_EXPR
                | k::LOOP_EXPR
                | k::WHILE_EXPR
                | k::FOR_EXPR
                | k::CALL_EXPR
                | k::METHOD_CALL_EXPR
                | k::MACRO_CALL
                | k::TUPLE_EXPR
                | k::ARRAY_EXPR
                | k::STRUCT_EXPR
                    if its.len() == 1 =>
                {
                    Some(cx.format(n)?)
                }
                _ => None,
            }
        }
        _ => None,
    };
    list::list_with(cx, &els, &style, overflow)
}

/// One link of a method chain: the elements after the dot, with the `?` after them.
struct Link {
    els: Vec<SyntaxElement>,
    call: bool,
}

/// `a.b().c()`: when it does not fit on one line, every link goes on a line of its own, below the
/// first element (a short first element keeps the first link).
fn chain(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let mut links: Vec<Link> = Vec::new();
    let mut tries: Vec<SyntaxElement> = Vec::new();
    let mut cur = SyntaxElement::Node(node.clone());
    loop {
        let SyntaxElement::Node(n) = &cur else { break };
        let e = kids(cx, n);
        match (n.kind(), e.as_slice()) {
            (k::TRY_EXPR, [inner, q]) => {
                tries.push(q.clone());
                let next = inner.clone();
                cur = next;
            }
            (k::METHOD_CALL_EXPR | k::FIELD_EXPR | k::AWAIT_EXPR, [inner, rest @ ..]) => {
                let mut els = rest.to_vec();
                els.extend(tries.drain(..).rev());
                links.push(Link {
                    els,
                    call: n.kind() == k::METHOD_CALL_EXPR,
                });
                let next = inner.clone();
                cur = next;
            }
            _ => break,
        }
    }
    links.reverse();
    let mut parent = el(cx, &cur)?;
    // (`?` on the parent itself)
    for q in tries.iter().rev() {
        parent = doc::concat(vec![parent, el(cx, q)?]);
    }
    let docs: Vec<Doc> = links
        .iter()
        .map(|l| seq(cx, &l.els))
        .collect::<Result<_, _>>()?;
    let calls = links.iter().filter(|l| l.call).count();
    if calls == 0 || links.is_empty() {
        return Ok(doc::concat(std::iter::once(parent).chain(docs).collect()));
    }
    let short = parent.flat_width().is_some_and(|w| w <= SHORT_PARENT);
    let n = docs.len();
    if n == 1 {
        return Ok(doc::concat(vec![parent, docs[0].clone()]));
    }
    let hug = docs[n - 1].flat_width().is_none();
    let upto = if hug { n - 1 } else { n };
    let mut rest = Vec::new();
    for (i, d) in docs[..upto].iter().enumerate() {
        if !(i == 0 && short) {
            rest.push(doc::softline());
        }
        rest.push(d.clone());
    }
    let id = doc::new_group_id();
    let prefix = doc::concat(vec![parent, ind(doc::concat(rest))]);
    let group = doc::group_with_id(id, doc::cap(CHAIN_WIDTH, prefix));
    if !hug {
        return Ok(group);
    }
    Ok(doc::concat(vec![
        group,
        doc::indent_if_break(
            id,
            doc::concat(vec![
                doc::if_break_in(id, doc::hardline(), doc::nil()),
                docs[n - 1].clone(),
            ]),
        ),
    ]))
}

/// `unsafe { .. }`, `async move { .. }`, `'a: { .. }`: the words, then the braces.
fn block_expr(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    let Some(open) = els.iter().position(|e| is_tok(e, "{")) else {
        return item::braced(cx, node);
    };
    if open == 0 {
        return item::braced(cx, node);
    }
    let (Some(SyntaxElement::Token(o)), Some(SyntaxElement::Token(c))) =
        (els.get(open), els.last())
    else {
        return generic(cx, node);
    };
    let style = shapes::BlockStyle {
        max_blank_lines: 1,
        ..shapes::BlockStyle::default()
    };
    Ok(doc::concat(vec![
        seq(cx, &els[..open])?,
        doc::lit(" "),
        shapes::block_between(cx, node, o, c, &style)?,
    ]))
}

/// The tokens of a macro call or attribute: on one line, a blank after each comma and none before
/// it, the other blanks as the source has them; a tree on several lines or with comments stays.
fn token_tree(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let attr = node.parent().is_some_and(|p| p.kind() == k::ATTR);
    let call = node.parent().is_some_and(|p| p.kind() == k::MACRO_CALL);
    let text = node.text().to_string();
    let braces = text.starts_with('{');
    if (!attr && !call) || text.contains('\n') || braces || node.descendants_with_tokens().any(|e| {
        matches!(&e, SyntaxElement::Token(t) if cx.grammar.has_tag(t.kind(), "comment"))
    }) {
        return Ok(shapes::verbatim(cx, node));
    }
    let mut out = String::new();
    let mut prev: Option<SyntaxToken> = None;
    fn walk(cx: &FormatCtx<'_>, n: &SyntaxNode, attr: bool, out: &mut String, prev: &mut Option<SyntaxToken>) {
        for e in n.children_with_tokens() {
            match e {
                SyntaxElement::Node(c) => walk(cx, &c, attr, out, prev),
                SyntaxElement::Token(t) => {
                    if cx.grammar.is_trivia(t.kind()) || t.text().is_empty() {
                        continue;
                    }
                    if let Some(p) = prev.as_ref() {
                        let closes = matches!(t.text(), ")" | "]" | ",");
                        let opens = matches!(p.text(), "(" | "[");
                        let eq = attr && (t.text() == "=" || p.text() == "=");
                        let gap = p.text_range().end() != t.text_range().start();
                        if !closes && !opens && (gap || p.text() == "," || eq) {
                            out.push(' ');
                        }
                    }
                    out.push_str(t.text());
                    *prev = Some(t);
                }
            }
        }
    }
    walk(cx, node, attr, &mut out, &mut prev);
    Ok(doc::text(out))
}
