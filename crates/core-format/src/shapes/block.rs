//! concept: block-and-statements
//! what: Braced blocks and statement sequences with blank-line rules.
//! tools: Prettier statements, google-java-format blocks, ktlint curly-spacing
//! reads: tag:block

use super::{BlankRule, Rendered, Slot, container, container_between, gap, render_slots};
use crate::FormatCtx;
use crate::comments::{self, Comment};
use crate::doc::{self, Doc};
use crate::error::FormatError;
use core_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

#[derive(Clone, Debug)]
pub struct BlockStyle {
    /// Blank lines between items kept from the source (`usize::MAX`: all of them, and a blank
    /// line before the closing delimiter stays too).
    pub max_blank_lines: usize,
    /// What stands between the delimiters of an empty block.
    pub empty: &'static str,
    /// Items between which a blank line is required.
    pub force_blank: Option<BlankRule>,
    /// An empty block puts the closing delimiter on a line of its own instead of `empty`.
    pub expand_empty: bool,
    /// An empty block is `empty` when its line fits, else the closing delimiter goes on a line of its own.
    pub empty_fits: bool,
    /// Items that share a source line (no comment between) stay on one line, separated by a space.
    pub keep_same_line: bool,
    /// A blank line after the opening delimiter stays.
    pub keep_leading_blank: bool,
    /// A blank line before the closing delimiter stays (google-java-format: before the `}` that an
    /// `else` or `catch` follows).
    pub keep_trailing_blank: bool,
    /// The items are not indented inside the delimiters (a C++ namespace).
    pub flat: bool,
    /// A block of one item and no comments stays on one line, `{ item }`, when it fits.
    pub fit_single: bool,
    /// The width of the signature before the block written on one line, when the source breaks it
    /// over several lines: the block stays on one line when signature and block fit one line (0: the
    /// block fits the line it stands on).
    pub fit_prefix: usize,
    /// Items of these kinds get a blank line before them by `blank_mode` (`never`, `always`, or
    /// `logical_block`: unless a comment stands in front); `leave` or no kinds: as the source has.
    pub blank_before: Vec<SyntaxKind>,
    pub blank_mode: &'static str,
    /// A comment after the opening `{` moves inside, to a line of its own (a comment in front of
    /// the brace stays there): see [`block_open_inside`].
    pub open_comment_inside: bool,
}

impl BlockStyle {
    /// What `Default` gives, for `const` styles: `BlockStyle { .. BlockStyle::DEFAULT }`.
    pub const DEFAULT: BlockStyle = BlockStyle {
        max_blank_lines: 1,
        empty: "",
        force_blank: None,
        expand_empty: false,
        empty_fits: false,
        keep_same_line: false,
        keep_leading_blank: false,
        keep_trailing_blank: false,
        flat: false,
        fit_single: false,
        fit_prefix: 0,
        blank_before: Vec::new(),
        blank_mode: "leave",
        open_comment_inside: false,
    };
}

impl Default for BlockStyle {
    fn default() -> Self {
        BlockStyle::DEFAULT
    }
}

/// The parts of a compound statement that follow its first block: the kinds of the clauses
/// (`catch`, `finally`) and the keywords (`else`).
#[derive(Clone, Copy, Debug)]
pub struct Continuations<'a> {
    pub clauses: &'a [SyntaxKind],
    pub words: &'a [&'a str],
}

impl Continuations<'_> {
    /// `base` for a block of a compound statement: an empty block that is part of a longer
    /// statement keeps its closing delimiter on a line of its own, and a blank line before the
    /// closing delimiter stays when a clause or keyword follows the block.
    pub fn style(&self, cx: &FormatCtx<'_>, block: &SyntaxNode, base: BlockStyle) -> BlockStyle {
        BlockStyle {
            expand_empty: block.children().next().is_none() && self.within(cx, block),
            keep_trailing_blank: self.follows(cx, block),
            ..base
        }
    }

    /// Does the next significant element after `block` start a clause or is a keyword of the set?
    fn follows(&self, cx: &FormatCtx<'_>, block: &SyntaxNode) -> bool {
        let mut next = block.next_sibling_or_token();
        while let Some(e) = &next {
            if !matches!(e, SyntaxElement::Token(t) if cx.grammar.is_trivia(t.kind())) {
                break;
            }
            next = e.next_sibling_or_token();
        }
        next.is_some_and(|e| match &e {
            SyntaxElement::Node(n) => self.clauses.contains(&n.kind()),
            SyntaxElement::Token(t) => self.words.contains(&t.text()),
        })
    }

    /// Is `block` part of a longer statement: the body of a clause, of a `#try` that has one, or
    /// of a statement that has a keyword of the set?
    fn within(&self, cx: &FormatCtx<'_>, block: &SyntaxNode) -> bool {
        let Some(parent) = block.parent() else {
            return false;
        };
        self.clauses.contains(&parent.kind())
            || (cx.grammar.has_tag(parent.kind(), "try")
                && parent.children().any(|c| self.clauses.contains(&c.kind())))
            || parent
                .children_with_tokens()
                .any(|c| c.as_token().is_some_and(|t| self.words.contains(&t.text())))
    }
}

/// Where a labeled statement puts its label.
#[derive(Clone, Copy, Debug, Default)]
pub struct LabelStyle {
    /// The body goes on the next line (at the indentation of the statement), else after the label.
    pub body_on_next_line: bool,
    /// Levels the label moves out of the statement's indentation.
    pub outdent: usize,
    /// A blank line after the label in the source stays.
    pub keep_blank: bool,
}

/// A labeled statement: the `head` (`label:`), then the `body`. A `bare` body (an empty
/// statement) follows the head directly.
pub fn labeled(head: Doc, body: Doc, style: LabelStyle, bare: bool) -> Doc {
    let head = if style.outdent > 0 {
        doc::outdent(style.outdent, head)
    } else {
        head
    };
    let sep = if bare && !style.body_on_next_line {
        Doc::Nil
    } else if style.body_on_next_line {
        doc::hardline()
    } else {
        doc::lit(" ")
    };
    doc::concat(vec![head, sep, body])
}

/// A `label: body` node (`#labeled`): `print` prints a run of its elements (the label with its
/// colon, then the body). A node of fewer than three elements is a shape error.
pub fn labeled_statement(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    style: LabelStyle,
    print: &dyn Fn(&[SyntaxElement]) -> Result<Doc, FormatError>,
) -> Result<Doc, FormatError> {
    let els = crate::seq::kids(cx, node);
    if els.len() < 3 {
        return Err(FormatError::Shape("labeled statement".into()));
    }
    let bare = els[2]
        .as_node()
        .is_some_and(|b| cx.grammar.has_tag(b.kind(), "empty-statement"));
    let body = print(&els[2..])?;
    let blank = style.keep_blank
        && !bare
        && style.body_on_next_line
        && cx
            .first_token(node)
            .and_then(|_| match &els[2] {
                SyntaxElement::Node(n) => cx.first_token(n),
                SyntaxElement::Token(t) => Some(t.clone()),
            })
            .is_some_and(|t| comments::blank_lines_before(cx.grammar, &t) > 0);
    let body = if blank {
        doc::concat(vec![doc::hardline(), body])
    } else {
        body
    };
    Ok(labeled(print(&els[..2])?, body, style, bare))
}

/// `open`, the items one per line and indented, `close`. An empty block is `open close`. Separator
/// tokens between items are kept as written.
pub fn block(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    style: &BlockStyle,
) -> Result<Doc, FormatError> {
    // (a comment of the header that waits for the end of the line stands inside as well: it would
    // follow the brace, where the next format moves it inside)
    let inside = style.open_comment_inside
        && node.first_token().is_some_and(|t| {
            t.text() == "{"
                && (comments::has_trailing_comment(cx.grammar, &t) || header_line_comment(cx, &t))
        })
        && opens_inside(cx, node);
    block_of(cx, container(cx, node)?, style, inside)
}

/// [`block`] where comments after the opening delimiter move inside, to lines of their own; with
/// `open_comment_inside_parents` only in a body whose parent has one of the kinds.
pub fn block_open_inside(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    style: &BlockStyle,
) -> Result<Doc, FormatError> {
    block_of(cx, container(cx, node)?, style, opens_inside(cx, node))
}

/// Does the body `node` move the comments after its opening delimiter inside
/// ([`block_open_inside`])?
pub fn opens_inside(cx: &FormatCtx<'_>, node: &SyntaxNode) -> bool {
    let parents = core_config::opt::OPEN_COMMENT_INSIDE_PARENTS;
    cx.options.strings(parents).next().is_none()
        || node
            .parent()
            .is_some_and(|p| cx.options.list_has(parents, cx.grammar.name(p.kind())))
}

/// The body `els` of `node` when it is `{` and `}` only, kept on one line (or split when the
/// source breaks after `{`); `None` when it holds comments that must stay in the body, or one
/// that [`block_open_inside`] moves inside.
pub fn empty_braces(cx: &FormatCtx<'_>, node: &SyntaxNode, els: &[SyntaxElement]) -> Option<Doc> {
    let [SyntaxElement::Token(open), SyntaxElement::Token(close)] = els else {
        return None;
    };
    if open.text() != "{" || close.text() != "}" {
        return None;
    }
    if !comments::leading_comments(cx.grammar, close).is_empty()
        || (comments::has_trailing_comment(cx.grammar, open) && opens_inside(cx, node))
    {
        return None;
    }
    let gap = if comments::break_after(cx.grammar, open) {
        doc::hardline()
    } else if open.text_range().end() != close.text_range().start() {
        doc::lit(" ")
    } else {
        doc::lit("")
    };
    Some(doc::concat(vec![cx.token(open), gap, cx.token(close)]))
}

/// [`block`] for the delimiters `open` and `close` among the children of `node`.
pub fn block_between(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    open: &SyntaxToken,
    close: &SyntaxToken,
    style: &BlockStyle,
) -> Result<Doc, FormatError> {
    block_of(
        cx,
        container_between(cx, node, Some((open, close)), &[])?,
        style,
        false,
    )
}

/// A braced body of entries of the kinds of `single_line_body_kinds` that is on one line in the
/// source stays on it, its entries a blank apart (`{ A, B }`); `None` for any other body.
pub fn single_line_body(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    els: &[SyntaxElement],
) -> Option<Result<Doc, FormatError>> {
    let [_, entries @ .., _] = els else {
        return None;
    };
    let kinds = |e: &SyntaxElement| {
        cx.options.list_has(
            core_config::opt::SINGLE_LINE_BODY_KINDS,
            cx.grammar.name(e.kind()),
        )
    };
    if entries.is_empty() || !entries.iter().all(kinds) || crate::seq::multiline(cx, node) {
        return None;
    }
    let all: Result<Vec<_>, _> = els.iter().map(|e| crate::seq::el(cx, e)).collect();
    Some(all.map(|d| doc::join(&doc::lit(" "), d)))
}

/// A statement `stmt` (printed as `d`) of one child node of a kind of `kinds` ends in `;` when
/// the lines of its block break and stays as it is on one line (`{ return x }`, `{ return x; }`
/// below each other). A block that is the body of a node of `except_in` (a match arm) never gets
/// one.
pub fn terminator_when_broken(
    cx: &FormatCtx<'_>,
    stmt: &SyntaxNode,
    d: Doc,
    kinds: &[SyntaxKind],
    except_in: &[SyntaxKind],
) -> Doc {
    let ks = crate::seq::kids(cx, stmt);
    let [SyntaxElement::Node(e)] = ks.as_slice() else {
        return d;
    };
    let in_body = stmt
        .parent()
        .and_then(|b| b.parent())
        .is_some_and(|a| except_in.contains(&a.kind()));
    if in_body || !kinds.contains(&e.kind()) {
        return d;
    }
    doc::concat(vec![d, doc::if_break(doc::lit(";"), doc::nil())])
}

/// `{ stmt }`: a block (its first `{` to its last `}`) of one statement of a kind of `kinds` that
/// has one child (no terminator) and no comment, and prints on one line; `None` for any other.
pub fn one_statement_block(
    cx: &FormatCtx<'_>,
    block: &SyntaxNode,
    kinds: &[core_syntax::SyntaxKind],
) -> Option<Doc> {
    let all = crate::seq::kids(cx, block);
    let from = all.iter().position(|e| crate::seq::is_tok(e, "{"))?;
    let [open, SyntaxElement::Node(st), close] = &all[from..] else {
        return None;
    };
    if !crate::seq::is_tok(open, "{")
        || !crate::seq::is_tok(close, "}")
        || !kinds.contains(&st.kind())
        || crate::seq::kids(cx, st).len() != 1
    {
        return None;
    }
    // (comments in front of the block belong to it in the tree, but not to its inside)
    let (SyntaxElement::Token(o), SyntaxElement::Token(c)) = (open, close) else {
        return None;
    };
    let inside = o.text_range().end()..c.text_range().start();
    let comment = block.descendants_with_tokens().any(|e| {
        matches!(&e, SyntaxElement::Token(t) if cx.grammar.has_tag(t.kind(), "comment")
            && inside.contains(&t.text_range().start()))
    });
    if comment {
        return None;
    }
    let d = cx.format(st).ok()?;
    d.flat_width()?;
    Some(doc::concat(vec![doc::lit("{ "), d, doc::lit(" }")]))
}

/// `head { stmt }` on one line when `block` is a [`one_statement_block`] and it fits, else
/// `normal` (the head and the block on lines of their own).
pub fn one_statement_or_block(
    cx: &FormatCtx<'_>,
    block: &SyntaxNode,
    kinds: &[core_syntax::SyntaxKind],
    head: Doc,
    normal: Doc,
) -> Doc {
    match one_statement_block(cx, block, kinds) {
        Some(b) => doc::conditional_group(vec![doc::concat(vec![head, doc::lit(" "), b]), normal]),
        None => normal,
    }
}

/// Comments in front of or after an opening delimiter, which move to the first body line
/// (`if (c) // x` newline `{`).
pub fn open_comments(cx: &FormatCtx<'_>, open: &SyntaxToken) -> Vec<Comment> {
    let g = cx.grammar;
    // Leading comments a shape holds back are printed by that shape.
    let mut all = if cx.is_held_leading(open) {
        Vec::new()
    } else {
        comments::leading_comments(g, open)
    };
    all.extend(comments::trailing_comments(g, open));
    all
}

/// Does a token of the header in front of the body's `open` (the tokens of the node that holds
/// the body, before it) end in a line comment?
fn header_line_comment(cx: &FormatCtx<'_>, open: &SyntaxToken) -> bool {
    let g = cx.grammar;
    let Some(header) = open.parent().and_then(|b| b.parent()) else {
        return false;
    };
    let start = header.text_range().start();
    let mut cur = open.prev_token();
    while let Some(p) = cur.filter(|p| p.text_range().start() >= start) {
        if !g.is_trivia(p.kind())
            && comments::trailing_comments(g, &p).iter().any(|c| {
                c.kind != comments::CommentKind::Block
                    && c.element.text_range().start() >= p.text_range().end()
            })
        {
            return true;
        }
        cur = p.prev_token();
    }
    false
}

/// `{ head body }`: an opening brace, an optional head on its line, the body indented below and
/// the closing brace. Comments after a head-less `{` move to the first body line and force the
/// break; otherwise it breaks when the source did or the body does.
pub fn headed_braces(
    cx: &FormatCtx<'_>,
    open: &SyntaxToken,
    close: &SyntaxToken,
    head: Option<Doc>,
    body: Doc,
    source_multiline: bool,
) -> Doc {
    let moved = if head.is_none() {
        open_comments(cx, open)
    } else {
        Vec::new()
    };
    let dangling = comments::leading_comments(cx.grammar, close);
    let broken = source_multiline || body.will_break() || !moved.is_empty() || !dangling.is_empty();
    let mut parts = vec![if moved.is_empty() {
        cx.token(open)
    } else {
        cx.token_text(open)
    }];
    if let Some(h) = head {
        parts.push(doc::lit(" "));
        parts.push(h);
    }
    parts.push(doc::indent(doc::concat(vec![
        super::dangling_comments_in(&cx.comment_style, &moved, false),
        doc::line(),
        body,
        super::dangling_comments_in(&cx.comment_style, &dangling, false),
    ])));
    parts.push(doc::line());
    parts.push(cx.token_text(close));
    parts.push(cx.trailing_comments_doc(close));
    let all = doc::concat(parts);
    if broken {
        doc::group_broken(all)
    } else {
        doc::group(all)
    }
}

fn block_of(
    cx: &FormatCtx<'_>,
    c: super::Container,
    style: &BlockStyle,
    open_inside: bool,
) -> Result<Doc, FormatError> {
    let g = cx.grammar;
    let moved: Vec<Comment> = if open_inside {
        open_comments(cx, &c.open)
    } else {
        Vec::new()
    };
    let header_comment = open_inside && header_line_comment(cx, &c.open);
    let Some(first) = c.slots.first() else {
        let ends = ends_of(cx, &c.open, &c.close, &moved, header_comment);
        return Ok(braces_of(cx, ends, &c.close, None, false, &moved, style));
    };
    let lead_blank = if moved.is_empty() {
        style.keep_leading_blank && blank_before(cx, &first.node)
    } else {
        // A blank line after the comment that moved inside stays.
        cx.first_token(&first.node)
            .is_some_and(|t| comments::blank_lines_before(g, &t) > 0)
    };
    let ends = ends_of(cx, &c.open, &c.close, &moved, header_comment);
    // (a body that holds a block of its own, `SCOPE_EXIT { a(); };`, is no short body; a lambda's is)
    let nested = |n: &SyntaxNode| {
        n.descendants().any(|d| {
            g.has_tag(d.kind(), "block")
                && d.parent().is_some_and(|p| !g.has_tag(p.kind(), "function"))
        })
    };
    let single = c.slots.len() == 1 && moved.is_empty() && !nested(&first.node);
    let mut rendered = render_slots(cx, &c.slots, true)?;
    for i in 1..rendered.len() {
        if style.blank_before.contains(&rendered[i].first.kind()) {
            // (a comment in front, a comment at the end of the line before or a directive before keeps the source)
            let last = &rendered[i - 1].last;
            let directive = cx.last_token(last).is_some_and(|t| {
                t.parent_ancestors()
                    .any(|n| g.has_tag(n.kind(), "directive"))
            });
            let comment = directive
                || cx
                    .first_token(&rendered[i].first)
                    .is_some_and(|t| !comments::leading_comments(g, &t).is_empty())
                || cx
                    .last_token(last)
                    .is_some_and(|t| !comments::trailing_comments(g, &t).is_empty());
            let item = &mut rendered[i];
            item.blank_before = match style.blank_mode {
                "never" => 0,
                "always" => item.blank_before.max(1),
                "logical_block" if !comment => item.blank_before.max(1),
                _ => item.blank_before,
            };
        }
    }
    let items = sequence_items(
        cx,
        rendered,
        style.max_blank_lines,
        style.force_blank,
        style.keep_same_line,
    );
    if style.fit_single
        && single
        && !lead_blank
        && comments::leading_comments(g, &c.close).is_empty()
        && !(style.keep_trailing_blank && comments::blank_lines_before(g, &c.close) > 0)
    {
        let Ends {
            opening, closing, ..
        } = ends;
        let parts = |items| {
            vec![
                opening.clone(),
                doc::indent(doc::concat(vec![doc::line(), items])),
                doc::line(),
                closing.clone(),
            ]
        };
        if style.fit_prefix > 0 {
            let items = doc::shared(items);
            let flat = doc::group(doc::concat(parts(items.clone())));
            let width = flat.flat_width().map(|w| w + style.fit_prefix + 1);
            let apart = doc::group_broken(doc::concat(parts(items)));
            return Ok(match width {
                Some(w) => doc::fits_below(0, w, flat, apart),
                None => apart,
            });
        }
        // (shared: a header that breaks prints the body over lines from a copy of this group)
        return Ok(doc::label(
            doc::SHORT_BODY,
            doc::group(doc::concat(parts(doc::shared(items)))),
        ));
    }
    Ok(braces_of(
        cx,
        ends,
        &c.close,
        Some(items),
        lead_blank,
        &moved,
        style,
    ))
}

/// Blank lines the source has in front of the node (comments in front of it excluded).
pub fn blank_before(cx: &FormatCtx<'_>, node: &SyntaxNode) -> bool {
    super::leading_info(cx, node).is_ok_and(|(blank, ..)| blank > 0)
}

/// `open`, a body already laid out (`None`: nothing in it), `close`, with the comments in front
/// of `close` inside, after the body. `lead_blank`: a blank line stays after `open`.
pub fn braces(
    cx: &FormatCtx<'_>,
    open: &SyntaxToken,
    close: &SyntaxToken,
    body: Option<Doc>,
    lead_blank: bool,
    style: &BlockStyle,
) -> Doc {
    let ends = ends_of(cx, open, close, &[], false);
    braces_of(cx, ends, close, body, lead_blank, &[], style)
}

/// The delimiters as printed. Made before the items are, so that the comments they own are
/// taken in source order.
struct Ends {
    opening: Doc,
    closing: Doc,
    /// A line comment of the header that waits for the end of the line goes inside the body.
    inside: bool,
}

fn ends_of(
    cx: &FormatCtx<'_>,
    open: &SyntaxToken,
    close: &SyntaxToken,
    moved: &[Comment],
    inside: bool,
) -> Ends {
    let opening = if moved.is_empty() {
        cx.token(open)
    } else {
        cx.token_text(open)
    };
    let closing = doc::concat(vec![cx.token_text(close), cx.trailing_comments_doc(close)]);
    Ends {
        opening,
        closing,
        inside,
    }
}

fn braces_of(
    cx: &FormatCtx<'_>,
    ends: Ends,
    close: &SyntaxToken,
    body: Option<Doc>,
    lead_blank: bool,
    moved: &[Comment],
    style: &BlockStyle,
) -> Doc {
    let g = cx.grammar;
    let dangling = comments::leading_comments(g, close);
    let Ends {
        opening,
        closing,
        inside,
    } = ends;
    let suffix = if inside {
        doc::suffix_inside()
    } else {
        Doc::Nil
    };
    if body.is_none() && dangling.is_empty() && moved.is_empty() {
        let suffix = if inside {
            doc::indent(suffix)
        } else {
            Doc::Nil
        };
        let d = doc::concat(vec![
            opening,
            suffix,
            if style.expand_empty {
                doc::hardline()
            } else if style.empty_fits && style.empty.is_empty() {
                doc::softline()
            } else if inside {
                // (the comments that moved inside end their last line: the group breaks)
                doc::if_break(doc::softline(), doc::lit(style.empty))
            } else {
                doc::lit(style.empty)
            },
            closing,
        ]);
        return if (style.empty_fits || inside) && !style.expand_empty {
            doc::group(d)
        } else {
            d
        };
    }
    let blank_before_close = body.is_some()
        && (!dangling.is_empty()
            || style.keep_trailing_blank
            || style.max_blank_lines == usize::MAX)
        && comments::blank_lines_before(g, close) > 0;
    // (a block of comments only keeps the blank line the source has behind its `{`)
    let comments_lead = body.is_none()
        && style.keep_leading_blank
        && !dangling.is_empty()
        && comments::blank_lines_before(g, close) > 0;
    let first_hardline = match (&body, lead_blank) {
        (None, _) => Doc::Nil,
        (Some(_), true) => doc::concat(vec![doc::hardline(), doc::hardline()]),
        (Some(_), false) => doc::hardline(),
    };
    let inner = doc::concat(vec![
        suffix,
        super::dangling_comments_in(&cx.comment_style, moved, false),
        first_hardline,
        if comments_lead {
            doc::hardline()
        } else {
            Doc::Nil
        },
        body.unwrap_or(Doc::Nil),
        super::dangling_comments_in(&cx.comment_style, &dangling, blank_before_close),
        // (a blank line between the last comment and the `}` stays where a blank before the `}` does)
        if (dangling.is_empty() && blank_before_close)
            || (style.keep_trailing_blank && dangling.last().is_some_and(|c| c.breaks_after >= 2))
        {
            doc::hardline()
        } else {
            Doc::Nil
        },
    ]);
    doc::concat(vec![
        opening,
        if style.flat {
            inner
        } else {
            doc::indent(inner)
        },
        doc::hardline(),
        closing,
    ])
}

/// Items one per line with the source's blank lines (at most `max_blank_lines`) between them.
pub fn statement_sequence(
    cx: &FormatCtx<'_>,
    items: &[SyntaxNode],
    max_blank_lines: usize,
) -> Result<Doc, FormatError> {
    statement_sequence_with(cx, items, max_blank_lines, None, false)
}

/// The blank lines in front of `first` that the source has (at most `max_blank_lines`), one line
/// break each, to follow the line break that ends the line before.
pub fn source_blank_lines(
    cx: &FormatCtx<'_>,
    first: Option<&SyntaxToken>,
    max_blank_lines: usize,
) -> Doc {
    let count = first.map_or(0, |t| comments::blank_lines_before(cx.grammar, t));
    doc::concat(
        (0..count.min(max_blank_lines))
            .map(|_| doc::hardline())
            .collect(),
    )
}

/// A line break, the blank lines the source has in front of the first item, and the items as a
/// [`statement_sequence`]: what follows a line that heads them (a rule line, `else`).
pub fn statements_after_break(
    cx: &FormatCtx<'_>,
    items: &[SyntaxNode],
    max_blank_lines: usize,
) -> Result<Doc, FormatError> {
    let first = items.first().and_then(|n| cx.first_token(n));
    Ok(doc::concat(vec![
        doc::hardline(),
        source_blank_lines(cx, first.as_ref(), max_blank_lines),
        statement_sequence(cx, items, max_blank_lines)?,
    ]))
}

/// [`statement_sequence`] with a rule for blank lines the source does not have.
pub fn statement_sequence_with(
    cx: &FormatCtx<'_>,
    items: &[SyntaxNode],
    max_blank_lines: usize,
    force_blank: Option<BlankRule>,
    keep_same_line: bool,
) -> Result<Doc, FormatError> {
    let slots: Vec<Slot> = items.iter().map(|n| Slot::new(n.clone())).collect();
    Ok(sequence_items(
        cx,
        render_slots(cx, &slots, true)?,
        max_blank_lines,
        force_blank,
        keep_same_line,
    ))
}

/// [`statement_sequence_with`] for the children of `node`, whose separator tokens (`;` after
/// `while (a);`) stay at the end of their statement.
pub fn statement_sequence_of(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    max_blank_lines: usize,
    force_blank: Option<BlankRule>,
    keep_same_line: bool,
) -> Result<Doc, FormatError> {
    let slots = super::slots_of(cx, node)?;
    Ok(sequence_items(
        cx,
        render_slots(cx, &slots, true)?,
        max_blank_lines,
        force_blank,
        keep_same_line,
    ))
}

fn sequence_items(
    cx: &FormatCtx<'_>,
    mut items: Vec<Rendered>,
    max_blank: usize,
    force_blank: Option<BlankRule>,
    keep_same_line: bool,
) -> Doc {
    let mut parts = Vec::new();
    for i in 0..items.len() {
        let start = parts.len();
        if i > 0 && label_then_empty(cx, &items[i - 1], &items[i]) {
            // (`fail:;`)
        } else if i > 0 && keep_same_line && shares_line(cx, &items[i - 1], &items[i]) {
            parts.push(doc::lit(" "));
        } else if i > 0 {
            parts.push(gap(
                cx,
                &items[i - 1],
                &items[i],
                doc::hardline(),
                max_blank,
                force_blank,
                false,
            ));
        }
        parts.push(std::mem::replace(&mut items[i].doc, Doc::Nil));
        if let Some(sep) = &items[i].sep {
            parts.push(cx.token(sep));
        }
        parts.push(doc::statement_end());
        // (the other branch of a conditional inside a statement continues it)
        // (only a language with `#else`-like chains has them)
        if i > 0
            && !cx.comment_style.chain_from.is_empty()
            && continues_statement(cx, &items[i].first)
        {
            let (hang, step) = (
                cx.options.int(core_config::opt::CONTINUATION_INDENT).max(1),
                cx.options.int(core_config::opt::INDENT_SIZE).max(1),
            );
            let item = doc::concat(parts.split_off(start));
            parts.push((0..(hang / step).max(1)).fold(item, |d, _| doc::indent(d)));
        }
    }
    doc::concat(parts)
}

/// Does `node` follow an `#else` or `#elif` whose `#if` stands inside the statement before it
/// (`x =\n#if A\n  1;\n#else\n  2;\n#endif`)? Its tokens are a continuation line of that statement.
fn continues_statement(cx: &FormatCtx<'_>, node: &SyntaxNode) -> bool {
    let g = cx.grammar;
    let directive = |n: &SyntaxNode| g.has_tag(n.kind(), "directive");
    let word = |n: &SyntaxNode| {
        n.descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .map(|t| t.text().to_string())
            .find(|t| !t.trim().is_empty() && t != "#")
    };
    // (a block after the `#else` is the body the `#if` branch has too: it is not a continuation)
    if g.has_tag(node.kind(), "block") {
        return false;
    }
    let Some(d) = node.prev_sibling().filter(directive) else {
        return false;
    };
    if !matches!(
        word(&d).as_deref(),
        Some("else" | "elif" | "elifdef" | "elifndef")
    ) {
        return false;
    }
    d.prev_sibling().is_some_and(|p| {
        !directive(&p)
            && p.children().any(|c| {
                directive(&c) && matches!(word(&c).as_deref(), Some("if" | "ifdef" | "ifndef"))
            })
    })
}

/// A label and the empty statement that follows it on the line of its colon (`fail:;`) stay together.
fn label_then_empty(cx: &FormatCtx<'_>, prev: &Rendered, next: &Rendered) -> bool {
    let g = cx.grammar;
    g.has_tag(prev.last.kind(), "goto-target")
        && g.has_tag(next.first.kind(), "empty-statement")
        && shares_line(cx, prev, next)
}

/// Do two neighbouring items stand on one source line, each of them written on one line, with
/// no comment or separator token between them?
fn shares_line(cx: &FormatCtx<'_>, prev: &Rendered, next: &Rendered) -> bool {
    let g = cx.grammar;
    let (Some(start), Some(end), Some(after)) = (
        cx.first_token(&prev.first),
        cx.last_token(&prev.last),
        cx.first_token(&next.first),
    ) else {
        return false;
    };
    let range = core_syntax::TextRange::new(start.text_range().start(), end.text_range().end());
    prev.sep.is_none()
        && !comments::break_after(g, &end)
        && !cx.has_line_break(&prev.first, range)
        && comments::trailing_comments(g, &end).is_empty()
        && comments::leading_comments(g, &after).is_empty()
}

/// The comments in front of the end of the file `node` (after its last item), each on a line of
/// its own with the blank line the source has before them; `None` when there are none.
pub fn end_comments(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    has_items: bool,
) -> Result<Option<Doc>, FormatError> {
    let eof = cx
        .last_token(node)
        .or_else(|| node.last_token())
        .ok_or_else(|| FormatError::Shape("File without tokens".into()))?;
    let trailing = comments::leading_comments(cx.grammar, &eof);
    if trailing.is_empty() {
        return Ok(None);
    }
    let mut parts = Vec::new();
    if has_items {
        parts.push(doc::hardline());
        if comments::blank_lines_before(cx.grammar, &eof) > 0 {
            parts.push(doc::hardline());
        }
    }
    parts.push(crate::context::leading_comments_doc(&trailing));
    Ok(Some(doc::concat(parts)))
}

/// A document of statements: the root's items as a [`statement_sequence_with`], then the comments
/// at the end of the file, which the zero-width end-of-file token owns.
pub fn document(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    max_blank_lines: usize,
    force_blank: Option<BlankRule>,
) -> Result<Doc, FormatError> {
    let items: Vec<SyntaxNode> = node.children().collect();
    let mut parts = vec![statement_sequence_with(
        cx,
        &items,
        max_blank_lines,
        force_blank,
        false,
    )?];
    parts.extend(end_comments(cx, node, !items.is_empty())?);
    Ok(doc::concat(parts))
}

/// Items between which a blank line stands when the block's items are `#case` nodes and one of
/// them spans lines (or ends in a braced `#block`), and none otherwise.
pub fn spread_cases_style(cx: &FormatCtx<'_>, node: &SyntaxNode) -> BlockStyle {
    let g = cx.grammar;
    let spans = |n: &SyntaxNode| match (cx.first_token(n), cx.last_token(n)) {
        (Some(a), Some(b)) if a != b => cx.has_line_break(
            n,
            core_syntax::TextRange::new(a.text_range().start(), b.text_range().start()),
        ),
        _ => false,
    };
    let braced_body = |n: &SyntaxNode| {
        n.children().last().is_some_and(|b| {
            g.has_tag(b.kind(), "block")
                && cx.first_token(&b).is_some_and(|t| t.text() == "{")
                && b.children().any(|c| !c.text_range().is_empty())
        })
    };
    let spread = node
        .children()
        .any(|n| g.has_tag(n.kind(), "case") && (spans(&n) || braced_body(&n)));
    BlockStyle {
        max_blank_lines: usize::from(spread),
        force_blank: spread.then_some(case_blank as BlankRule),
        ..BlockStyle::default()
    }
}

fn case_blank(cx: &FormatCtx<'_>, _: &SyntaxNode, node: &SyntaxNode) -> bool {
    cx.grammar.has_tag(node.kind(), "case")
}

/// Does `prev`, an element of a node, end in an annotation (tag `#annotation`) of a declaration
/// (tags `#modifiers` and `#declaration`), which the style puts on a line of its own?
pub fn annotation_line(cx: &FormatCtx<'_>, prev: &core_syntax::SyntaxElement) -> bool {
    let g = cx.grammar;
    let Some(n) = prev.as_node() else {
        return false;
    };
    let declaration = |d: &SyntaxNode| g.has_tag(d.kind(), "declaration");
    let annotation = |c: &core_syntax::SyntaxElement| g.has_tag(c.kind(), "annotation");
    // A declaration whose annotations follow the source, or whose only annotation has no
    // arguments (`annotation_inline`).
    let inline = |m: &SyntaxNode| {
        let o = cx.options;
        let Some(d) = m.parent() else { return false };
        if o.list_has(core_config::opt::ANNOTATION_SOURCE_KINDS, g.name(d.kind())) {
            return true;
        }
        o.is(core_config::opt::ANNOTATION_INLINE, "single") && {
            let mut all = m.children_with_tokens().filter(&annotation);
            let first = all.next();
            all.next().is_none() && first.is_some_and(|a| !super::has_arguments(cx, &a))
        }
    };
    if g.has_tag(n.kind(), "modifiers") {
        n.parent().is_some_and(|d| declaration(&d))
            && !inline(n)
            && n.children_with_tokens()
                .filter(|e| !g.is_trivia(e.kind()) && !e.text_range().is_empty())
                .last()
                .is_some_and(|c| annotation(&c))
    } else if g.has_tag(n.kind(), "annotation") {
        n.parent().is_some_and(|m| {
            g.has_tag(m.kind(), "modifiers")
                && m.parent().is_some_and(|d| declaration(&d))
                && !inline(&m)
        })
    } else {
        false
    }
}
