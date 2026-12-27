//! YAML formatting. Block structure is printed with `indent` and `align`, flow collections with
//! the shared delimited-list shape, and comments through the shared comment placement; this module
//! holds the options and dispatches on the node kinds.
//!
//! * [`document`]: streams, documents and their markers. [`block`]: collections, entries and
//!   where a value goes after its indicator. [`scalars`]: scalar text, quote style and block
//!   scalar contents. [`comments`]: token printing and the comment placement hook for the end of
//!   block collections.
//!
//! concept: none (glue: formatter dispatch)

mod block;
mod comments;
mod document;
mod scalars;
pub(crate) use scalars::restyle;

use crate::generated::kind as k;
use crate::model;
use core_config::{ResolvedOptions, shared};
use core_format::comments::CommentStyle;
use core_format::{Doc, FormatCtx, FormatError, NodeFormatter};
use core_syntax::{SyntaxElement, SyntaxNode};
use std::borrow::Cow;

include!("../schema.generated.rs");

/// The options formatting code reads.
pub(crate) struct Style {
    pub indent: usize,
    pub sequence: SequenceIndent,
    pub quotes: QuoteStyle,
    pub document_start: DocumentStart,
    pub document_end: DocumentEnd,
    pub max_blank: usize,
    /// Blank lines between `key:` and a block value on the next line are dropped.
    pub drop_blank_after_key: bool,
}

impl Style {
    pub(super) fn of(options: &ResolvedOptions) -> Style {
        Style {
            drop_blank_after_key: blank_lines_after_key(options) == BlankLinesAfterKey::Remove,
            indent: options.int(shared::INDENT_SIZE) as usize,
            sequence: sequence_indent(options),
            quotes: quote_style(options),
            document_start: document_start(options),
            document_end: document_end(options),
            max_blank: options.int(shared::MAX_BLANK_LINES) as usize,
        }
    }
}

pub struct YamlFormatter;

impl NodeFormatter for YamlFormatter {
    fn format_node(
        &self,
        node: &SyntaxNode,
        cx: &FormatCtx<'_>,
    ) -> Result<Option<Doc>, FormatError> {
        let st = cx.cached(|| Style::of(cx.options));
        let doc = match node.kind() {
            k::STREAM => document::stream(cx, st, node)?,
            k::BLOCK_MAPPING | k::BLOCK_SEQUENCE => block::collection(cx, st, node)?,
            k::BLOCK_MAPPING_ENTRY => block::mapping_entry(cx, st, node)?,
            k::BLOCK_SEQUENCE_ENTRY => block::sequence_entry(cx, st, node)?,
            k::FLOW_MAPPING | k::FLOW_SEQUENCE => block::flow_collection(cx, st, node)?,
            k::FLOW_PAIR => block::flow_pair(cx, node)?,
            k::PROPERTY_NODE => block::property_inline(cx, node)?,
            k::SCALAR => scalars::scalar(cx, st, node)?,
            k::ALIAS_NODE => scalars::alias(cx, node)?,
            k::BLOCK_SCALAR => scalars::block_scalar(cx, st, node, 0)?,
            _ => return Ok(None),
        };
        Ok(Some(doc))
    }

    /// A block scalar that ends the file without a line break keeps its end: parsers differ on
    /// whether the end of the input counts as the line break of `|` and `>`. With `-` (strip) the
    /// final break is no part of the value, so it is added.
    fn exact_end(&self, root: &SyntaxNode) -> bool {
        core_format::context::ends_unterminated_in(root, &[k::BLOCK_CONTENT])
            && !std::iter::successors(root.last_token(), |t| t.prev_token())
                .find(|t| t.kind() == k::BLOCK_CONTENT)
                .and_then(|t| t.parent())
                .and_then(|p| {
                    p.children_with_tokens()
                        .filter_map(|e| e.into_token())
                        .find(|t| t.kind() == k::BLOCK_HEADER)
                })
                .is_some_and(|h| {
                    crate::scalar::block_header(h.text()).chomp == crate::scalar::Chomp::Strip
                })
    }

    fn comment_style(&self, options: &ResolvedOptions) -> CommentStyle {
        CommentStyle {
            gap: comment_spacing(options),
            ..CommentStyle::default()
        }
    }

    /// The data model and the structure are compared by `extra_check`: no per-item value.
    fn value<'a>(&self, _item: &'a SyntaxElement) -> Cow<'a, str> {
        Cow::Borrowed("")
    }

    /// The data model must be the same before and after: indentation and quoting can change
    /// meaning, and the tree comparison cannot see it.
    fn extra_check(&self, before: &SyntaxNode, after: &SyntaxNode) -> Result<(), String> {
        let (a, b) = (model::load_tree(before)?, model::load_tree(after)?);
        if a.len() != b.len() {
            return Err(format!(
                "the data model changed: {} documents became {}",
                a.len(),
                b.len()
            ));
        }
        match a.iter().zip(&b).position(|(x, y)| x != y) {
            None => Ok(()),
            Some(i) => Err(format!("the data model of document {} changed", i + 1)),
        }
    }
}
