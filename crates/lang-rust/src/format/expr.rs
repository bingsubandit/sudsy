//! Statements and expressions: `let`, calls and method chains, operators, `if`, `match`, closures.
//!
//! concept: none (glue: Rust expression productions on the shared document builders)

use super::list::{self, BASE};
use super::*;
use core_format::shapes::{self, BracketStyle, Part};
use core_syntax::SyntaxKind;

/// rustfmt's `fn_call_width` (and `array_width`) and `struct_lit_width`.
const CALL_WIDTH: usize = 60;
const STRUCT_WIDTH: usize = 18;
/// rustfmt's `attr_fn_like_width`.
const ATTR_WIDTH: usize = 70;
/// `single_line_if_else_max_width` and `single_line_let_else_max_width`.
const IF_ELSE_WIDTH: usize = 50;

pub(super) fn rule(cx: &FormatCtx<'_>, node: &SyntaxNode) -> Option<R> {
    Some(match node.kind() {
        k::BLOCK => block_expr(cx, node),
        k::TOKEN_TREE => token_tree(cx, node),
        k::META_LIST => meta_list(cx, node),
        k::PATH => return type_path(cx, node),
        k::LET_EXPR => let_rest(cx, node, &kids(cx, node)),
        k::LET_STMT => let_stmt(cx, node).map(|d| unfitting(cx, node, d, true)),
        k::EXPR_STMT => expr_stmt(cx, node).map(|d| unfitting(cx, node, d, false)),
        k::RET_TYPE => generic(cx, node).map(|d| d.clone().try_flattened().unwrap_or(d)),
        k::CLOSURE_PARAMS => closure_params(cx, node),
        k::ARG_LIST => args(cx, node),
        k::METHOD_CALL_EXPR | k::FIELD_EXPR | k::TRY_EXPR | k::AWAIT_EXPR => chain(cx, node),
        k::BINARY_EXPR => {
            shapes::binary_chain(cx, node, &shapes::BinaryPolicy::of(cx.options), &Operators)
        }
        k::ASSIGN_EXPR => assign_expr(cx, node),
        k::IF_EXPR => if_expr(cx, node),
        k::MATCH_EXPR | k::WHILE_EXPR | k::FOR_EXPR => headed(cx, node),
        k::MATCH_ARM_LIST => item::braced(cx, node),
        k::MATCH_ARM => arrow(cx, node, Some(k::FAT_ARROW), ARM_KEEP, Some(",")).map(|b| b.plain),
        k::CLOSURE_EXPR => arrow(cx, node, None, CLOSURE_KEEP, None).map(|b| b.plain),
        k::OR_PAT => or_pat(cx, node),
        k::RECORD_EXPR_FIELD_LIST | k::RECORD_PAT_FIELD_LIST => list::list(
            cx,
            &kids(cx, node),
            &BracketStyle {
                pad: true,
                cap: STRUCT_WIDTH,
                keep_trailing: inside_macro(node),
                ..BASE
            },
        ),
        k::TUPLE_EXPR | k::ARRAY_EXPR | k::TUPLE_TYPE | k::TUPLE_PAT | k::SLICE_PAT => {
            let expr = matches!(node.kind(), k::TUPLE_EXPR | k::ARRAY_EXPR);
            let els = kids(cx, node);
            let hug = if expr {
                Some(&HUG)
            } else if node.kind() == k::TUPLE_PAT {
                Some(&PAT_HUG)
            } else {
                None
            };
            let overflow = if let Some(hug) = hug {
                match shapes::list_overflow(cx, &shapes::list_items(&els), hug, false, &|n| {
                    arrow(cx, n, None, CLOSURE_KEEP, None).map(|b| b.block)
                }) {
                    Ok(o) => o,
                    Err(e) => return Some(Err(e)),
                }
            } else {
                None
            };
            let l = list::list_with(
                cx,
                &els,
                &BracketStyle {
                    single: !matches!(node.kind(), k::ARRAY_EXPR | k::SLICE_PAT)
                        && !node
                            .parent()
                            .is_some_and(|p| p.kind() == k::TUPLE_STRUCT_PAT),
                    cap: CALL_WIDTH,
                    nested: if expr { NESTED } else { &[] },
                    peel: if expr { PEEL } else { &[] },
                    keep_trailing: matches!(node.kind(), k::TUPLE_EXPR | k::ARRAY_EXPR)
                        && inside_macro(node),
                    short: matches!(node.kind(), k::ARRAY_EXPR).then_some(SHORT),
                    ..BASE
                },
                overflow,
            );
            if matches!(node.kind(), k::TUPLE_EXPR | k::ARRAY_EXPR) {
                l
            } else {
                alone(l)
            }
        }
        k::GENERIC_ARGS => alone(list::list(cx, &kids(cx, node), &BASE)),
        _ => return None,
    })
}

/// A path in the place of a type loses the `::` before its generic arguments (`Option::<u8>` is
/// `Option<u8>`); `None` for any other path.
fn type_path(cx: &FormatCtx<'_>, node: &SyntaxNode) -> Option<R> {
    let parent = node.parent()?;
    let after_colon = |n: &SyntaxNode| {
        n.prev_sibling_or_token()
            .is_some_and(|p| p.kind() == k::COLON || p.kind() == k::AS)
    };
    let in_type = match parent.kind() {
        k::TYPE_ALIAS
        | k::PARAM
        | k::RECORD_FIELD
        | k::TUPLE_FIELD
        | k::RET_TYPE
        | k::REF_TYPE
        | k::PTR_TYPE
        | k::SLICE_TYPE
        | k::ARRAY_TYPE
        | k::TUPLE_TYPE
        | k::PAREN_TYPE
        | k::GENERIC_ARGS => true,
        k::LET_STMT | k::CAST_EXPR => after_colon(node),
        _ => false,
    };
    let els = kids(cx, node);
    let at = els.len().checked_sub(2)?;
    if !(in_type && els[at].kind() == k::PATH_COLONS && els[at + 1].kind() == k::GENERIC_ARGS) {
        return None;
    }
    let mut kept = els.clone();
    kept.remove(at);
    Some(seq(cx, &kept))
}

/// A pattern or a type is laid out for itself: it breaks only when it does not fit on its line
/// without what follows.
fn alone(r: R) -> R {
    r.map(doc::fits_alone)
}

/// The right side prints with the comments that follow its tokens deferred.
struct Hooks;

impl shapes::AssignHooks for Hooks {
    /// A chain on the right starts on the operator's line when it does not fit below it.
    fn inline_binary(&self, _: &FormatCtx<'_>, _: &SyntaxNode) -> bool {
        true
    }

    fn right_doc(&self, cx: &FormatCtx<'_>, right: &SyntaxElement, _: shapes::AssignLayout) -> R {
        el(cx, right)
    }
}

/// `lhs op rhs` of the shared assignment layout (`assignment_layout: below`).
pub(super) fn assign(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    lhs: Doc,
    op: &str,
    rhs: &SyntaxElement,
) -> R {
    let a = shapes::Assign {
        node,
        left: lhs,
        op: doc::text(format!(" {op}")),
        op_token: None,
        right: Some(rhs),
        short_key: false,
    };
    shapes::assignment(cx, a, &shapes::AssignPolicy::of(cx.options), &Hooks)
}

fn let_stmt(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let all = kids(cx, node);
    let (lead, n) = lead(cx, node, &all)?;
    Ok(doc::concat(vec![lead, let_rest(cx, node, &all[n..])?]))
}

fn let_rest(cx: &FormatCtx<'_>, node: &SyntaxNode, els: &[SyntaxElement]) -> R {
    let Some(eq) = els.iter().position(|e| is_tok(e, "=")) else {
        return seq(cx, els);
    };
    let end = els.len() - usize::from(els.last().is_some_and(|e| is_tok(e, ";")));
    if eq + 1 >= end {
        return seq(cx, els);
    }
    let lhs = seq(cx, &els[..eq])?;
    let mut d = assign(cx, node, lhs, "=", &els[eq + 1])?;
    let else_parts = els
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
            let mut parts = vec![
                Part::Text(seq(cx, &els[..le]).ok()?),
                Part::Text(doc::lit(" ")),
                Part::Text(el(cx, w).ok()?),
                Part::Text(doc::lit(" ")),
                Part::Block(b.clone()),
            ];
            for e in &els[le + 1..] {
                parts.push(Part::Text(el(cx, e).ok()?));
            }
            Some(parts)
        });
    // (`else` stays behind a head that ends in closing brackets only, or on a head of one line;
    // else it stands on a line of its own, as the brace of an `if`)
    let id = doc::new_group_id();
    let mut head = vec![d];
    let mut tail = Vec::new();
    for e in &els[eq + 2..] {
        let part = el(cx, e)?;
        if e.kind() == k::LET_ELSE {
            tail.push(doc::if_break_in(id, doc::hardline(), doc::lit(" ")));
        } else if !is_tok(e, ";") {
            head.push(doc::lit(" "));
        }
        if tail.is_empty() {
            head.push(part);
        } else {
            tail.push(part);
        }
    }
    d = doc::concat(vec![
        doc::group_with_id(id, doc::concat(head)),
        doc::concat(tail),
    ]);
    Ok(match else_parts {
        Some(p) => shapes::one_line_compound(cx, p, &[k::EXPR_STMT], IF_ELSE_WIDTH, d),
        None => d,
    })
}

/// `return`, `break` and `continue` at the end of a block get their `;` unless the block is on
/// one line, or the block is the body of a match arm.
fn expr_stmt(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let d = generic(cx, node)?;
    Ok(shapes::terminator_when_broken(
        cx,
        node,
        d,
        &[k::RETURN_EXPR, k::BREAK_EXPR, k::CONTINUE_EXPR],
        &[k::MATCH_ARM],
    ))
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
            assign(cx, node, lhs, &text, r)
        }
        _ => generic(cx, node),
    }
}

/// The tokens of an operator chain print with their comments deferred.
struct Operators;

impl shapes::BinaryHooks for Operators {
    fn token(&self, cx: &FormatCtx<'_>, t: &SyntaxToken) -> Doc {
        tok(cx, t)
    }
}

/// rustfmt leaves a statement as the source has it when it cannot fit the line width.
fn unfitting(cx: &FormatCtx<'_>, node: &SyntaxNode, d: Doc, lead_apart: bool) -> Doc {
    let text = node.text().to_string();
    if text.len() < SOURCE_MIN {
        return d;
    }
    // (the comments in front of a `let` print on their own; those of other statements are in `d`)
    let skip = cx.first_token(node).filter(|_| lead_apart).map_or(0, |t| {
        usize::from(t.text_range().start() - node.text_range().start())
    });
    doc::fallback(text[skip..].trim(), d)
}

/// The statements shorter than this many bytes always fit.
const SOURCE_MIN: usize = 40;

/// `match x {`, `while c {`, `for p in x {`: the brace moves to a line of its own when the head
/// does not fit on one line.
fn headed(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    let (Some((body, head)), true) = (
        els.split_last(),
        els.first().is_some_and(
            |e| matches!(e, SyntaxElement::Token(t) if t.text().chars().all(char::is_alphabetic)),
        ),
    ) else {
        return generic(cx, node);
    };
    if head.len() < 2 {
        return generic(cx, node);
    }
    cx.with_held_leading(node, true, || {
        Ok(shapes::condition_head_with(
            el(cx, &head[0])?,
            seq(cx, &head[1..])?,
            el(cx, body)?,
            doc::closer_break(),
        ))
    })
}

/// `if cond {`: the brace moves to a line of its own when the condition does not fit on one line.
fn if_expr(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    // (an empty block of an `if` with an `else` keeps its closing brace on a line of its own)
    let has_else = els.iter().any(|e| is_tok(e, "else"));
    let d = shapes::conditional_chain(cx, &els, "if", "else", &|e| match e {
        SyntaxElement::Node(b)
            if has_else
                && b.kind() == k::BLOCK
                && kids(cx, b).len() == 2
                && !b.text().to_string().contains("//")
                && !b.text().to_string().contains("/*") =>
        {
            Ok(doc::concat(vec![
                doc::lit("{"),
                doc::hardline(),
                doc::lit("}"),
            ]))
        }
        _ => el(cx, e),
    })?;
    // (style edition two puts an `if` on one line also as a statement or the end of a block)
    let two = matches!(style_edition(cx.options), StyleEdition::Two);
    let sub = !node.parent().is_some_and(|p| {
        p.kind() == k::IF_EXPR || (!two && matches!(p.kind(), k::EXPR_STMT | k::BLOCK))
    });
    if let (true, [i, c, SyntaxElement::Node(a), e, SyntaxElement::Node(b)]) = (sub, els.as_slice())
        && is_tok(i, "if")
        && is_tok(e, "else")
        && a.kind() == k::BLOCK
        && b.kind() == k::BLOCK
        && let Ok(cond) = el(cx, c)
    {
        let parts = vec![
            Part::Text(doc::lit("if ")),
            Part::Text(cond),
            Part::Text(doc::lit(" ")),
            Part::Block(a.clone()),
            Part::Text(doc::lit(" else ")),
            Part::Block(b.clone()),
        ];
        return Ok(shapes::one_line_compound(
            cx,
            parts,
            &[k::EXPR_STMT],
            IF_ELSE_WIDTH,
            d,
        ));
    }
    Ok(d)
}

/// Bodies that stay on the line of the arm's `=>`.
const ARM_KEEP: &[SyntaxKind] = &[
    k::MATCH_EXPR,
    k::BLOCK,
    k::LOOP_EXPR,
    k::CLOSURE_EXPR,
    k::ARRAY_EXPR,
    k::CALL_EXPR,
    k::METHOD_CALL_EXPR,
    k::MACRO_CALL,
    k::STRUCT_EXPR,
    k::TUPLE_EXPR,
];

/// Bodies that stay on the line of the closure's head.
const CLOSURE_KEEP: &[SyntaxKind] = &[k::MATCH_EXPR, k::LOOP_EXPR, k::STRUCT_EXPR];

/// The last arguments that hug the opening parenthesis while their own lines break.
const HUG: shapes::HugKinds<'static> = shapes::HugKinds {
    last: &[k::BLOCK],
    sole: &[
        k::MATCH_EXPR,
        k::IF_EXPR,
        k::LOOP_EXPR,
        k::WHILE_EXPR,
        k::FOR_EXPR,
        k::CALL_EXPR,
        k::MACRO_CALL,
        k::TUPLE_EXPR,
        k::ARRAY_EXPR,
        k::STRUCT_EXPR,
    ],
    sole_calls: &[k::METHOD_CALL_EXPR],
    arrow: Some(k::CLOSURE_EXPR),
    wrappers: PEEL,
};

/// What hugs in the arguments of a macro: a chain of calls too.
const MACRO_HUG: shapes::HugKinds<'static> = shapes::HugKinds {
    sole: &[
        k::MATCH_EXPR,
        k::IF_EXPR,
        k::LOOP_EXPR,
        k::WHILE_EXPR,
        k::FOR_EXPR,
        k::CALL_EXPR,
        k::MACRO_CALL,
        k::TUPLE_EXPR,
        k::ARRAY_EXPR,
        k::STRUCT_EXPR,
        k::METHOD_CALL_EXPR,
    ],
    ..HUG
};

/// What hugs in a tuple pattern: a struct or tuple struct pattern.
const PAT_HUG: shapes::HugKinds<'static> = shapes::HugKinds {
    last: &[k::RECORD_PAT, k::TUPLE_STRUCT_PAT],
    sole: &[],
    sole_calls: &[],
    arrow: None,
    wrappers: &[],
};

const PEEL: &[SyntaxKind] = &[k::REF_EXPR, k::TRY_EXPR, k::UNARY_EXPR, k::CAST_EXPR];

/// An item that is a call inside a call counts whole against `fn_call_width`.
const NESTED: &[SyntaxKind] = &[k::CALL_EXPR, k::MACRO_CALL];

/// rustfmt's `short_array_element_width_threshold`, and the items that fill the lines: a name, a
/// literal, or those behind a reference, a field, an index, an operator or a cast.
const SHORT: shapes::Short = shapes::Short {
    width: 10,
    simple: shapes::Simplicity {
        leaves: &[
            k::IDENTIFIER,
            k::INTEGER,
            k::FLOAT,
            k::STRING,
            k::RAW_STRING,
            k::CHAR,
            k::BOOLEAN,
            k::SELF_VALUE,
        ],
        wrappers: &[
            k::REF_EXPR,
            k::UNARY_EXPR,
            k::FIELD_EXPR,
            k::INDEX_EXPR,
            k::CAST_EXPR,
            k::TRY_EXPR,
        ],
    },
};

/// The macros whose format string follows this many arguments (rustfmt's table).
const FORMAT_MACROS: &[(&str, usize)] = &[
    ("eprint!", 0),
    ("eprintln!", 0),
    ("format!", 0),
    ("format_args!", 0),
    ("print!", 0),
    ("println!", 0),
    ("panic!", 0),
    ("unreachable!", 0),
    ("debug!", 0),
    ("error!", 0),
    ("info!", 0),
    ("warn!", 0),
    ("assert!", 1),
    ("debug_assert!", 1),
    ("write!", 1),
    ("writeln!", 1),
    ("assert_eq!", 2),
    ("assert_ne!", 2),
    ("debug_assert_eq!", 2),
    ("debug_assert_ne!", 2),
];

/// Does rustfmt format `node` as the argument of a macro (the separators of the source stay)? The
/// contents of a `vec!` that is no argument of another macro are formatted as plain code.
fn inside_macro(node: &SyntaxNode) -> bool {
    let calls: Vec<SyntaxNode> = node
        .ancestors()
        .filter(|p| p.kind() == k::MACRO_CALL)
        .collect();
    let mut inside = false;
    for call in calls.iter().rev() {
        let forced = first_text(call).is_some_and(|n| n == "vec");
        inside = !(forced && !inside);
    }
    inside
}

/// The name the arguments of `node` (an `ArgList`) belong to: a callee, a method or a macro.
fn callee_text(node: &SyntaxNode) -> Option<String> {
    let parent = node.parent()?;
    match parent.kind() {
        k::MACRO_CALL => Some(format!("{}!", first_text(&parent)?)),
        k::METHOD_CALL_EXPR => {
            let mut prev = node.prev_sibling_or_token();
            while let Some(p) = &prev
                && p.kind() != k::DOT
            {
                prev = p.prev_sibling_or_token();
            }
            let dot = prev?;
            let mut text = String::new();
            let mut cur = dot.next_sibling_or_token();
            while let Some(c) = cur {
                if c.text_range().start() >= node.text_range().start() {
                    break;
                }
                text.push_str(&c.to_string());
                cur = c.next_sibling_or_token();
            }
            Some(format!(".{}", text.trim()))
        }
        k::CALL_EXPR => first_text(&parent),
        _ => None,
    }
}

/// The text of the first child that is not blank (the callee, past the trivia before it).
fn first_text(node: &SyntaxNode) -> Option<String> {
    node.children_with_tokens()
        .map(|c| c.to_string().trim().to_string())
        .find(|t| !t.is_empty() && !t.starts_with("//") && !t.starts_with("/*"))
}

fn arrow(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    arrow: Option<SyntaxKind>,
    keep: &'static [SyntaxKind],
    separator: Option<&'static str>,
) -> Result<shapes::Braced, FormatError> {
    let guard_group = (separator.is_some() && node.children().any(|c| c.kind() == k::MATCH_GUARD))
        .then(doc::new_group_id);
    let style = shapes::BracedStyle {
        head_group: guard_group,
        keep,
        separator,
        next_line_first: separator.is_some(),
        head_alone: separator.is_some(),
        keep_block: Some(k::RET_TYPE),
        bare: if separator.is_some() {
            &[k::MACRO_CALL]
        } else {
            &[]
        },
        always: &[k::MATCH_EXPR, k::LOOP_EXPR],
        hugged: Some(&|body: &SyntaxElement| {
            let SyntaxElement::Node(n) = body else {
                return Ok(None);
            };
            if !matches!(
                n.kind(),
                k::METHOD_CALL_EXPR | k::FIELD_EXPR | k::TRY_EXPR | k::AWAIT_EXPR
            ) {
                return Ok(None);
            }
            // (a chain after the head does not start a line, so its short head stays alone)
            let before = HUGGED.with(|h| h.replace(Some(n.text_range())));
            let d = el(cx, body);
            HUGGED.with(|h| h.set(before));
            d.map(Some)
        }),
    };
    let print = |els: &[SyntaxElement]| {
        let (lead, n) = super::lead(cx, node, els)?;
        let els = &els[n..];
        // (a head with a guard: the guard goes below the pattern when the head does not fit one line)
        let split = guard_group.and_then(|id| {
            let g = els.iter().position(|e| e.kind() == k::MATCH_GUARD)?;
            Some((id, g))
        });
        let Some((id, g)) = split else {
            return Ok(doc::concat(vec![lead, seq(cx, els)?]));
        };
        let guard = doc::indent(doc::concat(vec![doc::line(), el(cx, &els[g])?]));
        let tail = seq(cx, &els[g + 1..])?;
        Ok(doc::concat(vec![
            lead,
            seq(cx, &els[..g])?,
            doc::group_with_id(id, doc::concat(vec![guard, doc::lit(" "), tail])),
        ]))
    };
    match shapes::braced_arrow(cx, node, &print, arrow, &style)? {
        Some(b) => Ok(b),
        None => {
            let d = generic(cx, node)?;
            Ok(shapes::Braced {
                plain: d.clone(),
                block: d,
            })
        }
    }
}

/// `a | b | c`: on one line when it fits, else one alternative per line with the `|` in front (the
/// lines of the pattern of a match arm stand at its indentation).
fn or_pat(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    let mut parts = Vec::new();
    let mut first = true;
    let mut bar = false;
    for e in &els {
        if is_tok(e, "|") {
            if first {
                parts.push(doc::lit("| "));
            } else if matches!(e, SyntaxElement::Token(t) if core_format::comments::token_has_comments(cx.grammar, t))
            {
                // (a comment after the bar: the bar stays at the end of its line)
                parts.push(doc::lit(" "));
                parts.push(el(cx, e)?);
            } else {
                bar = true;
            }
            continue;
        }
        if !first {
            parts.push(doc::line());
            if bar {
                parts.push(doc::lit("| "));
            }
        }
        bar = false;
        parts.push(el(cx, e)?);
        first = false;
    }
    // (rustfmt fills alternatives that are all short; else one per line when they do not fit)
    let short = |t: &str| {
        t.len() <= 7
            || t.len() <= 20 && !t.contains(['(', '{', '[', '@', '\n']) && !t.starts_with('&')
    };
    let commented = els.iter().any(|e| {
        matches!(e, SyntaxElement::Token(t) if core_format::comments::token_has_comments(cx.grammar, t))
    });
    let simple = !commented
        && els
            .iter()
            .filter(|e| !is_tok(e, "|"))
            .all(|e| short(&e.to_string()));
    let body = if simple {
        let mut items = Vec::new();
        let mut cur = Vec::new();
        for p in parts {
            if matches!(p, doc::Doc::Line) {
                items.push(doc::concat(std::mem::take(&mut cur)));
                items.push(p);
            } else {
                cur.push(p);
            }
        }
        items.push(doc::concat(cur));
        doc::fill(items)
    } else {
        doc::group(doc::concat(parts))
    };
    let arm = node.parent().is_some_and(|p| p.kind() == k::MATCH_ARM);
    Ok(if arm { body } else { doc::indent(body) })
}

/// `|a, b|`: a blank after each comma, none inside the bars.
fn closure_params(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let mut parts = Vec::new();
    for e in &kids(cx, node) {
        parts.push(el(cx, e)?);
        if is_tok(e, ",") {
            parts.push(doc::lit(" "));
        }
    }
    Ok(doc::concat(parts))
}

/// Is the only argument a macro call of an object (`json!({..})`)? rustfmt cannot read it as
/// expressions and leaves it as written: it has no width of its own.
fn verbatim_sole(args: &SyntaxNode) -> bool {
    let mut nodes = args.children();
    matches!((nodes.next(), nodes.next()), (Some(m), None)
    if m.kind() == k::MACRO_CALL && m.children().any(|c| {
        c.kind() == k::TOKEN_TREE
            && c.text().to_string().trim_start_matches('(').trim_start().starts_with('{')
    }))
}

/// The arguments of a call: on one line within `fn_call_width`, the last one (a closure or a
/// block) running over the lines, or one per line.
fn args(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    let callee = callee_text(node);
    let style = BracketStyle {
        cap: CALL_WIDTH,
        keep_trailing: inside_macro(node),
        nested: if verbatim_sole(node) {
            &[k::CALL_EXPR]
        } else {
            NESTED
        },
        peel: PEEL,
        short: Some(SHORT),
        special: callee
            .as_deref()
            .and_then(|c| FORMAT_MACROS.iter().find(|(m, _)| *m == c))
            .map(|(_, n)| *n),
        ..BASE
    };
    let combine =
        callee.is_some_and(|c| c.len() < cx.options.uint(core_config::opt::INDENT_SIZE, 4));
    let its = shapes::list_items(&els);
    let hug = if node.parent().is_some_and(|p| p.kind() == k::MACRO_CALL) {
        &MACRO_HUG
    } else {
        &HUG
    };
    let overflow = shapes::list_overflow(cx, &its, hug, combine, &|n| {
        arrow(cx, n, None, CLOSURE_KEEP, None).map(|b| b.block)
    })?;
    list::list_with(cx, &els, &style, overflow)
}

thread_local! {
    /// The chain that is printed behind the head of an arm or a closure.
    static HUGGED: std::cell::Cell<Option<core_syntax::TextRange>> = const { std::cell::Cell::new(None) };
}

/// A chain of Rust: its tokens print with their comments deferred, and a short head keeps its links
/// only as a whole statement.
struct Links<'a>(&'a FormatCtx<'a>);

impl shapes::ChainHooks for Links<'_> {
    fn element(&self, e: &SyntaxElement, _: bool) -> Option<R> {
        Some(el(self.0, e))
    }

    fn statement(&self, chain: &SyntaxNode) -> bool {
        if HUGGED.with(|h| h.get()) == Some(chain.text_range()) {
            return false;
        }
        // (a chain that is not at the start of a line keeps its head alone: the printer asks)
        true
    }
}

fn chain(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let d = shapes::call_chain(cx, node, &shapes::ChainPolicy::of(cx.options), &Links(cx))?;
    // (rustfmt counts the `?` that ends a chain of calls twice against the width of its line)
    let calls = node
        .children()
        .next()
        .is_some_and(|c| c.kind() == k::METHOD_CALL_EXPR);
    Ok(if node.kind() == k::TRY_EXPR && calls {
        doc::concat(vec![d, doc::reserve(TRY_EXTRA)])
    } else {
        d
    })
}

/// The columns more that a `?` ending a chain takes.
const TRY_EXTRA: usize = 2;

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
    Ok(shapes::one_statement_or_block(
        cx,
        node,
        &[k::EXPR_STMT],
        head,
        normal,
    ))
}

/// The items of an attribute's list: one line within `attr_fn_like_width`, else one per line, with
/// no separator after the last (`derive` lists keep it).
fn meta_list(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let derive = node
        .parent()
        .and_then(|p| p.first_token())
        .is_some_and(|t| t.text() == "derive");
    let els = kids(cx, node);
    let overflow = shapes::list_overflow(cx, &shapes::list_items(&els), &META_HUG, false, &|_| {
        Err(FormatError::Shape(String::new()))
    })?;
    list::list_with(
        cx,
        &els,
        &BracketStyle {
            cap: if derive { 0 } else { ATTR_WIDTH },
            no_trailing: !derive,
            ..BASE
        },
        overflow,
    )
}

/// The only item of an attribute's list that is a list itself hugs the parentheses.
const META_HUG: shapes::HugKinds<'static> = shapes::HugKinds {
    last: &[],
    sole: &[k::META_ITEM],
    sole_calls: &[],
    arrow: None,
    wrappers: &[],
};

/// The tokens of an attribute: on one line, a blank after each comma and none before it, the
/// other blanks as the source has them; a tree on several lines or with comments stays. The
/// tokens of a macro call that are no expressions stay as the source has them.
fn token_tree(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let attr = node.parent().is_some_and(|p| p.kind() == k::ATTR);
    if attr && node.children().any(|c| c.kind() == k::META_ITEM) {
        return seq(cx, &kids(cx, node));
    }
    let spacing = shapes::TokenSpacing {
        closers: &[")", "]", ","],
        openers: &["(", "["],
        blank_after: &[","],
        blank_around: &["="],
    };
    Ok(attr
        .then(|| shapes::spaced_tokens(cx, node, &spacing))
        .flatten()
        .unwrap_or_else(|| shapes::verbatim(cx, node)))
}
