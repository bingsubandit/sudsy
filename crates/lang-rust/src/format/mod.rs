//! The formatter of Rust: rustfmt's default style on our tree.
//!
//! Every node becomes a `Doc` by `format_node`; a node without a rule of its own prints its tokens
//! one after the other with the spacing of the `[space]` rows of `format.rules`.
//!
//! concept: none (glue: formatter dispatch)

mod expr;
mod item;
mod list;

use crate::generated::kind as k;
use core_config::shared;
use core_format::comments::CommentStyle;
use core_format::doc::{self, Doc};
use core_format::rules::LazyRules;
use core_format::{FormatCtx, FormatError, NodeFormatter};
use core_syntax::grammars;
use core_syntax::{SyntaxElement, SyntaxNode, SyntaxToken};

include!("../schema.generated.rs");

pub struct RustFormatter;

static ROWS: LazyRules =
    LazyRules::new(|| grammars::RUST.get(), include_str!("../../format.rules"));

pub(super) type R = Result<Doc, FormatError>;

impl NodeFormatter for RustFormatter {
    fn rows(&self) -> &'static str {
        ROWS.rows()
    }

    fn rewrite_source(
        &self,
        tree: &SyntaxNode,
        text: &str,
        grammar: &core_syntax::Grammar,
        options: &core_config::ResolvedOptions,
    ) -> Option<String> {
        let compare = match style_edition(options) {
            StyleEdition::One => core_rules::imports::Compare::Segments,
            StyleEdition::Two => core_rules::imports::Compare::SegmentsVersion,
        };
        let order = core_rules::imports::Order {
            keep_comments: true,
            blank_splits: true,
            list_kinds: vec!["UseTreeList".to_string()],
            doc_prefixes: vec!["///".to_string()],
            // (the order of the modules around a `#[macro_use]` one matters)
            skip_attrs: SKIP_ATTRS
                .iter()
                .chain(&["#[macro_use]"])
                .map(|a| (*a).to_string())
                .collect(),
            ..core_rules::imports::Order::new(compare, &["*"])
        };
        core_rules::imports::sort_source(tree, text, grammar, &order)
    }

    fn comment_style(&self, _: &core_config::ResolvedOptions) -> CommentStyle {
        CommentStyle {
            trailing_counts_after: &[")", "]", "}", ","],
            annotation_free: true,
            annotation_blank: true,
            continue_trailing: true,
            continue_any_column: true,
            ..CommentStyle::default()
        }
    }

    fn format_node(
        &self,
        node: &SyntaxNode,
        cx: &FormatCtx<'_>,
    ) -> Result<Option<Doc>, FormatError> {
        if cx.marked_as_written(node, k::ATTR, k::ITEM_LIST, SKIP_ATTRS) {
            return Ok(Some(cx.verbatim_node(node)));
        }
        // The comments in front of a node that starts with a group go in front of the group.
        cx.with_held_leading(node, starts_group(node.kind()), || {
            item::rule(cx, node)
                .or_else(|| expr::rule(cx, node))
                .unwrap_or_else(|| generic(cx, node))
        })
        .map(Some)
    }
}

/// The attributes that keep what they mark as written (inner ones mark the file or module).
const SKIP_ATTRS: &[&str] = &[
    "#[rustfmt::skip]",
    "#[rustfmt_skip]",
    "#![rustfmt::skip]",
    "#![cfg_attr(rustfmt,rustfmt::skip)]",
    "#![cfg_attr(rustfmt,rustfmt_skip)]",
];

fn starts_group(kind: core_syntax::SyntaxKind) -> bool {
    matches!(
        kind,
        k::METHOD_CALL_EXPR
            | k::FIELD_EXPR
            | k::TRY_EXPR
            | k::AWAIT_EXPR
            | k::BINARY_EXPR
            | k::LET_STMT
            | k::ASSIGN_EXPR
            | k::ARG_LIST
            | k::PARAM_LIST
            | k::FN_ITEM
            | k::CONST_ITEM
            | k::STATIC_ITEM
            | k::TYPE_ALIAS
            | k::IF_EXPR
            | k::CLOSURE_EXPR
            | k::TUPLE_PAT
            | k::TUPLE_EXPR
            | k::TUPLE_TYPE
            | k::ARRAY_EXPR
            | k::SLICE_PAT
            | k::OR_PAT
    )
}

pub(super) use core_format::seq::kids;

pub(super) use core_format::seq::{el_deferring as el, tok_deferring as tok};

pub(super) use core_format::seq::is_tok;

/// The elements one after the other with the spacing of the `[space]` rows.
pub(super) fn seq(cx: &FormatCtx<'_>, els: &[SyntaxElement]) -> R {
    core_format::seq::plain(cx, ROWS.get().space(), els, |e| el(cx, e))
}

/// The attributes of a node on lines of their own (the attributes of a parameter or a type
/// parameter stay on its line), then the rest by the `[space]` rows.
pub(super) fn generic(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    let els = kids(cx, node);
    let (lead, n) = lead(cx, node, &els)?;
    Ok(doc::concat(vec![lead, seq(cx, &els[n..])?]))
}

/// The leading attributes of `els` with what separates them from the rest, and how many there are.
pub(super) fn lead(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    els: &[SyntaxElement],
) -> Result<(Doc, usize), FormatError> {
    let inline = matches!(
        node.kind(),
        k::PARAM
            | k::SELF_PARAM
            | k::TYPE_PARAM
            | k::LIFETIME_PARAM
            | k::CONST_PARAM
            | k::TUPLE_FIELD
    );
    let sep = if inline {
        doc::lit(" ")
    } else {
        doc::hardline()
    };
    core_format::shapes::lead_annotations_or_none(cx, els, &|e| el(cx, e), &sep)
}
