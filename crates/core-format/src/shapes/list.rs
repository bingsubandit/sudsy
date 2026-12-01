//! concept: delimited-list
//! what: Delimited lists flat or one item per line with trailing comma and magic-comma policy.
//! tools: Prettier arrays objects and parameters, ruff magic trailing comma, google-java-format lists
//! reads: tag:delimited-list, option:initializer_expand

use super::{
    BlankRule, container, container_between, dangling_comments, gap, render_slots,
    separator_comments, tabular,
};
use crate::FormatCtx;
use crate::comments;
use crate::directives::Directive;
use crate::doc::{self, Doc};
use crate::error::FormatError;
use core_syntax::{SyntaxKind, SyntaxNode, SyntaxToken, TextRange};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailingComma {
    Never,
    /// Only when the list is laid out on several lines.
    WhenBroken,
    /// Always, on one line too (Python's one-item tuple `(a,)`).
    Always,
    /// `WhenBroken` when the source has a separator after the last item, else `Never`.
    AsSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListLayout {
    /// One line if it fits, else one item per line.
    Fit,
    /// Like `Fit`, but a list with a line break anywhere between its delimiters in the source
    /// (nested items included) stays expanded.
    PreserveBreak,
    /// Like `Fit`, but a line break between the opening delimiter and the first item keeps the
    /// list expanded (Prettier's objects).
    PreserveFirstBreak,
    /// Like `Fit`, but a separator after the last item in the source keeps the list expanded
    /// (Black's and ruff's magic trailing comma).
    MagicTrailingComma,
    /// Items packed onto lines as they fit (Prettier's arrays of numbers); the list breaks, with
    /// a trailing comma, only when it does not fit on one line.
    Fill,
    /// Like `Fit`, but a list stays expanded when a line break separates two items in the source,
    /// or stands both after the opening and before the closing delimiter.
    PreserveItemBreak,
    /// Always one item per line.
    Break,
    /// Never a line break between the delimiters (blank lines and `BreakAll` are ignored), however
    /// long the line gets, and its items are not indented: for lists the language cannot break,
    /// like TOML inline tables.
    Flat,
}

#[derive(Clone, Debug)]
pub struct ListStyle {
    pub separator: &'static str,
    /// Space inside the delimiters when the list is on one line: `{ a }` rather than `{a}`.
    pub padding: bool,
    pub trailing_comma: TrailingComma,
    pub layout: ListLayout,
    /// Blank lines between items kept from the source.
    pub max_blank_lines: usize,
    /// A `line` before the opening delimiter, inside the group: a space when the list is on one
    /// line and a line break (at the current indentation) when it is expanded. Braces that sit
    /// on their own line only when the list breaks.
    pub leading_line: bool,
    /// What stands between the delimiters of an empty list.
    pub empty: &'static str,
    /// An empty list puts the closing delimiter on a line of its own instead of `empty`.
    pub expand_empty: bool,
    /// Items between which a blank line is required.
    pub force_blank: Option<BlankRule>,
    /// The closing delimiter follows the last item on its line when the list breaks (unless
    /// comments stand in front of it).
    pub hug_close: bool,
    /// No group of its own unless the source breaks the list: it breaks with the group around it
    /// (a type literal in a hugged parameter breaks with the parameter's pattern).
    pub shared: bool,
    /// The separator when the list breaks, if not `separator` (TypeScript members: `;` on one
    /// line, none or `;` per the `semi` option on several).
    pub broken_separator: Option<&'static str>,
    /// A blank line between two items in the source keeps the list expanded (Prettier's
    /// objects and parameters), instead of vanishing when the list fits.
    pub blank_breaks: bool,
    /// The list is expanded whatever its layout (the caller found a reason in the tree).
    pub force_break: bool,
    /// Fewer items than this stay on the line however long it gets, this many or more are one
    /// per line (0: off): Protobuf options.
    pub break_from: usize,
    /// Kinds of wrapper nodes whose children are items of the list (Protobuf's field options).
    pub unwrap: &'static [SyntaxKind],
    /// Comments after the opening delimiter stand on lines of their own inside the list.
    pub open_comments_own_line: bool,
    /// The items sit in a group of their own, inside the one of the delimiters: when they do not
    /// fit on the opening line they go together onto the next, and only when they do not fit
    /// there one per line (google-java-format's parameters). A single item has no such group.
    pub hang: bool,
    /// The group of the whole list, for a caller that asks later whether it broke.
    pub id: Option<doc::GroupId>,
    /// The group of the items (implies `hang`), for a caller that asks later whether they broke.
    pub inner_id: Option<doc::GroupId>,
    /// Indentation levels of the items; 0 counts as 1 (a continuation indent is 2).
    pub indent_levels: usize,
    /// A blank line in front of the comments before the closing delimiter stays.
    pub keep_blank_before_end_comments: bool,
    /// The ignore comments (`sudsy-ignore`, `fmt: off`) in front of an item keep it as written.
    pub ignore_marks: bool,
    /// Items that the source lays out in rows keep their rows: after the opening delimiter, one
    /// row per line (a row that is too wide wraps like a fill), the closing delimiter on a line
    /// of its own ([`tabular`](super::tabular)). Not for a list with comments.
    pub rows: bool,
    /// The items are filled (as with `ListLayout::Fill`) when each is shorter than this many
    /// characters in the source (0: never).
    pub fill_below: usize,
    /// The items on one line may be at most this many columns wide, else the list breaks (rustfmt's
    /// `fn_call_width`; 0: no limit).
    pub cap: usize,
}

impl Default for ListStyle {
    fn default() -> Self {
        ListStyle {
            separator: ",",
            padding: false,
            trailing_comma: TrailingComma::Never,
            layout: ListLayout::Fit,
            max_blank_lines: 1,
            leading_line: false,
            empty: "",
            expand_empty: false,
            force_blank: None,
            hug_close: false,
            shared: false,
            broken_separator: None,
            blank_breaks: false,
            force_break: false,
            break_from: 0,
            unwrap: &[],
            open_comments_own_line: false,
            hang: false,
            id: None,
            inner_id: None,
            indent_levels: 1,
            keep_blank_before_end_comments: true,
            ignore_marks: true,
            rows: false,
            fill_below: 0,
            cap: 0,
        }
    }
}

/// What a caller reads off the source of a list to choose its style.
pub struct ListFacts<'a> {
    /// The number of items.
    pub items: usize,
    /// The separator after the last item, if the source has one.
    pub last_sep: Option<&'a SyntaxToken>,
    /// The node of the only item, when the list has one item and it is a plain node.
    pub only: Option<&'a SyntaxNode>,
}

/// A style given, or chosen from the facts of the list.
#[derive(Clone, Copy)]
pub enum StyleOf<'a> {
    Given(&'a ListStyle),
    By(&'a dyn Fn(&ListFacts<'_>) -> ListStyle),
}

impl<'a> From<&'a ListStyle> for StyleOf<'a> {
    fn from(s: &'a ListStyle) -> Self {
        StyleOf::Given(s)
    }
}

/// The kinds of the items that crowd an initializer (`initializer_expand: crowded`).
pub struct Crowded {
    /// Member assignments (`A = 1`, `{ k, v }`).
    pub assignments: &'static [SyntaxKind],
    /// A list of these kinds whose first item is a list of its own kind is crowded.
    pub nested: &'static [SyntaxKind],
    /// Creations that carry an initializer, the kind of that initializer, and the kind of the
    /// assignment whose last child may be such a creation.
    pub creations: &'static [SyntaxKind],
    pub initializer: SyntaxKind,
    pub assignment: SyntaxKind,
}

/// `initializer_expand: crowded`: a nested list, three or more member assignments, or two or
/// more items one of which creates an object with an initializer: the list breaks one item per
/// line even where it fits.
pub fn crowded(cx: &FormatCtx<'_>, node: &SyntaxNode, c: &Crowded) -> bool {
    if !cx
        .options
        .is(core_config::opt::INITIALIZER_EXPAND, "crowded")
    {
        return false;
    }
    let items: Vec<SyntaxNode> = node
        .children()
        .filter(|i| !cx.grammar.is_trivia(i.kind()))
        .collect();
    fn creates(n: &SyntaxNode, c: &Crowded) -> bool {
        if c.creations.contains(&n.kind()) {
            n.children().any(|i| i.kind() == c.initializer)
        } else {
            n.kind() == c.assignment && n.children().last().is_some_and(|i| creates(&i, c))
        }
    }
    (c.nested.contains(&node.kind()) && items.first().is_some_and(|i| i.kind() == node.kind()))
        || (items.len() >= 3 && items.iter().all(|i| c.assignments.contains(&i.kind())))
        || (items.len() >= 2 && items.iter().any(|i| creates(i, c)))
}

/// `new T(...) { ... }` with `initializer_group: creation`: the whole is one group, so the
/// initializer breaks with the type and arguments.
pub fn creation_group(cx: &FormatCtx<'_>, creation: Doc) -> Doc {
    if cx
        .options
        .is(core_config::opt::INITIALIZER_GROUP, "creation")
    {
        doc::group(creation)
    } else {
        creation
    }
}

/// Is the list `node` the initializer of one of the `creations`, in the group of `creation_group`
/// (it has none of its own)?
pub fn in_creation_group(cx: &FormatCtx<'_>, node: &SyntaxNode, creations: &[SyntaxKind]) -> bool {
    cx.options
        .is(core_config::opt::INITIALIZER_GROUP, "creation")
        && node.parent().is_some_and(|p| creations.contains(&p.kind()))
}

/// `open item, item, item close` in a group; the node's directives `BreakAll` and `KeepTogether`
/// override the style's layout. Separator tokens are re-created from `style.separator`; their
/// comments are kept.
pub fn delimited_list<'a>(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    style: impl Into<StyleOf<'a>>,
) -> Result<Doc, FormatError> {
    list_of(cx, node, container(cx, node)?, style.into())
}

/// [`delimited_list`] for the delimiters `open` and `close` among the children of `node`; the
/// other children are the caller's business.
pub fn delimited_list_between(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    open: &SyntaxToken,
    close: &SyntaxToken,
    style: &ListStyle,
) -> Result<Doc, FormatError> {
    list_of(
        cx,
        node,
        container_between(cx, node, Some((open, close)), style.unwrap)?,
        style.into(),
    )
}

/// [`delimited_list`] for the children of `items` between the delimiters `open` and `close`, which
/// stand outside it, in `node`.
pub fn delimited_list_around<'a>(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    items: &SyntaxNode,
    open: &SyntaxToken,
    close: &SyntaxToken,
    style: impl Into<StyleOf<'a>>,
) -> Result<Doc, FormatError> {
    list_of(
        cx,
        node,
        super::container_around(cx, items, open, close)?,
        style.into(),
    )
}

fn list_of(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    c: super::Container,
    style: StyleOf<'_>,
) -> Result<Doc, FormatError> {
    let owned;
    let style = match style {
        StyleOf::Given(s) => s,
        StyleOf::By(f) => {
            owned = f(&c.facts());
            &owned
        }
    };
    let g = cx.grammar;
    // The separator goes right after an item and its trailing comments after the separator:
    // `b, // c` and `b, /* c */` whether or not the source had a comma.
    let count = c.slots.len();
    let trailing = match style.trailing_comma {
        // (a list that never breaks has no place for it)
        _ if style.layout == ListLayout::Flat => TrailingComma::Never,
        TrailingComma::AsSource if c.slots.last().is_some_and(|s| s.sep.is_some()) => {
            TrailingComma::WhenBroken
        }
        TrailingComma::AsSource => TrailingComma::Never,
        t => t,
    };
    // Sparse (no allocation for a list without such comments): the slot and its last token.
    let mut tails: Vec<(usize, SyntaxToken)> = Vec::new();
    for (i, s) in c.slots.iter().enumerate() {
        let keeps = if i + 1 < count {
            s.sep.is_none()
        } else {
            trailing != TrailingComma::Never
        };
        if let Some(t) = (keeps && !s.hole)
            .then(|| s.last_token(cx))
            .flatten()
            .filter(|t| comments::has_trailing_comment(g, t))
        {
            cx.detach_trailing(&t);
            tails.push((i, t));
        }
    }
    let mut items = render_slots(cx, &c.slots, style.ignore_marks)?;
    let mut tail_comments: Vec<(usize, Doc)> = tails
        .iter()
        .map(|(i, t)| (*i, cx.reattach_trailing(t)))
        .collect();
    // Inline block comments in front of the closing delimiter stay against it; the others stand
    // on lines of their own inside the list.
    let mut dangling = comments::leading_comments(g, &c.close);
    let inline_close = !items.is_empty()
        && !dangling.is_empty()
        && dangling
            .iter()
            .all(|c| c.kind == comments::CommentKind::Block && c.breaks_after == 0);
    if inline_close {
        dangling.clear();
    }
    let open_comments = !comments::trailing_comments(g, &c.open).is_empty();
    // Comments before the opening and after the closing delimiter belong outside the group: a
    // comment must not force the list itself to break.
    let before = cx.leading_comments_doc(&c.open);
    let after = cx.trailing_comments_doc(&c.close);
    let opening = doc::concat(vec![
        cx.token_text(&c.open),
        if style.open_comments_own_line && open_comments {
            // (a line comment of the header that waits for the end of the line stands there too)
            doc::indent(doc::concat(vec![
                doc::suffix_inside(),
                dangling_comments(&comments::trailing_comments(g, &c.open), false),
            ]))
        } else if style.open_comments_own_line {
            doc::concat(vec![
                doc::indent(doc::suffix_inside()),
                open_comments_doc(
                    cx,
                    &comments::trailing_comments(g, &c.open),
                    !items.is_empty(),
                    style.padding && !items.is_empty(),
                ),
            ])
        } else {
            open_comments_doc(
                cx,
                &comments::trailing_comments(g, &c.open),
                !items.is_empty(),
                style.padding && !items.is_empty(),
            )
        },
    ]);
    let closing = if inline_close && style.padding {
        // (the padding goes after the comment: `{ a /* c */ }`)
        doc::concat(vec![
            cx.leading_comments_doc(&c.close),
            cx.token_text(&c.close),
        ])
    } else if inline_close {
        cx.close_token(&c.close)
    } else {
        cx.token_text(&c.close)
    };

    if items.is_empty() && dangling.is_empty() && !open_comments && c.prefix.is_none() {
        return Ok(doc::concat(vec![
            before,
            if style.leading_line {
                doc::lit(" ")
            } else {
                Doc::Nil
            },
            opening,
            if style.expand_empty {
                doc::hardline()
            } else {
                doc::lit(style.empty)
            },
            closing,
            after,
        ]));
    }

    if style.rows
        && c.prefix.is_none()
        && c.slots.len() >= 4
        && !commented(cx, node, &c.open, &c.close)
    {
        let els: Option<Vec<_>> = c.slots.iter().map(|s| s.element()).collect();
        let columns = els.and_then(|els| tabular::columns(cx, &els.iter().collect::<Vec<_>>()));
        if let Some(columns) = columns {
            let docs = items
                .iter_mut()
                .zip(&c.slots)
                .map(|(i, s)| {
                    let comma = if s.sep.is_some() {
                        doc::lit(",")
                    } else {
                        Doc::Nil
                    };
                    doc::concat(vec![std::mem::replace(&mut i.doc, Doc::Nil), comma])
                })
                .collect();
            let table = tabular::rows(docs, columns, &doc::line());
            return Ok(doc::concat(vec![
                before,
                doc::group(doc::concat(vec![
                    opening,
                    doc::indent(doc::concat(vec![doc::hardline(), table])),
                    doc::hardline(),
                    closing,
                ])),
                after,
            ]));
        }
    }

    let flat = style.layout == ListLayout::Flat
        || (style.break_from > 0
            && c.slots.len() < style.break_from
            && !commented(cx, node, &c.open, &c.close));
    let (line, soft) = if flat {
        (doc::lit(" "), Doc::Nil)
    } else {
        (doc::line(), doc::softline())
    };
    let pad = if style.padding { line.clone() } else { soft };
    let broken = style.broken_separator.unwrap_or(style.separator);
    let sep = match style.broken_separator {
        Some(b) => doc::if_break(doc::lit(b), doc::lit(style.separator)),
        None => doc::lit(style.separator),
    };
    let last = items.len().saturating_sub(1);
    // A hole (`[a, , b]`) is its separator: after the last item that comma is part of the list;
    // after a `#final` item (a rest element) no trailing comma is allowed.
    let (last_hole, last_final) = items.last().map_or((false, false), |i| {
        (i.hole, g.has_tag(i.last.kind(), "final"))
    });
    let fill = style.layout == ListLayout::Fill
        || (style.fill_below > 0 && c.slots.iter().all(|s| s.source_len(cx) < style.fill_below));
    // (a fill measures its contents flat: its trailing comma asks the group of the whole list)
    let fill_id = fill.then(doc::new_group_id);
    let mut fill_parts: Vec<Doc> = Vec::new();
    let mut lead = Vec::new();
    if !items.is_empty() || c.prefix.is_some() {
        lead.push(pad.clone());
    }
    if let Some(prefix) = &c.prefix {
        lead.push(cx.format(prefix)?);
        lead.push(doc::lit(" "));
    }
    let mut inner = Vec::new();
    for i in 0..items.len() {
        if i > 0 {
            // (a blank line in a fill is a hard break: the fill must not print `, ` before it)
            // (and after a line comment, which ends its line)
            let line_comment = items[i - 1].sep.as_ref().is_some_and(|t| {
                comments::trailing_comments(g, t)
                    .iter()
                    .any(|c| c.kind != comments::CommentKind::Block)
            });
            let base = if fill && (items[i].blank_before > 0 || line_comment) {
                doc::hardline()
            } else {
                line.clone()
            };
            let between = gap(
                cx,
                &items[i - 1],
                &items[i],
                base,
                if flat { 0 } else { style.max_blank_lines },
                style.force_blank,
                style.blank_breaks,
            );
            // (an empty item, as in `A<,>`, follows its separator directly)
            let between = if !items[i].hole && items[i].last.text_range().is_empty() {
                Doc::Nil
            } else {
                between
            };
            if fill {
                fill_parts.push(doc::concat(std::mem::take(&mut inner)));
                fill_parts.push(between);
            } else {
                inner.push(between);
            }
        }
        inner.push(std::mem::replace(&mut items[i].doc, Doc::Nil));
        // (`x: y,` kept as written in a list of `;` members ends with its separator too)
        let own_sep = !style.separator.is_empty()
            && items[i].verbatim
            && items[i].last_token(cx).is_some_and(|t| {
                t.text() == style.separator
                    || (matches!(t.text(), ";" | ",") && matches!(style.separator, ";" | ","))
            });
        let (directives, after_sep) = separator_comments(cx, &items[i], i != last && !own_sep);
        for d in &directives {
            inner.push(crate::context::comment_doc_in(d, &cx.comment_style));
        }
        if !directives.is_empty() {
            inner.push(doc::hardline());
        }
        inner.push(match (i == last, trailing) {
            _ if own_sep => Doc::Nil,
            (false, _) => sep.clone(),
            (true, _) if last_hole => doc::lit(style.separator),
            (true, _) if last_final => Doc::Nil,
            (true, TrailingComma::Never) => Doc::Nil,
            (true, TrailingComma::Always) => doc::lit(broken),
            (true, _) => match fill_id {
                Some(id) => doc::if_break_in(id, doc::lit(broken), Doc::Nil),
                None => doc::if_break(doc::lit(broken), Doc::Nil),
            },
        });
        if let Some((_, d)) = tail_comments
            .iter_mut()
            .find(|(j, d)| *j == i && !d.is_nil())
        {
            inner.push(std::mem::replace(d, Doc::Nil));
        }
        inner.push(after_sep);
    }
    let blank_before_close = style.keep_blank_before_end_comments
        && !dangling.is_empty()
        && comments::blank_lines_before(g, &c.close) > 0;
    inner.push(super::dangling_comments_in(
        &cx.comment_style,
        &dangling,
        blank_before_close,
    ));
    let inner = if fill {
        fill_parts.push(doc::concat(inner));
        doc::fill(fill_parts)
    } else {
        doc::concat(inner)
    };
    // The items in a group of their own, after the opening delimiter and its line break.
    let inner = if (style.hang && c.slots.len() > 1) || style.inner_id.is_some() {
        // (a magic trailing comma puts each item on a line of its own)
        let magic = style.layout == ListLayout::MagicTrailingComma
            && c.slots.last().is_some_and(|s| s.sep.is_some());
        match style.inner_id {
            Some(id) => doc::group_with_id(id, inner),
            None if magic => doc::group_broken(inner),
            None => doc::group(inner),
        }
    } else {
        inner
    };
    lead.push(if style.cap > 0 {
        doc::cap(style.cap, inner)
    } else {
        inner
    });
    let inner = doc::concat(lead);
    let mut body_parts = Vec::new();
    if style.leading_line {
        // (a line comment ends the line before it)
        let mut before = c.open.prev_token();
        while let Some(t) = before.as_ref().filter(|t| cx.grammar.is_trivia(t.kind())) {
            before = t.prev_token();
        }
        body_parts.push(
            if before.is_some_and(|t| super::ends_in_line_comment(cx, &t)) {
                doc::hardline()
            } else {
                doc::line()
            },
        );
    }
    let close_pad = if style.hug_close && dangling.is_empty() {
        Doc::Nil
    } else {
        pad
    };
    // A flat list has no line breaks of its own to indent; a list nested in it indents itself.
    let inner = if flat {
        inner
    } else {
        (0..style.indent_levels.max(1)).fold(inner, |d, _| doc::indent(d))
    };
    body_parts.extend([opening, inner, close_pad, closing]);
    let body = doc::concat(body_parts);

    let d = cx.directives_of(node);
    let broken = if flat {
        false
    } else if style.force_break
        || (style.break_from > 0
            && (c.slots.len() >= style.break_from || commented(cx, node, &c.open, &c.close)))
        || d.has(&Directive::BreakAll)
    {
        true
    } else if d.has(&Directive::KeepTogether) {
        false
    } else {
        match style.layout {
            ListLayout::Fit | ListLayout::Flat | ListLayout::Fill => false,
            ListLayout::MagicTrailingComma => c.slots.last().is_some_and(|s| s.sep.is_some()),
            ListLayout::Break => !items.is_empty(),
            ListLayout::PreserveBreak => {
                !items.is_empty() && spans_lines(cx, node, &c.open, &c.close)
            }
            ListLayout::PreserveFirstBreak => {
                !items.is_empty() && breaks_after_open(cx, node, &c.open)
            }
            ListLayout::PreserveItemBreak => !items.is_empty() && item_breaks(cx, node, &c),
        }
    };
    let list = if let Some(id) = fill_id.or(style.id) {
        let body = if broken {
            doc::concat(vec![body, doc::break_parent()])
        } else {
            body
        };
        doc::group_with_id(id, body)
    } else if broken {
        doc::group_broken(body)
    } else if style.shared {
        body
    } else {
        doc::group(body)
    };
    Ok(doc::concat(vec![before, list, after]))
}

/// Comments after the opening delimiter. A block comment sits against the delimiter and is
/// followed by a space when items follow it on the same line: `(/* a */ 1)`.
fn open_comments_doc(
    cx: &FormatCtx<'_>,
    cs: &[comments::Comment],
    items_follow: bool,
    padded: bool,
) -> Doc {
    let mut parts = Vec::new();
    for c in cs {
        if c.kind == comments::CommentKind::Block {
            if padded {
                parts.push(doc::lit(" "));
            }
            parts.push(crate::context::verbatim_text(
                &cx.comment_style.line_text(c),
            ));
            if items_follow
                && !padded
                && !(cx.comment_style.keep_tight && !crate::context::gap_follows(c))
            {
                parts.push(doc::if_break(Doc::Nil, doc::lit(" ")));
            }
        } else {
            parts.push(crate::context::trailing_comments_doc(
                &cx.comment_style,
                std::slice::from_ref(c),
            ));
        }
    }
    doc::concat(parts)
}

/// Does the source between the opening and the closing delimiter contain a line break? Trivia
/// outside the delimiters (the node's own leading and trailing trivia) do not count.
/// Does a comment stand between the delimiters?
fn commented(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    open: &SyntaxToken,
    close: &SyntaxToken,
) -> bool {
    let range = TextRange::new(open.text_range().end(), close.text_range().start());
    node.descendants_with_tokens()
        .any(|e| cx.grammar.has_tag(e.kind(), "comment") && range.contains_range(e.text_range()))
}

fn spans_lines(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    open: &SyntaxToken,
    close: &SyntaxToken,
) -> bool {
    let range = TextRange::new(open.text_range().start(), close.text_range().start());
    cx.has_line_break(node, range)
}

/// Does a line break separate two items, or stand both after the opening and before the closing
/// delimiter? (A break before the closing one after the separator of the last item counts.)
fn item_breaks(cx: &FormatCtx<'_>, node: &SyntaxNode, c: &super::Container) -> bool {
    let g = cx.grammar;
    let ends = |s: &super::Slot| s.sep.clone().or_else(|| s.last_token(cx));
    let breaks = |s: &super::Slot| ends(s).is_some_and(|t| comments::break_after(g, &t));
    c.slots.windows(2).any(|w| breaks(&w[0]))
        || (c.slots.last().is_some_and(breaks) && breaks_after_open(cx, node, &c.open))
}

/// Is there a line break between the opening delimiter and the first token after it that is not
/// trivia?
fn breaks_after_open(cx: &FormatCtx<'_>, node: &SyntaxNode, open: &SyntaxToken) -> bool {
    let g = cx.grammar;
    let mut next = open.next_token();
    while let Some(t) = &next {
        if !g.is_trivia(t.kind()) {
            break;
        }
        next = t.next_token();
    }
    let end = next.map_or(node.text_range().end(), |t| t.text_range().start());
    cx.has_line_break(node, TextRange::new(open.text_range().end(), end))
}
