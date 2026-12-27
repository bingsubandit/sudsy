//! Lists of items between two delimiters whose layout is measured, not remembered: the items go on
//! one line when they fit within a width of their own (`cap`), else the last item that runs over
//! the lines hugs the opening delimiter, else one item per line (`vertical` always) or as many on
//! a line as fit (`mixed`). A separator after the last item appears when the list breaks; a list of
//! one item can keep it (`(a,)`), and an item that starts with a `last_texts` token (`..`) is the
//! last and takes none.
//!
//! concept: delimited-list
//! what: Lists with a width of their own for the items on one line, a hugged last item and a fill or vertical break.
//! tools: rustfmt lists, call arguments and struct literals
//! reads: option:line_width

use crate::FormatCtx;
use crate::comments::{self, CommentKind};
use crate::doc::{self, Doc};
use crate::error::FormatError;
use crate::seq::{first, last};
use core_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

type R = Result<Doc, FormatError>;

/// How a language prints the parts of a list.
pub struct Print<'a> {
    pub el: &'a dyn Fn(&SyntaxElement) -> R,
    pub tok: &'a dyn Fn(&SyntaxToken) -> Doc,
    /// Several elements one after the other with the language's spacing.
    pub seq: &'a dyn Fn(&[SyntaxElement]) -> R,
}

/// How a list lays out.
#[derive(Clone, Copy, Default)]
pub struct BracketStyle {
    /// A blank inside the delimiters on one line: `{ a }`.
    pub pad: bool,
    /// The items on one line are at most this many columns wide (0: no limit).
    pub cap: usize,
    /// Always one item per line.
    pub vertical: bool,
    /// No separator after the last item when the list breaks.
    pub no_trailing: bool,
    /// A list of one item keeps its separator (`(a,)`).
    pub single: bool,
    /// As many items on a line as fit when the list breaks.
    pub mixed: bool,
    /// An item that starts with a token of one of these texts takes no separator when last.
    pub last_texts: &'static [&'static str],
    /// The separator after the last item is the source's: kept on one line and broken alike,
    /// never added (a macro call's arguments).
    pub keep_trailing: bool,
    /// Kinds of an item that, as the only one, is limited by `cap` like a list of several (a call
    /// inside a call): the width of the item counts, its callee included.
    pub nested: &'static [SyntaxKind],
    /// Kinds that pass on what the last node inside them is (a reference, a `?`): `nested` looks
    /// through them.
    pub peel: &'static [SyntaxKind],
    /// Items that are all simple and short fill the lines when the list breaks.
    pub short: Option<Short>,
    /// The list is the arguments of a macro whose format string follows this many items: when the
    /// list breaks and the items before and after the string each fit on a line, they stay on
    /// one line each, the string on a line of its own between them.
    pub special: Option<usize>,
    /// In a filled list, an item whose text holds this (`::` of a path) stands on a line of its
    /// own (empty: none).
    pub own_line: &'static str,
    /// The id of the group of the list (a caller asks whether it broke); a fresh one when `None`.
    pub id: Option<doc::GroupId>,
    /// A last item that ends the list (`last_texts`: `..`) stays on the line of the items before
    /// it when they fit `cap` on one line and the whole does not: the list breaks only around
    /// them (`{` newline `a, b, ..` newline `}`).
    pub rest_inline: bool,
    /// The separators and padding that only a broken list has ask the list's own group, not the
    /// group around them (the cells stand in conditional layouts of their own).
    pub scoped: bool,
}

/// The items that fill the lines instead of one per line (`short_array_element_width_threshold`).
#[derive(Clone, Copy)]
pub struct Short {
    /// An item is at most this many columns wide.
    pub width: usize,
    pub simple: Simplicity,
}

/// What a simple item is: a bare token of a `leaves` kind, or a node of a `wrappers` kind whose
/// own nodes are simple (a reference, a field access, an index, a unary operator, a cast).
#[derive(Clone, Copy)]
pub struct Simplicity {
    pub leaves: &'static [SyntaxKind],
    pub wrappers: &'static [SyntaxKind],
}

fn is_simple(e: &SyntaxElement, s: &Simplicity, top: bool) -> bool {
    match e {
        SyntaxElement::Token(t) => !top || s.leaves.contains(&t.kind()),
        SyntaxElement::Node(n) => {
            s.wrappers.contains(&n.kind())
                && n.children_with_tokens().all(|c| is_simple(&c, s, false))
        }
    }
}

/// An item of a list: its elements and the separator after it.
pub struct Item {
    pub els: Vec<SyntaxElement>,
    pub comma: Option<SyntaxToken>,
}

/// The items between the delimiters `els[0]` and `els[last]`, split at the `,` tokens.
pub fn items(els: &[SyntaxElement]) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    let mut cur: Vec<SyntaxElement> = Vec::new();
    for e in &els[1..els.len() - 1] {
        match e {
            SyntaxElement::Token(t) if t.text() == "," => {
                out.push(Item {
                    els: std::mem::take(&mut cur),
                    comma: Some(t.clone()),
                });
            }
            _ => cur.push(e.clone()),
        }
    }
    if !cur.is_empty() {
        out.push(Item {
            els: cur,
            comma: None,
        });
    }
    out
}

fn item_doc(p: &Print<'_>, i: &Item) -> R {
    match i.els.as_slice() {
        [one] => (p.el)(one),
        many => (p.seq)(many),
    }
}

/// Does a line comment follow an item or its separator?
fn comment_breaks(cx: &FormatCtx<'_>, items: &[Item]) -> bool {
    items.iter().any(|i| {
        i.comma
            .as_ref()
            .is_some_and(|c| super::ends_in_line_comment(cx, c))
            || i.els
                .last()
                .and_then(|e| last(cx, e))
                .is_some_and(|t| super::ends_in_line_comment(cx, &t))
    })
}

/// The columns each item of a list that breaks is padded by so that the comments after the
/// separators of a run of items line up (the run ends at an item without a comment, a blank
/// line, or an item of several lines).
fn comment_pads(cx: &FormatCtx<'_>, items: &[Item], docs: &[Doc]) -> Vec<usize> {
    let has_comment = |i: &Item| {
        i.comma
            .clone()
            .or_else(|| i.els.last().and_then(|e| last(cx, e)))
            .is_some_and(|t| !comments::trailing_comments(cx.grammar, &t).is_empty())
    };
    let widths: Vec<Option<usize>> = items
        .iter()
        .zip(docs)
        .map(|(i, d)| if has_comment(i) { d.flat_width() } else { None })
        .collect();
    let mut pads = vec![0; items.len()];
    let mut start = 0;
    while start < items.len() {
        let mut end = start;
        while end < items.len() && widths[end].is_some() {
            let blank = items.get(end + 1).is_some_and(|n| {
                n.els
                    .first()
                    .and_then(|e| first(cx, e))
                    .is_some_and(|t| comments::blank_lines_before(cx.grammar, &t) > 0)
            });
            end += 1;
            if blank {
                break;
            }
        }
        if end == start {
            start += 1;
            continue;
        }
        let widest = widths[start..end]
            .iter()
            .flatten()
            .copied()
            .max()
            .unwrap_or(0);
        for k in start..end {
            pads[k] = widest - widths[k].unwrap_or(widest);
        }
        start = end;
    }
    pads
}

/// `broken` when the list breaks, else `flat`: asked of the list's own group when `scoped`, else
/// of the group the cell is in (cheaper to measure).
fn if_broken(style: &BracketStyle, gid: doc::GroupId, broken: Doc, flat: Doc) -> Doc {
    if style.scoped {
        doc::if_break_in(gid, broken, flat)
    } else {
        doc::if_break(broken, flat)
    }
}

/// Each item with the separator after it.
fn cells(
    cx: &FormatCtx<'_>,
    p: &Print<'_>,
    items: &[Item],
    docs: &[Doc],
    style: &BracketStyle,
    gid: doc::GroupId,
) -> Vec<Doc> {
    let mut cells: Vec<Doc> = Vec::new();
    let pads = comment_pads(cx, items, docs);
    for (n, (i, d)) in items.iter().zip(docs).enumerate() {
        let mut cell = vec![d.clone()];
        let more = n + 1 < items.len();
        let ends = i.els.first().is_some_and(
            |e| matches!(e, SyntaxElement::Token(t) if style.last_texts.contains(&t.text())),
        );
        let one = style.single && items.len() == 1;
        if !more && (ends || one) {
            if one {
                cell.push(doc::lit(","));
            }
            cells.push(doc::concat(cell));
            continue;
        }
        match (&i.comma, more) {
            (Some(c), false) if style.keep_trailing => cell.push((p.tok)(c)),
            (None, false) if style.keep_trailing => {}
            (Some(c), _) if more || !style.no_trailing => {
                if more {
                    cell.push((p.tok)(c));
                } else {
                    cell.push(if_broken(style, gid, (p.tok)(c), doc::nil()));
                }
            }
            (None, false) if !style.no_trailing => {
                cell.push(if_broken(style, gid, doc::lit(","), doc::nil()));
            }
            _ => {}
        }
        if pads[n] > 0 {
            cell.push(if_broken(
                style,
                gid,
                doc::text(" ".repeat(pads[n])),
                doc::nil(),
            ));
        }
        cells.push(doc::concat(cell));
    }
    cells
}

/// Does the item end the list (it starts with one of `BracketStyle::last_texts`)?
fn cells_end_list(i: &Item, style: &BracketStyle) -> bool {
    i.els.first().is_some_and(
        |e| matches!(e, SyntaxElement::Token(t) if style.last_texts.contains(&t.text())),
    )
}

/// Does the item stand on a line of its own in a filled list (`BracketStyle::own_line`)?
fn owns(i: &Item, style: &BracketStyle) -> bool {
    !style.own_line.is_empty() && i.els.iter().any(|e| e.to_string().contains(style.own_line))
}

/// Does a line comment follow the item (and its separator)? Its line ends there.
fn line_comment_after(cx: &FormatCtx<'_>, i: &Item) -> bool {
    let tok = i
        .comma
        .clone()
        .or_else(|| i.els.last().and_then(|e| last(cx, e)));
    tok.is_some_and(|t| {
        comments::trailing_comments(cx.grammar, &t)
            .iter()
            .any(|c| c.kind != CommentKind::Block)
    })
}

/// The items one after the other, `line` between them: filled when `mixed`.
fn body(
    cx: &FormatCtx<'_>,
    items: &[Item],
    cells: Vec<Doc>,
    style: &BracketStyle,
    mixed: bool,
    hard: bool,
    gid: doc::GroupId,
) -> Doc {
    if mixed {
        let mut parts = Vec::new();
        let last = cells.len().saturating_sub(1);
        for (n, c) in cells.into_iter().enumerate() {
            if n > 0 {
                parts.push(
                    if (hard && (owns(&items[n - 1], style) || owns(&items[n], style)))
                        || line_comment_after(cx, &items[n - 1])
                    {
                        doc::hardline()
                    } else if n < last {
                        // (rustfmt asks one column more of an item that another follows)
                        doc::fill_gap(doc::line())
                    } else {
                        doc::line()
                    },
                );
            }
            parts.push(c);
        }
        return doc::fill(parts);
    }
    let mut parts = Vec::new();
    for (n, (i, c)) in items.iter().zip(cells).enumerate() {
        if n > 0 {
            parts.push(doc::line());
            let blank = i
                .els
                .first()
                .and_then(|e| first(cx, e))
                .is_some_and(|t| comments::blank_lines_before(cx.grammar, &t) > 0);
            if blank && style.vertical {
                parts.push(doc::hardline());
            } else if blank {
                // (a list on one line loses the blank, a broken one keeps it)
                parts.push(if_broken(style, gid, doc::line(), doc::nil()));
            }
        }
        parts.push(c);
    }
    doc::concat(parts)
}

/// `els` start with the opening delimiter and end with the closing one.
pub fn bracket_list(
    cx: &FormatCtx<'_>,
    p: &Print<'_>,
    els: &[SyntaxElement],
    style: &BracketStyle,
) -> R {
    bracket_list_hugging(cx, p, els, style, None)
}

/// [`bracket_list`] where `overflow` replaces the document of the last item in the layout that
/// keeps the other items on the line of the opening delimiter (the last argument that overflows).
pub fn bracket_list_hugging(
    cx: &FormatCtx<'_>,
    p: &Print<'_>,
    els: &[SyntaxElement],
    style: &BracketStyle,
    overflow: Option<Overflow>,
) -> R {
    let (Some(open), Some(close)) = (els.first(), els.last()) else {
        return (p.seq)(els);
    };
    let its = items(els);
    // (comments in front of the closing delimiter stand on lines of their own, indented)
    let dangling = match close {
        SyntaxElement::Token(t) => comments::leading_comments(cx.grammar, t),
        SyntaxElement::Node(_) => Vec::new(),
    };
    let closer = |t: &SyntaxToken| doc::concat(vec![cx.token_text(t), cx.trailing_comments_doc(t)]);
    if let (false, SyntaxElement::Token(t)) = (dangling.is_empty(), close) {
        let comments = super::dangling_comments_in(&cx.comment_style, &dangling, false);
        let mut parts = vec![(p.el)(open)?];
        if its.is_empty() {
            parts.push(doc::indent(comments));
            parts.push(doc::hardline());
            parts.push(closer(t));
            return Ok(doc::concat(parts));
        }
        let docs: Vec<Doc> = its
            .iter()
            .map(|i| item_doc(p, i))
            .collect::<Result<_, _>>()?;
        let gid = doc::new_group_id();
        let cells = cells(cx, p, &its, &docs, style, gid);
        let inner = body(cx, &its, cells, style, false, false, gid);
        parts.push(doc::indent(doc::concat(vec![
            doc::hardline(),
            inner,
            comments,
        ])));
        parts.push(doc::hardline());
        parts.push(closer(t));
        return Ok(doc::group_with_id(gid, doc::concat(parts)));
    }
    if its.is_empty() {
        return Ok(doc::concat(vec![(p.el)(open)?, (p.el)(close)?]));
    }
    let docs: Vec<Doc> = its
        .iter()
        .map(|i| item_doc(p, i))
        .collect::<Result<_, _>>()?;
    let n = its.len();
    let soft = if style.pad {
        doc::line()
    } else {
        doc::softline()
    };
    // (a single item has the rest of the line, unless it is a call inside a call)
    let sole_nested = n == 1
        && its[0].els.first().is_some_and(|e| {
            let mut kind = e.kind();
            let mut node = e.as_node().cloned();
            while style.peel.contains(&kind) {
                node = node.and_then(|n| n.children().last());
                let Some(k) = node.as_ref().map(|n| n.kind()) else {
                    break;
                };
                kind = k;
            }
            // (a call without arguments has no lines to break: only the width of the line limits it)
            style.nested.contains(&kind)
                && !node.as_ref().is_some_and(|n| {
                    n.children()
                        .last()
                        .is_some_and(|args| args.children_with_tokens().count() == 2)
                })
        });
    let capped = style.cap > 0 && (n > 1 || style.pad || sole_nested);
    let widths: Vec<Option<usize>> = docs.iter().map(Doc::flat_width).collect();
    // (every item simple and short: the items fill the lines)
    let mixed = style.mixed
        || style.short.is_some_and(|sh| {
            n > 1
                && its.iter().zip(&widths).all(|(i, w)| {
                    i.els.len() == 1
                        && is_simple(&i.els[0], &sh.simple, true)
                        && w.is_some_and(|w| w <= sh.width)
                })
        });
    let gid = style.id.unwrap_or_else(|| {
        if style.scoped || style.rest_inline {
            doc::new_group_id()
        } else {
            doc::LINE_START
        }
    });
    let cell_docs = cells(cx, p, &its, &docs, style, gid);
    // (the items that stand on their own line break the list: one line only when all fit)
    let own_lines = mixed && its.iter().any(|i| owns(i, style));
    // (the cells and the one-line form are copied only for the layouts that use them again)
    let reuse = own_lines || style.rest_inline || style.special.is_some();
    let (kept_cells, cell_docs) = if reuse {
        (cell_docs.clone(), cell_docs)
    } else {
        (Vec::new(), cell_docs)
    };
    let inner = body(cx, &its, cell_docs, style, mixed, false, gid);
    let inner = if capped {
        doc::cap(style.cap, inner)
    } else {
        inner
    };
    let inner_flat = if reuse { inner.clone() } else { Doc::Nil };
    let inner_broken = if own_lines {
        body(cx, &its, kept_cells.clone(), style, mixed, true, gid)
    } else {
        inner
    };
    let cell_docs = kept_cells;
    let (open_d, close_d) = ((p.el)(open)?, (p.el)(close)?);
    let soft_d = soft.clone();
    let mut parts = vec![
        open_d.clone(),
        doc::indent(doc::concat(vec![soft.clone(), inner_broken])),
        soft,
        close_d.clone(),
    ];
    // (an item on several lines puts every item on a line of its own)
    if style.vertical || comment_breaks(cx, &its) || widths.iter().any(Option::is_none) {
        parts.push(doc::break_parent());
    }
    // (a list nobody asks about needs no id: measuring a group with one costs more)
    let expanded = if style.scoped || style.id.is_some() || style.rest_inline {
        doc::group_with_id(gid, doc::concat(parts))
    } else {
        doc::group(doc::concat(parts))
    };
    let expanded = if own_lines && !style.vertical {
        doc::conditional_group(vec![
            doc::concat(vec![open_d.clone(), inner_flat.clone(), close_d.clone()]),
            expanded,
        ])
    } else {
        expanded
    };
    let rest_last = style.rest_inline
        && n > 1
        && cells_end_list(&its[n - 1], style)
        && widths.iter().all(Option::is_some)
        && !comment_breaks(cx, &its);
    let expanded = if rest_last && !style.vertical {
        let apart = doc::new_group_id();
        let items = body(
            cx,
            &its[..n - 1],
            cell_docs[..n - 1].to_vec(),
            style,
            false,
            false,
            apart,
        );
        let items = doc::group_with_id(apart, doc::cap(style.cap.max(1) + 1, items));
        let x = doc::concat(vec![
            items,
            doc::if_break_in(apart, doc::hardline(), doc::lit(" ")),
            cell_docs[n - 1].clone(),
            doc::break_parent(),
        ]);
        let broken = doc::group_with_id(
            gid,
            doc::concat(vec![
                open_d.clone(),
                doc::indent(doc::concat(vec![soft_d.clone(), x])),
                soft_d,
                close_d.clone(),
            ]),
        );
        let pad = if style.pad { doc::lit(" ") } else { Doc::Nil };
        doc::conditional_group(vec![
            doc::concat(vec![
                open_d.clone(),
                pad.clone(),
                inner_flat.clone(),
                pad,
                close_d.clone(),
            ]),
            broken,
        ])
    } else {
        expanded
    };
    let expanded = match special_layout(
        cx, &its, &widths, &cell_docs, style, &open_d, &close_d, &expanded,
    ) {
        // (the format-string layout takes the place of one item per line, not of the single line)
        // (a string on several lines is no single line: only the layout remains)
        Some(special) if widths.iter().any(Option::is_none) => special,
        Some(special) => doc::conditional_group(vec![
            doc::concat(vec![open_d.clone(), inner_flat, close_d.clone()]),
            special,
        ]),
        None => expanded,
    };
    let Some(Overflow {
        doc: last_doc,
        below,
        head,
    }) = overflow
    else {
        return Ok(expanded);
    };
    // (a last item wider than what the width of the list leaves it breaks its own list)
    let others: Option<usize> = widths[..n - 1]
        .iter()
        .try_fold(0usize, |a, w| Some(a + (*w)?));
    let Some(others) = others else {
        return Ok(expanded);
    };
    let share = others + 2 * (n - 1);
    let last_doc = match last_doc.flat_width() {
        Some(w) if (n > 1 || sole_nested) && style.cap > 0 && share + w > style.cap => {
            last_doc.broken_tail()
        }
        _ => last_doc,
    };
    // (the items before the last and the first line of the last fit the width of the list)
    let last_doc = if (n > 1 || sole_nested)
        && style.cap > 0
        && share + last_doc.hugged_head_width() > style.cap
    {
        if !sole_nested {
            return Ok(expanded);
        }
        // (a call that is the one item gets the width of the cap: its own list breaks, the
        // opening line stays)
        last_doc.broken_tail().broken_tail()
    } else {
        last_doc
    };
    let mut hug = vec![open_d];
    for (i, d) in docs[..n - 1].iter().enumerate() {
        hug.push(d.clone());
        hug.push(match &its[i].comma {
            Some(c) => (p.tok)(c),
            None => doc::lit(","),
        });
        hug.push(doc::lit(" "));
    }
    // (the separator after the last item stays where the source has one)
    let kept: Option<Doc> = match &its[n - 1].comma {
        Some(c) if style.keep_trailing || (style.single && n == 1) => Some((p.tok)(c)),
        None if style.single && n == 1 => Some(doc::lit(",")),
        _ => None,
    };
    let mut flat = hug.clone();
    flat.push(docs[n - 1].clone());
    flat.extend(kept.clone());
    flat.push(close_d.clone());
    hug.push(doc::group_broken(last_doc));
    hug.extend(kept);
    hug.push(close_d);
    // (the width of the list is that of what stands between the delimiters)
    let flat = if capped {
        let close = flat.pop().unwrap_or(Doc::Nil);
        let open = flat.remove(0);
        doc::concat(vec![open, doc::cap(style.cap, doc::concat(flat)), close])
    } else {
        doc::concat(flat)
    };
    // (a one-expression closure body that fits a line of its own under the call: no hug)
    // (an item with a forced break has no one-line form: its own lines break the groups it holds
    // whatever the width, so the hug is the layout that keeps its head on the line)
    let mut layouts = vec![doc::concat(hug), expanded.clone()];
    if below.is_none() || !docs[n - 1].will_break() {
        layouts.insert(0, flat);
    }
    let hugged = doc::conditional_group(layouts);
    // (the head of the hugged call and the parameters of its closure stay on the line they start on)
    let hugged = if head > 0 {
        doc::fits_at_cursor_line(head, hugged, expanded.clone())
    } else {
        hugged
    };
    Ok(match below {
        Some(width) => doc::fits_below_line(1, width, expanded, hugged),
        None => hugged,
    })
}

/// The layout of a macro's arguments with the format string on a line of its own: the items before
/// it on one line, the string, the items after it on one line; `None` when the list is not of
/// that shape.
#[allow(clippy::too_many_arguments)]
fn special_layout(
    cx: &FormatCtx<'_>,
    its: &[Item],
    widths: &[Option<usize>],
    cells: &[Doc],
    style: &BracketStyle,
    open: &Doc,
    close: &Doc,
    otherwise: &Doc,
) -> Option<Doc> {
    let (before, simple) = (style.special?, style.short?.simple);
    let n = its.len();
    if n <= before
        || comment_breaks(cx, its)
        || !its
            .iter()
            .all(|i| i.els.len() == 1 && is_simple(&i.els[0], &simple, true))
    {
        return None;
    }
    // (the width of the items of a range on one line, with the separator after each)
    let line_width = |range: std::ops::Range<usize>| -> Option<usize> {
        let mut w = 0;
        for (k, i) in range.enumerate() {
            w += widths[i]? + usize::from(i + 1 < n || its[i].comma.is_some()) + usize::from(k > 0);
        }
        Some(w)
    };
    let (head_w, tail_w) = (line_width(0..before)?, line_width(before + 1..n)?);
    let run = |range: std::ops::Range<usize>| {
        let mut v = Vec::new();
        for (k, i) in range.enumerate() {
            if k > 0 {
                v.push(doc::lit(" "));
            }
            v.push(cells[i].clone());
        }
        doc::concat(v)
    };
    let mut lines: Vec<Doc> = Vec::new();
    if before > 0 {
        lines.push(run(0..before));
    }
    lines.push(cells[before].clone());
    if before + 1 < n {
        lines.push(run(before + 1..n));
    }
    let special = doc::concat(vec![
        open.clone(),
        doc::indent(doc::concat(vec![
            doc::hardline(),
            doc::join(&doc::hardline(), lines),
        ])),
        doc::hardline(),
        close.clone(),
    ]);
    let tail_fit = if before + 1 < n {
        doc::fits_below_line(1, tail_w, special, otherwise.clone())
    } else {
        special
    };
    Some(if before > 0 {
        doc::fits_below_line(1, head_w, tail_fit, otherwise.clone())
    } else {
        tail_fit
    })
}

/// The kinds of last item that may stay on the opening delimiter's line while their own lines
/// break (the data of [`overflow`]).
pub struct HugKinds<'a> {
    /// Kinds that hug as the last of any number of items.
    pub last: &'a [SyntaxKind],
    /// Kinds that hug only as the one item of the list.
    pub sole: &'a [SyntaxKind],
    /// Kinds that hug as the one item when their own last argument is a `last` kind or an arrow with a
    /// body of one (a block): `f(g(|x| { .. }))`.
    pub sole_calls: &'a [SyntaxKind],
    /// The kind of an arrow (a closure) whose expanded form comes from `arrow`.
    pub arrow: Option<SyntaxKind>,
    /// Kinds that pass on what their last node does (a reference, a `?`, a cast).
    pub wrappers: &'a [SyntaxKind],
    /// The links of a chain, and the width of its root (the receiver before the first link):
    /// a sole chain whose root is wider (by up to 24 columns, else the root breaks anyway) stays off the delimiter's line (`0`: no limit).
    pub chain_links: &'a [SyntaxKind],
    pub root_width: usize,
    /// A `sole_calls` item whose last argument is an arrow with a block of any size hugs too when
    /// what stands before that argument fits on one line of this width (`0`: only a block of
    /// several expressions).
    pub block_head: usize,
    /// A receiver narrower than this (`te.test_root()`) is no root that a chain hangs from.
    pub short_root: usize,
    /// Kinds of an arrow's body that stand on the head's line without braces however long they are
    /// (a struct literal): a block of one such expression is no block to hug.
    pub bare: &'a [SyntaxKind],
}

/// Does a variant next to the one that holds `node` (a list) break, by the widths `caps` allow its
/// lists (kind, columns between the delimiters)? Counted from the tokens of the source. A variant
/// with an annotation or a comment on a line of its own in front is judged alone: no.
pub fn sibling_breaks(cx: &FormatCtx<'_>, node: &SyntaxNode, caps: &[(SyntaxKind, usize)]) -> bool {
    let Some(own) = node.parent() else {
        return false;
    };
    if own
        .children()
        .any(|c| cx.grammar.has_tag(c.kind(), "annotation"))
        || cx.has_leading_own_line_comment(&own)
    {
        return false;
    }
    let Some(all) = own.parent() else {
        return false;
    };
    all.children().filter(|v| *v != own).any(|v| {
        v.children().any(|c| {
            caps.iter()
                .any(|(k, n)| c.kind() == *k && flat_width_of(cx, &c).saturating_sub(2) > *n)
        })
    })
}

/// The columns of `node` on one line, counted from its tokens (a space after each comma and colon
/// and between two words).
fn flat_width_of(cx: &FormatCtx<'_>, node: &SyntaxNode) -> usize {
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '\'';
    let mut width = 0;
    let mut prev_word = false;
    for e in node.descendants_with_tokens() {
        let SyntaxElement::Token(t) = e else {
            continue;
        };
        if cx.grammar.is_trivia(t.kind()) {
            continue;
        }
        let text = t.text();
        let starts = text.chars().next().is_some_and(word);
        width += text.chars().count()
            + usize::from(text == "," || text == ":")
            + usize::from(prev_word && starts);
        prev_word = text.chars().last().is_some_and(word);
    }
    width
}

/// The last item of a list in its hugging layout (see [`overflow`]).
pub struct Overflow {
    pub doc: Doc,
    /// The width of the call that the last item holds on one line of its own: when it fits one
    /// level below the list, the list does not hug (its closure has no braces to keep).
    pub below: Option<usize>,
    /// The columns from the opening delimiter to the end of the line that opens the body of that
    /// closure: the hug needs them behind the text printed so far (`0`: no limit).
    pub head: usize,
}

impl Overflow {
    fn hug(doc: Doc) -> Self {
        Self {
            doc,
            below: None,
            head: 0,
        }
    }
}

/// The document of the last item in its hugging layout, or `None` when it does not hug: a node of
/// `kinds.arrow` printed by `arrow`, one of `kinds.last`, or the only item of a kind in
/// `kinds.sole`, as the language prints it. `combine`: the list is the one argument of a callee
/// whose name is shorter than an indentation, which hugs whatever it is.
pub fn overflow(
    cx: &FormatCtx<'_>,
    its: &[Item],
    kinds: &HugKinds<'_>,
    combine: bool,
    arrow: &dyn Fn(&SyntaxNode) -> R,
) -> Result<Option<Overflow>, FormatError> {
    let Some(item) = its.last().filter(|i| i.els.len() == 1) else {
        return Ok(None);
    };
    // (a token on several lines, a string, is the one item that hugs when its kind is in `sole`)
    if let (1, Some(e @ SyntaxElement::Token(t))) = (its.len(), item.els.first())
        && kinds.sole.contains(&t.kind())
        && t.text().contains('\n')
    {
        return crate::seq::el(cx, e).map(|d| Some(Overflow::hug(d)));
    }
    let Some(SyntaxElement::Node(n)) = item.els.first() else {
        return Ok(None);
    };
    // (a comment behind the last item has no place in a hugged list)
    let mut after = n.last_token().and_then(|t| t.next_token());
    while let Some(t) = after {
        if t.text() == "," {
            after = t.next_token();
            continue;
        }
        if !cx.grammar.is_trivia(t.kind()) {
            break;
        }
        if !t.text().trim().is_empty() {
            return Ok(None);
        }
        after = t.next_token();
    }
    let mut inner = n.clone();
    while kinds.wrappers.contains(&inner.kind()) {
        let Some(next) = inner.children().last() else {
            break;
        };
        inner = next;
    }
    let kind = inner.kind();
    // (a closure that follows another closure does not hug)
    if kinds.arrow == Some(kind)
        && its[..its.len() - 1]
            .iter()
            .any(|i| i.els.first().is_some_and(|e| Some(e.kind()) == kinds.arrow))
    {
        return Ok(None);
    }
    if kinds.arrow == Some(kind) && inner == *n {
        return arrow(n).map(|d| Some(Overflow::hug(d)));
    }
    // (an arrow behind prefix words, `&mut |x| { .. }`, hugs as the arrow does)
    if kinds.arrow == Some(kind)
        && let Some(prefix) = prefix_words(cx, n, &inner)
    {
        return arrow(&inner).map(|d| Some(Overflow::hug(doc::concat(vec![doc::text(prefix), d]))));
    }
    if its.len() == 1 && kinds.root_width > 0 && kinds.chain_links.contains(&kind) {
        let mut root = inner.clone();
        while kinds.chain_links.contains(&root.kind()) {
            let Some(next) = root.children().next() else {
                break;
            };
            root = next;
        }
        if root != inner
            && (kinds.root_width + 1..=kinds.root_width + 24).contains(&flat_width_of(cx, &root))
        {
            return Ok(None);
        }
    }
    // (what the last argument of a called list does: `None` no hug, `Some(below)` hug)
    let hugs_inside = || -> Option<(usize, Option<usize>)> {
        let l = inner.children().last()?.children().last()?;
        if kinds.last.contains(&l.kind())
            || (kinds.sole.contains(&l.kind()) && one_link(cx, &inner, kinds))
        {
            return Some((0, None));
        }
        // (a body without braces is read as the block it gets when the call hugs it)
        let b = l.children().last();
        b.filter(|_| kinds.arrow == Some(l.kind()))
            .and_then(|b| short_head(cx, &inner, &l, &b, kinds))
    };
    let (mut below, mut head) = (None, 0);
    let hugs = kinds.last.contains(&kind)
        || (its.len() == 1
            && (combine
                || kinds.sole.contains(&kind)
                || (kinds.sole_calls.contains(&kind)
                    && hugs_inside().is_some_and(|(h, b)| {
                        (head, below) = (h, b);
                        true
                    }))));
    if hugs {
        // (a closure with a braced body at the end of a hugged call keeps the braces: they decide the
        // layout of the next format, so the hug must not print less than the source has)
        let closure = inner
            .children()
            .last()
            .and_then(|args| args.children().last())
            .filter(|l| {
                kinds.arrow == Some(l.kind())
                    && l.children()
                        .last()
                        .is_some_and(|b| kinds.last.contains(&b.kind()))
            });
        return match closure {
            Some(l) if kinds.sole_calls.contains(&kind) => cx
                .with_block_form(l.text_range(), || cx.format(n))
                .map(|doc| Some(Overflow { doc, below, head })),
            _ => cx.format(n).map(|doc| Some(Overflow { doc, below, head })),
        };
    }
    Ok(None)
}

/// Is `call` one call on a receiver that is not a chain of calls and not a short name: the form
/// whose last argument hugs behind the receiver?
fn one_link(cx: &FormatCtx<'_>, call: &SyntaxNode, kinds: &HugKinds<'_>) -> bool {
    call.children().next().is_some_and(|recv| {
        !kinds.chain_links.contains(&recv.kind()) && flat_width_of(cx, &recv) >= kinds.short_root
    })
}

/// Do the tokens of `call` in front of its argument `last` fit on one line of `kinds.block_head`?
/// Then the call hugs it, and the answer holds the width of the call on a line of its own when
/// the body of `block` loses its braces there.
fn short_head(
    cx: &FormatCtx<'_>,
    call: &SyntaxNode,
    last: &SyntaxNode,
    block: &SyntaxNode,
    kinds: &HugKinds<'_>,
) -> Option<(usize, Option<usize>)> {
    if kinds.block_head == 0 {
        return None;
    }
    let end = last.text_range().start();
    let width_from = |from: rowan::TextSize| -> usize {
        call.descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| {
                t.text_range().start() >= from
                    && t.text_range().end() <= end
                    && !cx.grammar.is_trivia(t.kind())
            })
            .map(|t| t.text().chars().count())
            .sum()
    };
    let head = width_from(call.text_range().start());
    // (a call on a chain: the receiver's links stand on lines of their own, the call is the last link)
    let link = call
        .children()
        .next()
        .filter(|r| r.kind() == call.kind())
        .map_or(head, |r| width_from(r.text_range().end()));
    // (the head and the parameters keep their line, and a body of one expression loses its braces
    // when the item fits a line of its own)
    let params = last.children().next().filter(|n| n != block);
    // (parameters that break themselves leave no head to hug)
    let is_block = kinds.last.contains(&block.kind());
    let keeps = is_block && keeps_braces(block);
    if head > kinds.block_head
        || params
            .as_ref()
            .is_some_and(|n| n.text().to_string().contains('\n'))
    {
        return None;
    }
    let params_width = params.map_or(0, |n| flat_width_of(cx, &n));
    // (a body of one expression of a `bare` kind loses its braces and lays out its own lines: the
    // call has no closure with a block to hug)
    if !keeps
        && (if is_block {
            block.children().next()
        } else {
            Some(block.clone())
        })
        .is_some_and(|e| {
            // (the statement of an expression holds the expression alone)
            let mut kids = e.children();
            let expr = if is_block {
                kids.next().filter(|_| kids.next().is_none()).unwrap_or(e)
            } else {
                e
            };
            kinds.bare.contains(&expr.kind())
        })
    {
        return None;
    }
    let line = 1 + head + params_width + 3;
    Some((
        line,
        (!keeps).then(|| link + params_width + flat_width_of(cx, block) + 4),
    ))
}

/// The words and signs in front of `inner` in the wrappers from `node` down to it (`&mut `), when
/// nothing but tokens and blanks stands in front of it and nothing behind it.
fn prefix_words(cx: &FormatCtx<'_>, node: &SyntaxNode, inner: &SyntaxNode) -> Option<String> {
    let mut out = String::new();
    let mut cur = node.clone();
    while cur != *inner {
        let last = cur.children().last()?;
        if cur.last_token()? != last.last_token()? {
            return None;
        }
        for e in cur.children_with_tokens() {
            match e {
                SyntaxElement::Node(n) if n == last => break,
                SyntaxElement::Node(_) => return None,
                SyntaxElement::Token(t) if cx.grammar.is_trivia(t.kind()) => {
                    if !t.text().trim().is_empty() {
                        return None;
                    }
                }
                SyntaxElement::Token(t) => {
                    let text = t.text();
                    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
                    if word(out.chars().last()) && word(text.chars().next()) {
                        out.push(' ');
                    }
                    out.push_str(text);
                    if word(text.chars().last()) {
                        out.push(' ');
                    }
                }
            }
        }
        cur = last;
    }
    Some(out)
}

/// Does a block hold more than one expression, so that it keeps its braces as a body?
fn keeps_braces(block: &SyntaxNode) -> bool {
    let mut kids = block.children();
    kids.next().is_some()
        && (kids.next().is_some()
            || block
                .descendants_with_tokens()
                .any(|e| matches!(&e, SyntaxElement::Token(t) if t.text().contains(';'))))
}
