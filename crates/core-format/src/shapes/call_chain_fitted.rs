//! The `fitted` style of a member chain (rustfmt): the links stay on the line of the head while
//! they fit within a width of their own (`member_chain_width`); a chain that does not fit puts
//! every link on a line of its own below the head, unless each fits on one line and the last may
//! run over the lines. A short head of a statement keeps its first links. A `?` after a link is
//! part of that link.
//!
//! concept: member-chain-fitted
//! what: Fitted style of a member chain: links within a width on the head's line, else one per line.
//! tools: rustfmt chains
//! reads: option:member_chain_style, option:member_chain_width, option:member_chain_short_head

use super::{ChainHooks, ChainPolicy, Link, Walk};
use crate::FormatError;
use crate::doc::{self, Doc};
use core_syntax::{SyntaxElement, SyntaxNode};

/// The links as documents: a postfix operator (`?`) joins the link before it, or the head.
fn link_docs(
    w: &Walk<'_>,
    head: Doc,
    links: &[Link],
) -> Result<(Doc, Vec<(Doc, bool)>), FormatError> {
    let mut head = head;
    let mut out: Vec<(Doc, bool)> = Vec::new();
    for l in links {
        let d = w.link_text(l, false, false)?;
        match (l.postfix, out.last_mut()) {
            (true, Some((prev, _))) => *prev = doc::concat(vec![prev.clone(), d]),
            (true, None) => head = doc::concat(vec![head, d]),
            _ => out.push((d, l.call)),
        }
    }
    Ok((head, out))
}

pub(super) fn fitted(
    w: &Walk<'_>,
    node: &SyntaxNode,
    head: &SyntaxElement,
    lead: Vec<Doc>,
    links: &[Link],
    policy: &ChainPolicy,
    hooks: &dyn ChainHooks,
) -> Result<Doc, FormatError> {
    let mut lead = lead;
    lead.push(w.element(head, false)?);
    // (a `?` after the last link counts twice against the width, as in rustfmt)
    let tries = links.iter().rev().take_while(|l| l.postfix).count();
    let (parent, links) = link_docs(w, doc::concat(lead), links)?;
    let calls = links.iter().filter(|(_, c)| *c).count();
    let docs: Vec<Doc> = links.into_iter().map(|(d, _)| d).collect();
    if docs.is_empty() {
        return Ok(parent);
    }
    if calls == 0 {
        // (links that are no calls follow the head, each on a line of its own when it spans lines)
        let id = doc::new_group_id();
        let broken = docs.iter().flat_map(|d| [doc::line(), d.clone()]).collect();
        return Ok(doc::concat(vec![
            doc::group_with_id(id, parent),
            doc::if_break_in(id, doc::concat(broken), doc::concat(docs)),
        ]));
    }
    // A short head of a line keeps the first links.
    let mut take = 0;
    let mut merged = parent.clone();
    if hooks.statement(node) && !w.cx.is_hugged(node.text_range()) {
        let mut width = parent.flat_width().unwrap_or(usize::MAX);
        while take < docs.len() && width <= policy.short_head {
            width = width.saturating_add(docs[take].flat_width().unwrap_or(usize::MAX));
            merged = doc::concat(vec![merged, docs[take].clone()]);
            take += 1;
        }
    }
    let plain = layout(parent, &docs, 0, tries, policy);
    if take == 0 {
        return Ok(plain);
    }
    Ok(doc::at_line_start(
        layout(merged, &docs, take, tries, policy),
        plain,
    ))
}

/// A last link whose arguments take this many lines stays on the line of the links before it.
const OVERFLOW_LINES: usize = 5;

/// The links after the first `take` ones, below the head `parent` (which holds those).
fn layout(parent: Doc, docs: &[Doc], take: usize, tries: usize, policy: &ChainPolicy) -> Doc {
    let all = docs.len();
    let docs = &docs[take..];
    let n = docs.len();
    if n == 0 {
        return parent;
    }
    // A head that spans lines (a call, a block, a literal) gets the links on lines of their own
    // at its indentation.
    let head_id = doc::new_group_id();
    let head_width = parent.flat_width().unwrap_or(0);
    let parent = doc::group_with_id(head_id, parent);
    let broken = doc::concat(docs.iter().flat_map(|d| [doc::line(), d.clone()]).collect());
    let flats: Option<Vec<Doc>> = docs.iter().map(|d| d.clone().try_flattened()).collect();
    let widths: Option<Vec<usize>> = flats
        .as_ref()
        .and_then(|f| f.iter().map(Doc::flat_width).collect());
    // Links that are all one line: on the line of the head when they fit (within the width),
    // else one per line when each fits, else the last one runs over the lines.
    if let (Some(flats), Some(ws)) = (flats, widths) {
        let widest = ws.iter().copied().max().unwrap_or(0);
        let before_last: usize = ws[..n - 1].iter().sum();
        let overflow_ok =
            n == 1 || head_width + before_last + docs[n - 1].hugged_head_width() <= policy.width;
        let lines = |ds: &[Doc]| {
            doc::indent(doc::concat(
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
        // (a last link that takes at least `OVERFLOW_LINES` lines stays on the head's line rather
        // than moving below it)
        let below = doc::fits_below(1, widest, lines(&flats), otherwise.clone());
        let below = if overflow_ok && docs[n - 1].tail_lines() >= OVERFLOW_LINES {
            // (when the links fit the rest of the line the last one is no overflow: it is one line)
            let all_flat = ws.iter().sum::<usize>();
            doc::fits_at_cursor_line(all_flat, below, otherwise)
        } else {
            below
        };
        let id = doc::new_group_id();
        let inner = doc::concat(vec![
            parent,
            doc::if_break_in(
                id,
                doc::if_break_in(head_id, broken, below),
                doc::concat(flats),
            ),
        ]);
        let inner = if all > 1 && policy.width > 0 {
            doc::cap(policy.width.saturating_sub(tries), inner)
        } else {
            inner
        };
        return doc::group_with_id(id, inner);
    }
    if n == 1 {
        // (a link that fits on one line but not within the width goes below the head)
        let too_wide = all > 1
            && policy.width > 0
            && docs[0].tail_lines() < OVERFLOW_LINES
            && docs[0]
                .flat_width()
                .is_some_and(|w| head_width.saturating_add(w).saturating_add(tries) > policy.width);
        if too_wide {
            return doc::concat(vec![
                parent,
                doc::indent(doc::concat(vec![doc::hardline(), docs[0].clone()])),
            ]);
        }
        return doc::concat(vec![
            parent,
            doc::if_break_in(
                head_id,
                doc::concat(vec![doc::line(), docs[0].clone()]),
                docs[0].clone(),
            ),
        ]);
    }
    // A last link that runs over the lines hugs the links before it.
    // (as for links that are one line: when what stands before the last link and its first line
    // are within the width)
    let before: usize = docs[..n - 1].iter().fold(0usize, |w, d| {
        w.saturating_add(d.flat_width().unwrap_or(usize::MAX))
    });
    let last_hugged = docs[n - 1]
        .hugged_head_width()
        .max(docs[n - 1].head_width());
    let hug = docs[n - 1].flat_width().is_none()
        && (policy.width == 0
            || head_width
                .saturating_add(before)
                .saturating_add(last_hugged)
                <= policy.width);
    let upto = if hug { n - 1 } else { n };
    let mut rest = Vec::new();
    for d in &docs[..upto] {
        rest.push(doc::softline());
        rest.push(d.clone());
    }
    let id = doc::new_group_id();
    // (the links stay out of the group: a forced break in one must not break the group)
    let rest = doc::indent(doc::concat(rest));
    let rest = if policy.width > 0 {
        doc::cap(policy.width.saturating_sub(head_width).max(1), rest)
    } else {
        rest
    };
    let mut on_head = vec![doc::group_with_id(id, rest)];
    if hug {
        on_head.push(doc::indent_if_break(
            id,
            doc::concat(vec![
                doc::if_break_in(id, doc::hardline(), doc::nil()),
                docs[n - 1].clone(),
            ]),
        ));
    }
    doc::concat(vec![
        parent,
        doc::if_break_in(head_id, broken, doc::concat(on_head)),
    ])
}
