//! Delimited lists: parameters, arguments, fields, generic arguments and the like.
//!
//! concept: none (glue: lists of Rust nodes on the shared document builders)

use super::*;
use core_format::comments;

/// How a list lays out.
#[derive(Clone, Copy, Default)]
pub(super) struct Style {
    /// A blank inside the braces on one line: `{ a }`.
    pub pad: bool,
    /// The items on one line are at most this many columns wide (0: no limit).
    pub cap: usize,
    /// Always one item per line.
    pub vertical: bool,
    /// No comma after the last item when the list breaks.
    pub no_trailing: bool,
    /// A list of one item keeps its comma (`(a,)`).
    pub single: bool,
    /// As many items on a line as fit when the list breaks.
    pub mixed: bool,
}

/// An item of a list: its elements and the comma after it.
pub(super) struct Item {
    pub els: Vec<SyntaxElement>,
    pub comma: Option<SyntaxToken>,
}

/// The items between the delimiters `els[0]` and `els[last]`.
pub(super) fn items(els: &[SyntaxElement]) -> Vec<Item> {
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

pub(super) fn item_doc(cx: &FormatCtx<'_>, i: &Item) -> R {
    match i.els.as_slice() {
        [one] => el(cx, one),
        many => seq(cx, many),
    }
}

fn has_line_comment(cx: &FormatCtx<'_>, t: &SyntaxToken) -> bool {
    comments::trailing_comments(cx.grammar, t)
        .iter()
        .any(|c| c.kind != comments::CommentKind::Block)
}

/// Does a line comment follow an item or its comma?
fn comment_breaks(cx: &FormatCtx<'_>, items: &[Item]) -> bool {
    items.iter().any(|i| {
        i.comma.as_ref().is_some_and(|c| has_line_comment(cx, c))
            || i.els
                .last()
                .and_then(|e| last(cx, e))
                .is_some_and(|t| has_line_comment(cx, &t))
    })
}

/// The items one after the other, a comma and a line after each.
pub(super) fn body(
    cx: &FormatCtx<'_>,
    items: &[Item],
    docs: &[Doc],
    style: &Style,
    sep: Doc,
) -> Doc {
    let mut cells: Vec<Doc> = Vec::new();
    for (n, (i, d)) in items.iter().zip(docs).enumerate() {
        let mut cell = vec![d.clone()];
        let more = n + 1 < items.len();
        let rest = i.els.first().is_some_and(|e| is_tok(e, ".."));
        if !more && (rest || (style.single && items.len() == 1)) {
            if style.single && items.len() == 1 {
                cell.push(doc::lit(","));
            }
            cells.push(doc::concat(cell));
            continue;
        }
        match (&i.comma, more) {
            (Some(c), _) if more || !style.no_trailing => {
                if more {
                    cell.push(tok(cx, c));
                } else {
                    cell.push(doc::if_break(tok(cx, c), doc::nil()));
                }
            }
            (None, false) if !style.no_trailing => {
                cell.push(doc::if_break(doc::lit(","), doc::nil()));
            }
            _ => {}
        }
        cells.push(doc::concat(cell));
    }
    if style.mixed {
        let mut parts = Vec::new();
        for (n, c) in cells.into_iter().enumerate() {
            if n > 0 {
                parts.push(sep.clone());
            }
            parts.push(c);
        }
        return doc::fill(parts);
    }
    let mut parts = Vec::new();
    for (n, (i, c)) in items.iter().zip(cells).enumerate() {
        if n > 0 {
            parts.push(sep.clone());
            if style.vertical
                && i.els
                    .first()
                    .and_then(|e| first(cx, e))
                    .is_some_and(|t| comments::blank_lines_before(cx.grammar, &t) > 0)
            {
                parts.push(doc::hardline());
            }
        }
        parts.push(c);
    }
    doc::concat(parts)
}

/// `els` start with the opening delimiter and end with the closing one.
pub(super) fn list(cx: &FormatCtx<'_>, els: &[SyntaxElement], style: &Style) -> R {
    list_with(cx, els, style, None)
}

/// [`list`] where `last` replaces the document of the last item in the layout that keeps the other
/// items on the line of the opening delimiter (the last argument that overflows).
pub(super) fn list_with(
    cx: &FormatCtx<'_>,
    els: &[SyntaxElement],
    style: &Style,
    overflow: Option<Doc>,
) -> R {
    let (Some(open), Some(close)) = (els.first(), els.last()) else {
        return seq(cx, els);
    };
    let its = items(els);
    if its.is_empty() {
        return Ok(doc::concat(vec![el(cx, open)?, el(cx, close)?]));
    }
    let docs: Vec<Doc> = its
        .iter()
        .map(|i| item_doc(cx, i))
        .collect::<Result<_, _>>()?;
    let soft = if style.pad {
        doc::line()
    } else {
        doc::softline()
    };
    let inner = body(cx, &its, &docs, style, doc::line());
    // (a single item has the rest of the line: rustfmt's one-argument rule)
    let inner = if style.cap > 0 && !(its.len() == 1 && !style.pad) {
        doc::cap(style.cap, inner)
    } else {
        inner
    };
    let (open_d, close_d) = (el(cx, open)?, el(cx, close)?);
    let mut parts = vec![
        open_d.clone(),
        ind(doc::concat(vec![soft.clone(), inner])),
        soft,
        close_d.clone(),
    ];
    if style.vertical || comment_breaks(cx, &its) {
        parts.push(doc::break_parent());
    }
    let expanded = doc::group(doc::concat(parts));
    let Some(last_doc) = overflow else {
        return Ok(expanded);
    };
    let n = its.len();
    let mut hug = vec![open_d];
    for (i, d) in docs[..n - 1].iter().enumerate() {
        hug.push(d.clone());
        hug.push(match &its[i].comma {
            Some(c) => tok(cx, c),
            None => doc::lit(","),
        });
        hug.push(doc::lit(" "));
    }
    let mut flat = hug.clone();
    flat.push(docs[n - 1].clone());
    flat.push(close_d.clone());
    hug.push(doc::group_broken(last_doc));
    hug.push(close_d);
    Ok(doc::conditional_group(vec![
        doc::concat(flat),
        doc::concat(hug),
        expanded,
    ]))
}
