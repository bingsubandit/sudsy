//! Shared shapes: the handful of layouts most syntax is made of. Each shape reads the node's
//! structure generically (delimiter tokens at both ends, child nodes in between, tokens tagged
//! `#separator`), merges its style with the node's layout directives, and returns a [`Doc`].
//!
//! concept: delimited-container
//! what: Containers of delimiters, children and slots, and verbatim text.
//! tools: none (internal)
//! reads: grammar:language

mod arrow;
mod assignment;
mod binary_chain;
mod block;
mod bracket_list;
mod call_arguments;
mod call_chain;
mod chain;
mod commands;
mod compound;
mod conditional;
pub mod continuation;
pub mod continuation_flow;
mod declaration;
pub mod fill;
pub mod flow;
mod for_header;
mod heritage;
mod inline_list;
mod key_value;
mod keyword_sections;
mod list;
mod maybe_parenthesize;
mod omit_parens;
mod paren_list;
mod parens;
pub(crate) mod raw_string;
mod section;
mod signature;
pub mod tabular;

pub use arrow::{ArrowStyle, Braced, BracedStyle, arrow_body, braced_arrow};
pub use assignment::{
    Assign, AssignHooks, AssignLayout, AssignPolicy, AssignStyle, NoAssignHooks, assignment,
    attached, complex_type_args, is_assign_op,
};
pub use binary_chain::{
    BinaryHooks, BinaryPolicy, Hug, NoBinaryHooks, OperatorLine, Place, binary_chain, flattens,
    hugs_right, unindented_root,
};
pub use block::{
    BlockStyle, Continuations, LabelStyle, annotation_line, blank_before, block, block_between,
    block_open_inside, braces, document, empty_braces, end_comments, headed_braces, labeled,
    labeled_statement, one_statement_block, one_statement_or_block, open_comments, opens_inside,
    single_line_body, source_blank_lines, spread_cases_style, statement_sequence,
    statement_sequence_of, statement_sequence_with, statements_after_break, terminator_when_broken,
};
pub use bracket_list::{
    BracketStyle, HugKinds, Item as ListItem, Overflow, Print, Short, Simplicity, bracket_list,
    bracket_list_hugging, items as list_items, overflow as list_overflow, sibling_breaks,
};
pub use call_arguments::{
    Args, CallStyle, Expanded, HugLast, Item, Plan, call_arguments, can_hug, expression_of,
    hugs_last, is_long_curried, plan,
};
pub use call_chain::{
    CHAIN_LABEL, ChainHooks, ChainPolicy, NoHooks, is_flat as flat_chain,
    member_chain as call_chain, postfix_counted, soft_group_count as chain_soft_groups,
};
pub use chain::{MemberChain, ends_in_line_comment, gap_after_operator, member_chain};
pub use commands::{Commands, command_list};
pub use compound::{
    Join, LetElse, Part, body as compound_body, condition_head, condition_head_with,
    conditional_chain, continuation as compound_continuation, empty_block_apart, let_else,
    one_line_compound,
};
pub use conditional::{
    Around, ConditionalHooks, ConditionalPolicy, NoConditionalHooks, conditional, marked_branch,
};
pub use declaration::{
    Annotations, Clause, HeaderStyle, Printer, annotated, annotations_above, enum_body,
    has_arguments, has_doc_comment, header, lead_annotations, lead_annotations_or_none,
    lead_annotations_sep, members, modifiers, type_declaration,
};
pub use for_header::{
    ForTokens, breaks_between as for_header_breaks, full_for_header,
    header_close as for_header_close,
};
pub use heritage::{
    ClauseBreak, HeritageLayout, clause_break, clause_lines, clause_list, heritage,
};
pub use inline_list::{InlineItem, InlineStyle, inline_list};
pub use key_value::{KeyValueStyle, key_value};
pub use list::{
    Crowded, ListFacts, ListLayout, ListStyle, StyleOf, TrailingComma, creation_group, crowded,
    delimited_list, delimited_list_around, delimited_list_between, in_creation_group,
};
pub use maybe_parenthesize::{
    HangPolicy, between, enclosed, hang_operand, hanging_clause, hangs, head_test,
    keyword_argument, keyword_argument_after_comment, maybe_parenthesize,
};
pub use omit_parens::{OmitHooks, can_omit, head_fits};
pub use paren_list::paren_list;
pub use parens::{
    Need, NoParenHooks, ParenHooks, ParenLayout, ParenPolicy, Unneeded, binary_needs,
    ends_left_operand, ends_statement_line, first_char, in_comment_pair, is_dropped_close,
    pairs_within, paren_group, parenthesized, unwrap, wrap,
};
pub use section::section;
pub use signature::{
    DeclarationHooks, DeclarationKinds, Signature, bounds_below, declaration, parameter_list,
    signature,
};

use crate::FormatCtx;
use crate::comments::{self, Comment, CommentKind};
use crate::directives::Directive;
use crate::doc::{self, Doc};
use crate::error::FormatError;
use crate::ignore::{self, IgnoreMark};
use core_syntax::{Grammar, SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

/// Source text of a node exactly as written (plus its outer comments).
pub fn verbatim(cx: &FormatCtx<'_>, node: &SyntaxNode) -> Doc {
    raw_string::reindent(cx, node).unwrap_or_else(|| cx.verbatim_node(node))
}

/// What separates the tokens of [`spaced_tokens`], as token texts.
pub struct TokenSpacing<'a> {
    /// No blank before these.
    pub closers: &'a [&'a str],
    /// No blank after these.
    pub openers: &'a [&'a str],
    /// A blank after these, also where the source has none.
    pub blank_after: &'a [&'a str],
    /// A blank around these, also where the source has none.
    pub blank_around: &'a [&'a str],
}

/// The tokens of `node` on one line: a blank where the source has one or the spacing says so;
/// `None` for a node on several lines, with a comment or in braces (it stays as written).
pub fn spaced_tokens(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    spacing: &TokenSpacing<'_>,
) -> Option<Doc> {
    let text = node.text().to_string();
    let comment = node
        .descendants_with_tokens()
        .any(|e| matches!(&e, SyntaxElement::Token(t) if cx.grammar.has_tag(t.kind(), "comment")));
    if text.contains('\n') || text.starts_with('{') || comment {
        return None;
    }
    let mut out = String::new();
    let mut prev: Option<SyntaxToken> = None;
    for e in node.descendants_with_tokens() {
        let SyntaxElement::Token(t) = e else { continue };
        if cx.grammar.is_trivia(t.kind()) || t.text().is_empty() {
            continue;
        }
        if let Some(p) = prev.as_ref() {
            let has = |set: &[&str], s: &str| set.contains(&s);
            let gap = p.text_range().end() != t.text_range().start();
            let forced = has(spacing.blank_after, p.text())
                || has(spacing.blank_around, p.text())
                || has(spacing.blank_around, t.text());
            if !has(spacing.closers, t.text()) && !has(spacing.openers, p.text()) && (gap || forced)
            {
                out.push(' ');
            }
        }
        out.push_str(t.text());
        prev = Some(t);
    }
    Some(doc::text(out))
}

/// Decides whether a blank line must stand between two items (the previous item's last node and
/// the next item's first node) although the source has none.
pub type BlankRule = fn(&FormatCtx<'_>, &SyntaxNode, &SyntaxNode) -> bool;

/// A child node and the separator token that follows it, if any.
pub(crate) struct Slot {
    node: SyntaxNode,
    sep: Option<SyntaxToken>,
    /// An empty item that is only its separator (`[a, , b]`); `node` is then the node of the
    /// separator.
    hole: bool,
    /// What makes the item a bare token or a run; most items have none.
    ext: Option<Box<Ext>>,
}

#[derive(Default)]
struct Ext {
    /// An item that starts with a bare token (Python's `*` and `/` among parameters, the `**` of
    /// a dict); `node` is then its parent.
    bare: Option<SyntaxToken>,
    /// The elements after the first one of an item that is a run (`key: value`: a token tagged
    /// `#key-separator` and a node after it; `**x`: a token tagged `#rest` and the node after it).
    run: Vec<SyntaxElement>,
    /// The run waits for the node after its last token.
    open: bool,
}

impl Slot {
    fn new(node: SyntaxNode) -> Slot {
        Slot {
            node,
            sep: None,
            hole: false,
            ext: None,
        }
    }

    fn bare(&self) -> Option<&SyntaxToken> {
        self.ext.as_ref().and_then(|e| e.bare.as_ref())
    }

    fn run(&self) -> &[SyntaxElement] {
        self.ext.as_ref().map_or(&[], |e| &e.run)
    }

    /// The last node of a run.
    fn last_node(&self) -> SyntaxNode {
        self.run()
            .iter()
            .rev()
            .find_map(|e| e.as_node().cloned())
            .unwrap_or_else(|| self.node.clone())
    }

    /// The item as one element (`None` for a run).
    fn element(&self) -> Option<SyntaxElement> {
        match (self.run().is_empty(), self.bare()) {
            (false, _) => None,
            (true, Some(t)) => Some(SyntaxElement::Token(t.clone())),
            (true, None) => Some(SyntaxElement::Node(self.node.clone())),
        }
    }

    /// The characters of the item in the source, without the comments around it.
    fn source_len(&self, cx: &FormatCtx<'_>) -> usize {
        let first = self.bare().cloned().or_else(|| cx.first_token(&self.node));
        match (first, self.last_token(cx)) {
            (Some(a), Some(b)) => usize::from(b.text_range().end() - a.text_range().start()),
            _ => 0,
        }
    }

    /// The last token of the item.
    fn last_token(&self, cx: &FormatCtx<'_>) -> Option<SyntaxToken> {
        match self.run().last() {
            Some(SyntaxElement::Token(t)) => Some(t.clone()),
            Some(SyntaxElement::Node(n)) => cx.last_token(n),
            None => self.bare().cloned().or_else(|| cx.last_token(&self.node)),
        }
    }
}

/// A node with open and close delimiter tokens and items between them.
pub(crate) struct Container {
    open: SyntaxToken,
    close: SyntaxToken,
    /// A node tagged `#list-prefix` before the first item (a C# attribute target: `[assembly: A]`).
    prefix: Option<SyntaxNode>,
    slots: Vec<Slot>,
}

impl Container {
    /// What the source says about the list, for the choice of its style.
    pub(crate) fn facts(&self) -> ListFacts<'_> {
        ListFacts {
            items: self.slots.len(),
            last_sep: self.slots.last().and_then(|s| s.sep.as_ref()),
            only: match self.slots.as_slice() {
                [s] if s.ext.is_none() && !s.hole => Some(&s.node),
                _ => None,
            },
        }
    }
}

/// The container of a node whose first and last significant elements are its delimiters.
pub(crate) fn container(cx: &FormatCtx<'_>, node: &SyntaxNode) -> Result<Container, FormatError> {
    container_between(cx, node, None, &[])
}

/// The container whose items are the children of `items` and whose delimiters `open` and
/// `close` stand outside it (the parentheses of a tuple that has none of its own).
pub(crate) fn container_around(
    cx: &FormatCtx<'_>,
    items: &SyntaxNode,
    open: &SyntaxToken,
    close: &SyntaxToken,
) -> Result<Container, FormatError> {
    Ok(Container {
        open: open.clone(),
        close: close.clone(),
        prefix: None,
        slots: slots_of(cx, items)?,
    })
}

/// The items of `node` with their separator tokens (`;`) and no delimiters.
pub(crate) fn slots_of(cx: &FormatCtx<'_>, node: &SyntaxNode) -> Result<Vec<Slot>, FormatError> {
    let g = cx.grammar;
    let mut slots: Vec<Slot> = Vec::new();
    for e in node
        .children_with_tokens()
        .filter(|e| !g.is_trivia(e.kind()))
    {
        place(g, &[], &mut slots, e)
            .map_err(|m| FormatError::Shape(format!("{}: {m}", g.name(node.kind()))))?;
    }
    Ok(slots)
}

/// The container formed by the elements of `node` from the delimiter token `open` to the
/// delimiter token `close` (the node's first and last when `None`); other children of the node
/// are the caller's business.
pub(crate) fn container_between(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    bounds: Option<(&SyntaxToken, &SyntaxToken)>,
    unwrap: &[SyntaxKind],
) -> Result<Container, FormatError> {
    let g = cx.grammar;
    let name = g.name(node.kind());
    let shape = |m: &str| FormatError::Shape(format!("{name}: {m}"));
    let mut slots: Vec<Slot> = Vec::new();
    let mut prefix = None;
    let mut add = |e: SyntaxElement| -> Result<(), FormatError> {
        if slots.is_empty()
            && prefix.is_none()
            && let SyntaxElement::Node(n) = &e
            && g.has_tag(n.kind(), "list-prefix")
        {
            prefix = Some(n.clone());
            return Ok(());
        }
        place(g, unwrap, &mut slots, e).map_err(|m| shape(&m))
    };
    let mut children = node.children_with_tokens().by_kind(|k| !g.is_trivia(k));
    let (open, close) = match bounds {
        // The first and the last element are the delimiters: one pass, no list of the children.
        None => {
            let missing = || shape("expected an opening and a closing token");
            let Some(SyntaxElement::Token(open)) = children.next() else {
                return Err(missing());
            };
            let mut held = children.next().ok_or_else(missing)?;
            for next in children {
                add(std::mem::replace(&mut held, next))?;
            }
            let SyntaxElement::Token(close) = held else {
                return Err(missing());
            };
            (open, close)
        }
        Some((open, close)) => {
            let missing = || shape("expected an opening and a closing token");
            let mut inside = false;
            let mut found = false;
            for e in children {
                match &e {
                    SyntaxElement::Token(t) if t == close && inside => {
                        found = true;
                        break;
                    }
                    SyntaxElement::Token(t) if t == open => inside = true,
                    _ if inside => add(e)?,
                    _ => {}
                }
            }
            if !found {
                return Err(missing());
            }
            (open.clone(), close.clone())
        }
    };
    Ok(Container {
        open,
        close,
        prefix,
        slots,
    })
}

/// Adds a child between the delimiters: a node starts a slot, a separator ends the last one.
fn place(
    g: &Grammar,
    unwrap: &[SyntaxKind],
    slots: &mut Vec<Slot>,
    e: SyntaxElement,
) -> Result<(), String> {
    match e {
        // (a zero-width node, which some parsers leave in a list, holds nothing to print)
        // (a node with a token of its own, empty as it may be, is an item: `A<,>`)
        SyntaxElement::Node(node)
            if node.text_range().is_empty() && node.first_child_or_token().is_none() => {}
        // A wrapper of the items (`ListStyle::unwrap`: Protobuf's field options) holds items of the list.
        SyntaxElement::Node(node) if unwrap.contains(&node.kind()) => {
            for c in node
                .children_with_tokens()
                .filter(|c| !g.is_trivia(c.kind()))
            {
                place(g, unwrap, slots, c)?;
            }
        }
        // A hole (`#hole`: JS `[a, , b]`) is an item that is only its own separator.
        SyntaxElement::Node(node) if g.has_tag(node.kind(), "hole") => {
            let sep = node
                .children_with_tokens()
                .filter_map(SyntaxElement::into_token)
                .find(|t| !g.is_trivia(t.kind()));
            slots.push(Slot {
                hole: true,
                sep,
                ..Slot::new(node)
            })
        }
        SyntaxElement::Node(node) => {
            match slots
                .last_mut()
                .and_then(|s| s.ext.as_deref_mut())
                .filter(|e| e.open)
            {
                Some(ext) => {
                    ext.run.push(SyntaxElement::Node(node));
                    ext.open = false;
                }
                None => slots.push(Slot::new(node)),
            }
        }
        SyntaxElement::Token(t) if g.has_tag(t.kind(), "separator") => {
            match slots.last_mut().filter(|s| s.sep.is_none()) {
                Some(slot) => slot.sep = Some(t),
                // (a `#hole` separator with no item before it is an empty item)
                None if g.has_tag(t.kind(), "hole") => {
                    let node = t.parent().ok_or("separator without a parent")?;
                    slots.push(Slot {
                        sep: Some(t),
                        hole: true,
                        ..Slot::new(node)
                    });
                }
                None => return Err("separator without a preceding item".into()),
            }
        }
        // `;` after a statement: not an item, and not kept.
        SyntaxElement::Token(t) if g.has_tag(t.kind(), "stray") => {}
        // The separator of a key and its value continues the item.
        SyntaxElement::Token(t) if g.has_tag(t.kind(), "key-separator") => {
            match slots
                .last_mut()
                .filter(|s| s.sep.is_none() && !s.ext.as_ref().is_some_and(|e| e.open))
            {
                Some(slot) => {
                    let ext = slot.ext.get_or_insert_with(Default::default);
                    ext.run.push(SyntaxElement::Token(t));
                    ext.open = true;
                }
                None => return Err("key separator without a preceding key".into()),
            }
        }
        // Any other token is an item of its own; a `#rest` one (`**`) starts a run.
        SyntaxElement::Token(t) => slots.push(Slot {
            ext: Some(Box::new(Ext {
                open: g.has_tag(t.kind(), "rest"),
                bare: Some(t.clone()),
                run: Vec::new(),
            })),
            ..Slot::new(t.parent().ok_or("token without a parent")?)
        }),
    }
    Ok(())
}

// A formatted item, or a run of items kept as written by an ignore region.
pub(crate) struct Rendered {
    /// First node of the item (directives are read from it).
    first: SyntaxNode,
    /// Last node of the item.
    last: SyntaxNode,
    /// Blank lines the source has before the item (see [`comments::blank_lines_before`]).
    blank_before: usize,
    doc: Doc,
    /// Kept as written by an ignore comment: it ends with its own separator when the source had one.
    verbatim: bool,
    /// Separator after the last item of the run.
    sep: Option<SyntaxToken>,
    /// An empty item (see [`Slot::hole`]).
    hole: bool,
    /// The last token of an item that is a bare token or a run (see [`Slot`]).
    tail: Option<SyntaxToken>,
}

impl Rendered {
    /// The last token of the item.
    fn last_token(&self, cx: &FormatCtx<'_>) -> Option<SyntaxToken> {
        match &self.tail {
            Some(t) => Some(t.clone()),
            None => cx.last_token(&self.last),
        }
    }
}

/// The document of an item that is a bare token or a run, a blank after the separator of a key.
fn run_doc(cx: &FormatCtx<'_>, slot: &Slot, commented: bool) -> Result<Doc, FormatError> {
    let mut parts = vec![match slot.bare() {
        Some(t) => cx.token(t),
        None => cx.format_known(&slot.node, commented)?,
    }];
    for e in slot.run() {
        match e {
            SyntaxElement::Node(n) => parts.push(cx.format_known(n, false)?),
            SyntaxElement::Token(t) => {
                parts.push(cx.token(t));
                if cx.grammar.has_tag(t.kind(), "key-separator") {
                    parts.push(doc::lit(" "));
                }
            }
        }
    }
    Ok(doc::concat(parts))
}

fn no_tokens() -> FormatError {
    FormatError::Shape("item without tokens".into())
}

/// The blank lines before a slot and its ignore mark. Only a comment can carry a mark, so the
/// first token is looked at only when there is one.
fn leading_info(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
) -> Result<(usize, Option<IgnoreMark>, bool), FormatError> {
    let g = cx.grammar;
    let lead = comments::node_leading(g, node);
    if !lead.has_tokens {
        return Err(no_tokens());
    }
    if !lead.has_comment {
        return Ok((lead.blank_lines, None, false));
    }
    let tok = cx.first_token(node).ok_or_else(no_tokens)?;
    Ok((
        comments::blank_lines_before(g, &tok),
        ignore::mark_in(g, &comments::leading_comments(g, &tok)),
        true,
    ))
}

/// Formats each slot; slots between `sudsy-ignore-start` and `sudsy-ignore-end` comments are
/// merged into one verbatim item.
pub(crate) fn render_slots(
    cx: &FormatCtx<'_>,
    slots: &[Slot],
    marks: bool,
) -> Result<Vec<Rendered>, FormatError> {
    let mut out = Vec::with_capacity(slots.len());
    let mut i = 0;
    while i < slots.len() {
        if slots[i].hole {
            out.push(Rendered {
                first: slots[i].node.clone(),
                last: slots[i].node.clone(),
                blank_before: 0,
                // (the comments in front of its separator stand in front of the hole)
                doc: slots[i]
                    .sep
                    .as_ref()
                    .map_or(Doc::Nil, |t| cx.leading_comments_doc(t)),
                verbatim: false,
                sep: slots[i].sep.clone(),
                hole: true,
                tail: None,
            });
            i += 1;
            continue;
        }
        if let Some(t) = slots[i].bare() {
            out.push(Rendered {
                first: slots[i].node.clone(),
                last: slots[i].last_node(),
                blank_before: comments::blank_lines_before(cx.grammar, t),
                doc: run_doc(cx, &slots[i], false)?,
                verbatim: false,
                sep: slots[i].sep.clone(),
                hole: false,
                tail: slots[i].last_token(cx),
            });
            i += 1;
            continue;
        }
        let (blank_before, mark, commented) = leading_info(cx, &slots[i].node)?;
        let mark = mark.filter(|_| marks);
        if mark == Some(IgnoreMark::Start) {
            let j = ignore::region_end(slots.len(), i, |n| {
                Ok::<_, FormatError>(leading_info(cx, &slots[n].node)?.1)
            })? - 1;
            let tok = cx.first_token(&slots[i].node).ok_or_else(no_tokens)?;
            let last = slots[j].last_token(cx).ok_or_else(no_tokens)?;
            out.push(Rendered {
                first: slots[i].node.clone(),
                last: slots[j].node.clone(),
                blank_before,
                doc: cx.verbatim_region(&tok, &last),
                verbatim: true,
                sep: slots[j].sep.clone(),
                hole: false,
                tail: Some(last),
            });
            i = j + 1;
        } else {
            let run = !slots[i].run().is_empty();
            out.push(Rendered {
                first: slots[i].node.clone(),
                last: slots[i].last_node(),
                blank_before,
                doc: if run {
                    run_doc(cx, &slots[i], commented)?
                } else {
                    cx.format_known(&slots[i].node, commented)?
                },
                verbatim: mark == Some(IgnoreMark::Ignore),
                sep: slots[i].sep.clone(),
                hole: false,
                tail: run.then(|| slots[i].last_token(cx)).flatten(),
            });
            i += 1;
        }
    }
    Ok(out)
}

/// The break between two items: `base` (a `line` or `hardline`), turned into a hard break by
/// `BreakBefore`/`BreakAfter`, followed by the blank lines the source had (at most
/// `max_blank`) or that a `BlankLineBefore` directive requires.
pub(crate) fn gap(
    cx: &FormatCtx<'_>,
    prev: &Rendered,
    next: &Rendered,
    base: Doc,
    max_blank: usize,
    force_blank: Option<BlankRule>,
    blank_hard: bool,
) -> Doc {
    let has_directives = !cx.directives.is_empty() && !prev.hole && !next.hole;
    let (prev_d, next_d) = (
        has_directives.then(|| cx.directives_of(&prev.first)),
        has_directives.then(|| cx.directives_of(&next.first)),
    );
    let required = next_d.and_then(|d| d.blank_lines_before()).or_else(|| {
        force_blank
            .is_some_and(|rule| rule(cx, &prev.last, &next.first))
            .then_some(1)
    });
    let forced = next_d.is_some_and(|d| d.has(&Directive::BreakBefore))
        || prev_d.is_some_and(|d| d.has(&Directive::BreakAfter))
        || required.is_some_and(|n| n > 0);
    let hard_base = matches!(base, Doc::HardLine);
    let blank = required.unwrap_or_else(|| next.blank_before.min(max_blank));
    // Blank lines the source had vanish when a list fits on one line; required ones do not.
    let blank_line = if hard_base || blank_hard || required.is_some() {
        doc::hardline()
    } else {
        doc::softline()
    };
    let first = if forced || (blank_hard && blank > 0) {
        doc::hardline()
    } else {
        base
    };
    if blank == 0 {
        return first;
    }
    let mut parts = vec![first];
    parts.extend((0..blank).map(|_| blank_line.clone()));
    doc::concat(parts)
}

/// Comments owned by the separator token after `item`, printed like trailing comments of the
/// item. Once a line comment is on the line, anything further must go on its own line, or it
/// would become part of that comment. With `split`, the preprocessor directives in front of the
/// separator (`a` `#if X` `, b` `#endif`) are returned apart: the separator belongs to the
/// conditional text and stays after them, on a line of its own, since a directive must start a line.
pub(crate) fn separator_comments(
    cx: &FormatCtx<'_>,
    item: &Rendered,
    split: bool,
) -> (Vec<Comment>, Doc) {
    let Some(sep) = item.sep.as_ref() else {
        return (Vec::new(), Doc::Nil);
    };
    let g = cx.grammar;
    let leading = if item.hole {
        Vec::new()
    } else {
        comments::leading_comments(g, sep)
    };
    let (directives, leading): (Vec<Comment>, Vec<Comment>) = if split {
        leading
            .into_iter()
            .partition(|c| c.kind == CommentKind::Directive)
    } else {
        (Vec::new(), leading)
    };
    let own: Vec<Comment> = leading
        .into_iter()
        .chain(comments::trailing_comments(g, sep))
        .collect();
    if own.is_empty() {
        return (directives, Doc::Nil);
    }
    let mut line_comment_open = item.last_token(cx).is_some_and(|last| {
        comments::trailing_comments(g, &last)
            .iter()
            .any(|c| c.kind == CommentKind::Line)
    });
    let mut parts = Vec::new();
    for c in own {
        if line_comment_open {
            parts.push(doc::hardline());
            parts.push(crate::context::verbatim_text(&c.text()));
        } else {
            parts.push(crate::context::trailing_comments_doc(
                &cx.comment_style,
                std::slice::from_ref(&c),
            ));
            line_comment_open = c.kind == CommentKind::Line;
        }
    }
    (directives, doc::concat(parts))
}

/// Comments in front of a closing delimiter, each on its own line inside the container. Blank
/// lines between them are kept, and one before the first when `blank_before`.
pub fn dangling_comments(cs: &[Comment], blank_before: bool) -> Doc {
    dangling_comments_in(&crate::comments::CommentStyle::default(), cs, blank_before)
}

/// [`dangling_comments`] in a language's comment style: with `keep_gap`, a comment under a
/// trailing `//` comment, in its column, continues it.
pub fn dangling_comments_in(
    st: &crate::comments::CommentStyle,
    cs: &[Comment],
    blank_before: bool,
) -> Doc {
    let mut parts = Vec::new();
    for (i, c) in cs.iter().enumerate() {
        if i == 0
            && !blank_before
            && (st.keep_gap || st.align_lines || st.continue_trailing)
            && crate::context::continues_trailing(c, st.continue_any_column)
        {
            parts.push(crate::context::continuing_comment_doc(c, st));
            continue;
        }
        parts.push(doc::hardline());
        if (i == 0 && blank_before) || (i > 0 && cs[i - 1].breaks_after >= 2) {
            parts.push(doc::hardline());
        }
        parts.push(crate::context::comment_doc_in(c, st));
    }
    doc::concat(parts)
}

/// Is the only argument of `args` a node of kind `call` with a `tree` child whose text (after its
/// opening parenthesis) starts with `{`? Such an argument (`json!({..})`) cannot be read as
/// expressions, stays as written and has no width of its own.
pub fn sole_object_call(args: &SyntaxNode, call: SyntaxKind, tree: SyntaxKind) -> bool {
    let mut nodes = args.children();
    matches!((nodes.next(), nodes.next()), (Some(m), None)
    if m.kind() == call && m.children().any(|c| {
        c.kind() == tree
            && c.first_token().is_some_and(|t| {
                let mut t = Some(t);
                if t.as_ref().is_some_and(|t| t.text() == "(") {
                    t = t.and_then(|t| t.next_token());
                }
                while t.as_ref().is_some_and(|t| t.text().trim().is_empty()) {
                    t = t.and_then(|t| t.next_token());
                }
                t.is_some_and(|t| t.text().starts_with('{'))
            })
    }))
}

/// A language that leaves a statement as the source has it when it cannot fit the line width: `d`
/// of a statement of at least `min` bytes gets the source text as its fallback (`lead_apart`: the
/// comments in front of the first token print on their own and are not part of it).
pub fn source_if_unfitting(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    d: Doc,
    lead_apart: bool,
    min: usize,
) -> Doc {
    if usize::from(node.text_range().len()) < min {
        return d;
    }
    let text = node.text().to_string();
    let skip = cx.first_token(node).filter(|_| lead_apart).map_or(0, |t| {
        usize::from(t.text_range().start() - node.text_range().start())
    });
    doc::fallback(text[skip..].trim(), d)
}

/// The first text of `node` that is not a comment (a macro's or callee's name).
pub fn first_word(node: &SyntaxNode) -> Option<String> {
    node.children_with_tokens()
        .map(|c| c.to_string().trim().to_string())
        .find(|t| !t.is_empty() && !t.starts_with("//") && !t.starts_with("/*"))
}

/// The kinds of the nodes that own an argument list.
pub struct ArgumentOwners {
    pub macro_call: SyntaxKind,
    pub method_call: SyntaxKind,
    pub call: SyntaxKind,
    /// The token between a receiver and the method name.
    pub dot: SyntaxKind,
}

/// The name the arguments `node` belong to: `name!` of a macro, `.name` of a method, the callee
/// text of a call.
pub fn argument_owner(node: &SyntaxNode, owners: &ArgumentOwners) -> Option<String> {
    let parent = node.parent()?;
    let kind = parent.kind();
    if kind == owners.macro_call {
        Some(format!("{}!", first_word(&parent)?))
    } else if kind == owners.method_call {
        let mut prev = node.prev_sibling_or_token();
        while let Some(p) = &prev
            && p.kind() != owners.dot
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
    } else if kind == owners.call {
        first_word(&parent)
    } else {
        None
    }
}

/// Is `node` an argument of a macro (of kind `call`) whose separators the formatter keeps? The
/// contents of a macro named in `plain` (`vec!`) that is no argument of another macro are laid out
/// as plain code.
pub fn inside_macro(node: &SyntaxNode, call: SyntaxKind, plain: &[&str]) -> bool {
    let calls: Vec<SyntaxNode> = node.ancestors().filter(|p| p.kind() == call).collect();
    let mut inside = false;
    for c in calls.iter().rev() {
        let forced = first_word(c).is_some_and(|n| plain.contains(&n.as_str()));
        inside = !(forced && !inside);
    }
    inside
}

/// The places where a path is a type, for [`type_path_without_colons`].
pub struct TypePaths<'a> {
    /// Parents of a path in the place of a type.
    pub in_type: &'a [SyntaxKind],
    /// Parents where the path is a type only after one of the `colon` tokens.
    pub after_colon: &'a [SyntaxKind],
    pub colon: &'a [SyntaxKind],
    /// The `::` before generic arguments, and the arguments.
    pub colons: SyntaxKind,
    pub args: SyntaxKind,
}

/// A path in the place of a type loses the `::` before its generic arguments (`Option::<u8>` is
/// `Option<u8>`); `None` for any other path. `print` lays out the remaining elements.
pub fn type_path_without_colons(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    places: &TypePaths<'_>,
    print: &dyn Fn(&[SyntaxElement]) -> Result<Doc, FormatError>,
) -> Option<Result<Doc, FormatError>> {
    let parent = node.parent()?;
    let kind = parent.kind();
    let after_colon = node
        .prev_sibling_or_token()
        .is_some_and(|p| places.colon.contains(&p.kind()));
    let in_type =
        places.in_type.contains(&kind) || places.after_colon.contains(&kind) && after_colon;
    let els = crate::seq::kids(cx, node);
    let at = els.len().checked_sub(2)?;
    if !(in_type && els[at].kind() == places.colons && els[at + 1].kind() == places.args) {
        return None;
    }
    let mut kept = els.clone();
    kept.remove(at);
    Some(print(&kept))
}

/// Is the callee's text shorter than an indentation? The arguments of such a call combine with
/// its name (rustfmt's `combine` of a short name: the hugged last argument starts on its line).
pub fn callee_shorter_than_indent(cx: &FormatCtx<'_>, callee: Option<&str>) -> bool {
    callee.is_some_and(|c| c.len() < cx.options.uint(core_config::opt::INDENT_SIZE, 4))
}
