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
/// `single_line_if_else_max_width` and `single_line_let_else_max_width`.
const IF_ELSE_WIDTH: usize = 50;
/// The longest parent (with the links it keeps) of a statement's chain whose first call stays on its line.
const SHORT_PARENT: usize = 4;

pub(super) fn rule(cx: &FormatCtx<'_>, node: &SyntaxNode) -> Option<R> {
    Some(match node.kind() {
        k::BLOCK => block_expr(cx, node),
        k::TOKEN_TREE => token_tree(cx, node),
        k::LET_STMT => let_stmt(cx, node),
        k::EXPR_STMT => expr_stmt(cx, node),
        k::RET_TYPE => generic(cx, node).map(|d| d.clone().try_flattened().unwrap_or(d)),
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
                cap: STRUCT_WIDTH,
                ..Style::default()
            },
        ),
        k::TUPLE_EXPR | k::ARRAY_EXPR | k::TUPLE_TYPE | k::TUPLE_PAT | k::SLICE_PAT => {
            let l = list::list(
                cx,
                &kids(cx, node),
                &Style {
                    single: !matches!(node.kind(), k::ARRAY_EXPR | k::SLICE_PAT)
                        && !node
                            .parent()
                            .is_some_and(|p| p.kind() == k::TUPLE_STRUCT_PAT),
                    cap: CALL_WIDTH,
                    ..Style::default()
                },
            );
            if matches!(node.kind(), k::TUPLE_EXPR | k::ARRAY_EXPR) {
                l
            } else {
                alone(l)
            }
        }
        k::GENERIC_ARGS => alone(list::list(cx, &kids(cx, node), &Style::default())),
        _ => return None,
    })
}

/// A pattern or a type is laid out for itself: it breaks only when it does not fit on its line
/// without what follows.
fn alone(r: R) -> R {
    let d = r?;
    Ok(match (d.flat_width(), d.clone().try_flattened()) {
        (Some(w), Some(flat)) => doc::fits_at_cursor_line(w, flat, d),
        _ => d,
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
    Ok(doc::concat(vec![
        lhs,
        doc::group_with_id(
            id,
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
        ),
    ]))
}

fn let_stmt(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let all = kids(cx, node);
    let na = all.iter().take_while(|e| e.kind() == k::ATTR).count();
    if na > 0 {
        return Ok(doc::concat(vec![
            item::head_els(cx, &all[..na], false)?,
            doc::hardline(),
            let_rest(cx, &all[na..])?,
        ]));
    }
    let_rest(cx, &all)
}

fn let_rest(cx: &FormatCtx<'_>, els: &[SyntaxElement]) -> R {
    let Some(eq) = els.iter().position(|e| is_tok(e, "=")) else {
        return seq(cx, els);
    };
    let end = els.len() - usize::from(els.last().is_some_and(|e| is_tok(e, ";")));
    if eq + 1 >= end {
        return seq(cx, els);
    }
    let lhs = seq(cx, &els[..eq])?;
    let mut d = assign(cx, lhs, "=", &els[eq + 1])?;
    let flat = els
        .iter()
        .position(|e| e.kind() == k::LET_ELSE)
        .and_then(|le| {
            let SyntaxElement::Node(l) = &els[le] else {
                return None;
            };
            let lk = kids(cx, l);
            let [w, SyntaxElement::Node(b)] = lk.as_slice() else {
                return None;
            };
            let body = simple_block(cx, b)?;
            let head = seq(cx, &els[..le]).ok()?;
            let tail = els[le + 1..]
                .iter()
                .map(|e| el(cx, e))
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            Some(doc::concat(
                [
                    vec![head, doc::lit(" "), el(cx, w).ok()?, doc::lit(" "), body],
                    tail,
                ]
                .concat(),
            ))
        });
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
    if let Some(f) = flat {
        return Ok(doc::conditional_group(vec![doc::cap(IF_ELSE_WIDTH, f), d]));
    }
    Ok(d)
}

/// `return`, `break` and `continue` at the end of a block get their `;` unless the block is on
/// one line.
fn expr_stmt(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let d = generic(cx, node)?;
    let ks = kids(cx, node);
    let [SyntaxElement::Node(e)] = ks.as_slice() else {
        return Ok(d);
    };
    if matches!(e.kind(), k::RETURN_EXPR | k::BREAK_EXPR | k::CONTINUE_EXPR) {
        return Ok(doc::concat(vec![
            d,
            doc::if_break(doc::lit(";"), doc::nil()),
        ]));
    }
    Ok(d)
}

/// A block of one expression without comments, on one line: `{ expr }`.
fn simple_block(cx: &FormatCtx<'_>, block: &SyntaxNode) -> Option<Doc> {
    let all = kids(cx, block);
    let from = all.iter().position(|e| is_tok(e, "{"))?;
    let [o, SyntaxElement::Node(st), c] = &all[from..] else {
        return None;
    };
    if !is_tok(o, "{") || !is_tok(c, "}") || st.kind() != k::EXPR_STMT || kids(cx, st).len() != 1 {
        return None;
    }
    let comment = block
        .descendants_with_tokens()
        .any(|e| matches!(&e, SyntaxElement::Token(t) if cx.grammar.has_tag(t.kind(), "comment")));
    if comment {
        return None;
    }
    let d = cx.format(st).ok()?;
    d.flat_width()?;
    Some(doc::concat(vec![doc::lit("{ "), d, doc::lit(" }")]))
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
    let d = if_layout(cx, node)?;
    let els = kids(cx, node);
    let sub = !node.parent().is_some_and(|p| p.kind() == k::EXPR_STMT);
    if let (true, [i, c, SyntaxElement::Node(a), e, SyntaxElement::Node(b)]) = (sub, els.as_slice())
        && is_tok(i, "if")
        && is_tok(e, "else")
        && a.kind() == k::BLOCK
        && b.kind() == k::BLOCK
        && let (Some(x), Some(y)) = (simple_block(cx, a), simple_block(cx, b))
        && let Some(cond) = el(cx, c).ok().filter(|d| d.flat_width().is_some())
    {
        let flat = doc::concat(vec![
            doc::lit("if "),
            cond,
            doc::lit(" "),
            x,
            doc::lit(" else "),
            y,
        ]);
        return Ok(doc::conditional_group(vec![
            doc::cap(IF_ELSE_WIDTH, flat),
            d,
        ]));
    }
    Ok(d)
}

fn if_layout(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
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
    while let SyntaxElement::Node(n) = &cur {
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
                    call: matches!(n.kind(), k::METHOD_CALL_EXPR | k::AWAIT_EXPR),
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
    // A short parent of a statement keeps the first links (rustfmt: the parent is at most one
    // indent wide, counting what the links add).
    let stmt = node.parent().is_some_and(|p| p.kind() == k::EXPR_STMT);
    let mut take = 0;
    if stmt {
        let mut w = parent.flat_width().unwrap_or(usize::MAX);
        while take < docs.len() && w <= SHORT_PARENT {
            w = w.saturating_add(docs[take].flat_width().unwrap_or(usize::MAX));
            parent = doc::concat(vec![parent, docs[take].clone()]);
            take += 1;
        }
    }
    let all_links = docs.len();
    let docs = &docs[take..];
    let n = docs.len();
    if n == 0 {
        return Ok(parent);
    }
    // A parent that spans lines (a call, a block, a literal) gets the links on lines of its own at
    // its indentation.
    let pid = doc::new_group_id();
    let pw = parent.flat_width().unwrap_or(0);
    let parent = doc::group_with_id(pid, parent);
    let broken = doc::concat(docs.iter().flat_map(|d| [doc::line(), d.clone()]).collect());
    let flats: Option<Vec<Doc>> = docs.iter().map(|d| d.clone().try_flattened()).collect();
    let widths: Option<Vec<usize>> = flats
        .as_ref()
        .and_then(|f| f.iter().map(Doc::flat_width).collect());
    // Links that are all one line: on the line of the parent when they fit (within the chain
    // width), else one per line when each fits, else the last one runs over the lines.
    if let (Some(flats), Some(ws)) = (flats, widths) {
        let maxw = ws.iter().copied().max().unwrap_or(0);
        let prefix_w: usize = ws[..n - 1].iter().sum();
        let overflow_ok = n == 1 || pw + prefix_w + docs[n - 1].head_width() <= CHAIN_WIDTH;
        let lines = |ds: &[Doc]| {
            ind(doc::concat(
                ds.iter()
                    .flat_map(|d| [doc::hardline(), d.clone()])
                    .collect(),
            ))
        };
        let otherwise = if overflow_ok {
            doc::concat(
                flats[..n - 1]
                    .iter()
                    .cloned()
                    .chain(std::iter::once(docs[n - 1].clone()))
                    .collect(),
            )
        } else {
            lines(docs)
        };
        let z = doc::fits_below(1, maxw, lines(&flats), otherwise);
        let id = doc::new_group_id();
        let inner = doc::concat(vec![
            parent,
            doc::if_break_in(id, doc::if_break_in(pid, broken, z), doc::concat(flats)),
        ]);
        let inner = if all_links > 1 {
            doc::cap(CHAIN_WIDTH, inner)
        } else {
            inner
        };
        return Ok(doc::group_with_id(id, inner));
    }
    if n == 1 {
        return Ok(doc::concat(vec![
            parent,
            doc::if_break_in(
                pid,
                doc::concat(vec![doc::line(), docs[0].clone()]),
                docs[0].clone(),
            ),
        ]));
    }
    let hug = docs[n - 1].flat_width().is_none();
    let upto = if hug { n - 1 } else { n };
    let mut rest = Vec::new();
    for d in &docs[..upto] {
        rest.push(doc::softline());
        rest.push(d.clone());
    }
    let id = doc::new_group_id();
    let prefix = doc::concat(vec![
        parent,
        doc::if_break_in(pid, broken, ind(doc::concat(rest))),
    ]);
    let group = doc::group_with_id(id, doc::cap(CHAIN_WIDTH, prefix));
    if !hug {
        return Ok(group);
    }
    Ok(doc::concat(vec![
        group,
        doc::if_break_in(
            pid,
            doc::nil(),
            doc::indent_if_break(
                id,
                doc::concat(vec![
                    doc::if_break_in(id, doc::hardline(), doc::nil()),
                    docs[n - 1].clone(),
                ]),
            ),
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
    let head = seq(cx, &els[..open])?;
    let normal = doc::concat(vec![
        head.clone(),
        doc::lit(" "),
        shapes::block_between(cx, node, o, c, &style)?,
    ]);
    Ok(match simple_block(cx, node) {
        Some(b) => doc::conditional_group(vec![doc::concat(vec![head, doc::lit(" "), b]), normal]),
        None => normal,
    })
}

/// The tokens of a macro call or attribute: on one line, a blank after each comma and none before
/// it, the other blanks as the source has them; a tree on several lines or with comments stays.
fn token_tree(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let attr = node.parent().is_some_and(|p| p.kind() == k::ATTR);
    let call = node.parent().is_some_and(|p| p.kind() == k::MACRO_CALL);
    let text = node.text().to_string();
    let braces = text.starts_with('{');
    if (!attr && !call)
        || text.contains('\n')
        || braces
        || node.descendants_with_tokens().any(
            |e| matches!(&e, SyntaxElement::Token(t) if cx.grammar.has_tag(t.kind(), "comment")),
        )
    {
        return Ok(shapes::verbatim(cx, node));
    }
    let mut out = String::new();
    let mut prev: Option<SyntaxToken> = None;
    fn walk(
        cx: &FormatCtx<'_>,
        n: &SyntaxNode,
        attr: bool,
        out: &mut String,
        prev: &mut Option<SyntaxToken>,
    ) {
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
