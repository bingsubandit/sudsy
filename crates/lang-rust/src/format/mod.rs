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

    fn comment_style(&self, _: &core_config::ResolvedOptions) -> CommentStyle {
        CommentStyle {
            trailing_counts_after: &[";", ")", "]", "}", ","],
            attach_docs: true,
            attach_comments: true,
            ..CommentStyle::default()
        }
    }

    fn format_node(
        &self,
        node: &SyntaxNode,
        cx: &FormatCtx<'_>,
    ) -> Result<Option<Doc>, FormatError> {
        item::rule(cx, node)
            .or_else(|| expr::rule(cx, node))
            .unwrap_or_else(|| generic(cx, node))
            .map(Some)
    }
}

pub(super) use core_format::seq::{first, kids, last};

pub(super) fn el(cx: &FormatCtx<'_>, e: &SyntaxElement) -> R {
    match e {
        SyntaxElement::Node(n) => cx.format(n),
        SyntaxElement::Token(t) => Ok(tok(cx, t)),
    }
}

/// A token with its comments (line comments after a closer stay at the end of the line).
pub(super) fn tok(cx: &FormatCtx<'_>, t: &SyntaxToken) -> Doc {
    core_format::seq::token_deferring_comments(cx, t, cx.comment_style.trailing_counts_after)
}

pub(super) fn is_tok(e: &SyntaxElement, text: &str) -> bool {
    matches!(e, SyntaxElement::Token(t) if t.text() == text)
}

/// The elements one after the other with the spacing of the `[space]` rows.
pub(super) fn seq(cx: &FormatCtx<'_>, els: &[SyntaxElement]) -> R {
    core_format::seq::plain(cx, ROWS.get().space(), els, |e| el(cx, e))
}

pub(super) fn generic(cx: &FormatCtx<'_>, node: &SyntaxNode) -> R {
    seq(cx, &kids(cx, node))
}

/// One level of indentation.
pub(super) fn ind(d: Doc) -> Doc {
    doc::indent(d)
}
