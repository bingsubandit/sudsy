//! The body of a lambda or a switch rule after its arrow: a block stays on the line of the head
//! (or is left to the caller), any other body goes on the next line, indented, when it does not
//! fit; a comment after the arrow puts the body on the next line.
//!
//! concept: assignment-layout
//! what: The head, the arrow and the body of a lambda or a switch rule.
//! tools: google-java-format lambdas and switch rules, C# lambda bodies

use super::Doc;
use crate::FormatCtx;
use crate::doc;
use crate::error::FormatError;
use crate::seq;
use core_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

/// The options of [`arrow_body`].
pub struct ArrowStyle {
    /// Indentation levels the body moves in below the head.
    pub levels: usize,
    /// The line break in front of the body sits in a group of its own: the body stays on the
    /// line of the head when it fits there, whatever the head does.
    pub own_group: bool,
    /// A block body follows the head on its line; else a block body is the caller's (`None`).
    pub hug_block: bool,
}

/// `head arrow body` (`node`'s children; `arrow` the kind of the arrow token): `print` lays out a
/// run of the children. `None`: the node has no arrow or no body, or has a block body that the
/// style leaves to the caller; the caller lays it out its own way.
pub fn arrow_body(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    print: &dyn Fn(&[SyntaxElement]) -> Result<Doc, FormatError>,
    arrow: SyntaxKind,
    style: &ArrowStyle,
) -> Result<Option<Doc>, FormatError> {
    let els = seq::kids(cx, node);
    let at = els.iter().position(|e| e.kind() == arrow);
    let Some((at, body)) = at
        .map(|i| (i, &els[i + 1..]))
        .filter(|(_, b)| !b.is_empty())
    else {
        return Ok(None);
    };
    let head = print(&els[..=at])?;
    if cx.grammar.has_tag(body[0].kind(), "block") {
        return if style.hug_block {
            Ok(Some(doc::concat(vec![head, doc::lit(" "), print(body)?])))
        } else {
            Ok(None)
        };
    }
    let broken = seq::last(cx, &els[at]).is_some_and(|t| seq::line_comment_after(cx, &t));
    let sep = if broken { doc::hardline() } else { doc::line() };
    let moved = doc::concat(vec![sep, print(body)?]);
    let moved = if style.own_group {
        doc::group(moved)
    } else {
        moved
    };
    let body = (0..style.levels).fold(moved, |d, _| doc::indent(d));
    Ok(Some(doc::group(doc::concat(vec![head, body]))))
}

impl Braced {
    /// The form of the arrow `node`: the block form when its call that hugs it marked it
    /// ([`FormatCtx::with_block_form`]), the plain one otherwise.
    pub fn of(self, cx: &FormatCtx<'_>, node: &SyntaxNode) -> Doc {
        if cx.is_block_form(node.text_range()) {
            self.block
        } else {
            self.plain
        }
    }
}

/// The options of [`braced_arrow`].
pub struct BracedStyle {
    /// Bodies of these kinds stay on the head's line as they are (they lay out their own lines).
    pub keep: &'static [SyntaxKind],
    /// A separator printed after a body that stays on the head's line (the source's token is
    /// kept, one is added when the source has none): the `,` after a match arm.
    pub separator: Option<&'static str>,
    /// A body that does not fit on the head's line but fits on one line in braces goes into
    /// braces, even where a kept body could run over the lines.
    pub next_line_first: bool,
    /// The head is laid out on its own: a body that is not kept stays behind the last line of a
    /// head that spans lines when it fits there.
    pub head_alone: bool,
    /// A head with a child of this kind (a match guard) puts it below the rest of the head when
    /// the head does not fit one line; the body then goes in braces under it, the opening brace on
    /// a line of its own (`head_alone`).
    pub guard: Option<SyntaxKind>,
    /// A head with a child of this kind (a closure's return type) keeps its block body.
    pub keep_block: Option<SyntaxKind>,
    /// A block whose only statement is an expression of one of these kinds (a macro call, which
    /// the source reads as a statement) keeps its braces.
    pub bare: &'static [SyntaxKind],
    /// Bodies of these kinds (a `match`) stay on the head's line however their own head breaks.
    pub always: &'static [SyntaxKind],
    /// A kept body of one of these kinds (a chain) prints behind the head on its line: its short
    /// head stays alone ([`FormatCtx::with_hugged`]).
    pub hug_chains: &'static [SyntaxKind],
    /// A body of one of these kinds (an `if` that has an `else`) prints as the statement of the
    /// block when it moves into braces ([`FormatCtx::with_statement`]).
    pub statement: &'static [SyntaxKind],
}

/// An arrow with a body that is laid out two ways.
pub struct Braced {
    /// The arrow as it stands: the body moves into braces when it does not fit.
    pub plain: Doc,
    /// The body in braces on lines of its own (what a last argument that hugs prints).
    pub block: Doc,
}

/// `head arrow body` where a body that does not fit goes into braces instead of the next line:
/// `head {` the body indented `}`. `arrow`: the kind of the arrow token, or `None` when the last
/// child is the body (a closure). A body that is a block follows the head as it is. `None`: the
/// node has no body.
pub fn braced_arrow(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    print: &dyn Fn(&[SyntaxElement]) -> Result<Doc, FormatError>,
    arrow: Option<SyntaxKind>,
    style: &BracedStyle,
) -> Result<Option<Braced>, FormatError> {
    let els = seq::kids(cx, node);
    let (head, body, rest) = match arrow {
        Some(a) => {
            let Some(at) = els.iter().position(|e| e.kind() == a) else {
                return Ok(None);
            };
            let Some(body) = els.get(at + 1) else {
                return Ok(None);
            };
            (&els[..=at], body, &els[at + 2..])
        }
        None => {
            let Some((body, head)) = els.split_last() else {
                return Ok(None);
            };
            (head, body, &[][..])
        }
    };
    let guard_at = style
        .guard
        .and_then(|g| head.iter().position(|e| e.kind() == g));
    let head_group = guard_at.map(|_| doc::new_group_id());
    let head = match (guard_at, head_group) {
        (Some(g), Some(id)) => doc::concat(vec![
            print(&head[..g])?,
            doc::group_with_id(
                id,
                doc::concat(vec![
                    doc::indent(doc::concat(vec![doc::line(), print(&head[g..=g])?])),
                    doc::lit(" "),
                    print(&head[g + 1..])?,
                ]),
            ),
        ]),
        _ => print(head)?,
    };
    let sole = sole_expression(cx, body, style.bare);
    let keeps = style
        .keep_block
        .is_some_and(|k| els.iter().any(|e| e.kind() == k));
    let unwrapped = if keeps { None } else { sole.clone() };
    let body = unwrapped.as_ref().unwrap_or(body);
    let mut printed = print(std::slice::from_ref(body))?;
    if let (true, Some(SyntaxElement::Node(expr))) = (keeps, &sole) {
        // (a kept block that holds one expression stays on the line when the expression fits)
        let inner = cx.with_statement(expr.text_range(), || {
            print(std::slice::from_ref(&SyntaxElement::Node(expr.clone())))
        })?;
        printed = doc::group(doc::concat(vec![
            doc::lit("{"),
            doc::indent(doc::concat(vec![doc::line(), inner])),
            doc::line(),
            doc::lit("}"),
        ]));
    }
    let sep = match style.separator {
        Some(sep) => match rest.iter().find(|e| seq::is_tok(e, sep)) {
            Some(SyntaxElement::Token(t)) => match cx.trailing_comments_doc_free(t) {
                Doc::Nil => print(std::slice::from_ref(&SyntaxElement::Token(t.clone())))?,
                comments => doc::concat(vec![doc::lit(sep), comments]),
            },
            Some(t) => print(std::slice::from_ref(t))?,
            None => doc::lit(sep),
        },
        None => Doc::Nil,
    };
    if cx.grammar.has_tag(body.kind(), "block") {
        // (a block with words in front of its brace, `unsafe { .. }`, takes the separator)
        let plain = body
            .as_node()
            .and_then(|n| {
                n.descendants_with_tokens().find_map(|e| match e {
                    SyntaxElement::Token(t) if !cx.grammar.is_trivia(t.kind()) => Some(t),
                    _ => None,
                })
            })
            .is_none_or(|t| t.text() == "{");
        // (the separator the printer drops leaves its comment behind)
        let left = style
            .separator
            .and_then(|sep| rest.iter().find(|e| seq::is_tok(e, sep)))
            .and_then(|e| match e {
                SyntaxElement::Token(t) => Some(cx.trailing_comments_doc(t)),
                SyntaxElement::Node(_) => None,
            });
        let gap = match head_group {
            Some(id) => doc::if_break_in(id, doc::hardline(), doc::lit(" ")),
            None => doc::lit(" "),
        };
        let d = doc::concat(vec![
            head,
            gap,
            printed,
            if plain { Doc::Nil } else { sep },
            left.unwrap_or(Doc::Nil),
        ]);
        return Ok(Some(Braced {
            plain: d.clone(),
            block: d,
        }));
    }
    let kept = style.keep.contains(&body.kind());
    let on_head = match body {
        SyntaxElement::Node(n) if kept && style.hug_chains.contains(&n.kind()) => {
            cx.with_hugged(n.text_range(), || print(std::slice::from_ref(body)))?
        }
        _ => printed.clone(),
    };
    let as_statement = style.statement.contains(&body.kind());
    let inner = match body {
        SyntaxElement::Node(n) if as_statement => {
            cx.with_statement(n.text_range(), || print(std::slice::from_ref(body)))?
        }
        _ => printed.clone(),
    };
    let one_line = printed.clone().try_flattened();
    let with = |body: Doc| doc::concat(vec![head.clone(), doc::lit(" "), body, sep.clone()]);
    let braced = |body: Doc| {
        doc::concat(vec![
            head.clone(),
            doc::lit(" {"),
            doc::indent(doc::concat(vec![doc::suffix_inside(), doc::hardline(), body])),
            doc::hardline(),
            doc::lit("}"),
        ])
    };
    let always = style.always.contains(&body.kind());
    let block = if always {
        with(printed.clone())
    } else {
        braced(inner.clone())
    };
    // (a body that is not kept on the head's line stays there only when it is one line)
    let hug = if always {
        with(printed.clone())
    } else if kept {
        doc::conditional_group(vec![
            with(on_head.clone().broken_tail()),
            with(doc::group_broken(on_head.clone())),
            block.clone(),
        ])
    } else {
        block.clone()
    };
    let moved = match (&one_line, style.next_line_first && !as_statement) {
        (Some(flat), true) => {
            let width = flat.flat_width().unwrap_or(usize::MAX);
            doc::fits_below(1, width, braced(flat.clone()), hug)
        }
        _ => hug,
    };
    let plain = if style.head_alone {
        // (the head is laid out on its own; the body follows its last line: on it when it fits,
        // else in braces, or as the hugged form of a kept body)
        let tail = |body: Doc| doc::concat(vec![doc::lit(" "), body, sep.clone()]);
        let braced_tail = |body: Doc| {
            doc::concat(vec![
                doc::lit(" {"),
                doc::indent(doc::concat(vec![doc::suffix_inside(), doc::hardline(), body])),
                doc::hardline(),
                doc::lit("}"),
            ])
        };
        let hug = if always {
            tail(printed.clone())
        } else if kept {
            doc::conditional_group(vec![
                tail(on_head.clone().broken_tail()),
                tail(doc::group_broken(on_head.clone())),
                braced_tail(inner.clone()),
            ])
        } else {
            braced_tail(inner.clone())
        };
        let moved = match (&one_line, style.next_line_first && !as_statement) {
            (Some(flat), true) => {
                let width = flat.flat_width().unwrap_or(usize::MAX);
                doc::fits_below(1, width, braced_tail(flat.clone()), hug)
            }
            _ => hug,
        };
        let rest = match one_line {
            Some(flat) => {
                let w = flat
                    .flat_width()
                    .unwrap_or(usize::MAX)
                    .saturating_add(1 + sep.flat_width().unwrap_or(0));
                doc::fits_at_cursor_line(w, tail(flat), moved)
            }
            None => moved,
        };
        let rest = match head_group {
            Some(id) => doc::if_break_in(
                id,
                doc::concat(vec![
                    doc::hardline(),
                    doc::lit("{"),
                    doc::indent(doc::concat(vec![doc::hardline(), inner.clone()])),
                    doc::hardline(),
                    doc::lit("}"),
                ]),
                rest,
            ),
            None => rest,
        };
        let head = if head_group.is_some() {
            head.clone()
        } else {
            doc::fits_alone(head.clone())
        };
        doc::concat(vec![head, doc::fits_stop(), rest])
    } else {
        match one_line {
            Some(flat) => doc::conditional_group(vec![with(flat), moved]),
            None => moved,
        }
    };
    Ok(Some(Braced { plain, block }))
}

/// The expression of a block body that holds nothing else (no `;`, no comment, no other
/// statement), looked through blocks inside blocks.
fn sole_expression(
    cx: &FormatCtx<'_>,
    body: &SyntaxElement,
    bare: &[SyntaxKind],
) -> Option<SyntaxElement> {
    let mut cur = None;
    let mut at = body.clone();
    while let SyntaxElement::Node(block) = &at {
        let comment = block.descendants_with_tokens().any(|t| {
            matches!(&t, SyntaxElement::Token(t) if cx.grammar.is_trivia(t.kind()) && !t.text().trim().is_empty())
        });
        // (the first token that is no trivia: a block that follows a line break holds the blanks in front of it)
        let plain = block
            .descendants_with_tokens()
            .find_map(|e| match e {
                SyntaxElement::Token(t) if !cx.grammar.is_trivia(t.kind()) => Some(t),
                _ => None,
            })
            .is_some_and(|t| t.text() == "{");
        let mut kids = block.children();
        let (false, true, true, Some(stmt), None) = (
            comment,
            cx.grammar.has_tag(block.kind(), "block"),
            plain,
            kids.next(),
            kids.next(),
        ) else {
            break;
        };
        let next = if cx.grammar.has_tag(stmt.kind(), "block") {
            SyntaxElement::Node(stmt)
        } else {
            let mut parts = stmt.children_with_tokens().filter(
                |e| !matches!(e, SyntaxElement::Token(t) if cx.grammar.is_trivia(t.kind())),
            );
            let (Some(e), None) = (parts.next(), parts.next()) else {
                break;
            };
            if bare.contains(&e.kind()) {
                break;
            }
            e
        };
        cur = Some(next.clone());
        at = next;
    }
    cur
}
