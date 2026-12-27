//! Delimited lists: parameters, arguments, fields, generic arguments and the like.
//!
//! concept: none (glue: Rust's list style on the shared bracket list)

use super::*;
use core_format::shapes::{self, BracketStyle};

/// The style of a list of Rust: nothing after the `..` that ends a pattern or a struct literal.
pub(super) const BASE: BracketStyle = BracketStyle {
    pad: false,
    cap: 0,
    vertical: false,
    no_trailing: false,
    single: false,
    mixed: false,
    last_texts: &[".."],
    keep_trailing: false,
    nested: &[],
    peel: &[],
    short: None,
    special: None,
    own_line: "",
    id: None,
    rest_inline: false,
    scoped: true,
};

/// A list with its parts printed by the formatter of Rust.
pub(super) fn list(cx: &FormatCtx<'_>, els: &[SyntaxElement], style: &BracketStyle) -> R {
    list_with(cx, els, style, None)
}

/// [`list`] where `overflow` is the document of the last item in the layout that keeps the other
/// items on the line of the opening delimiter.
pub(super) fn list_with(
    cx: &FormatCtx<'_>,
    els: &[SyntaxElement],
    style: &BracketStyle,
    overflow: Option<shapes::Overflow>,
) -> R {
    let (e, t, s) = (
        |e: &SyntaxElement| el(cx, e),
        |t: &SyntaxToken| tok(cx, t),
        |els: &[SyntaxElement]| seq(cx, els),
    );
    let p = shapes::Print {
        el: &e,
        tok: &t,
        seq: &s,
    };
    shapes::bracket_list_hugging(cx, &p, els, style, overflow)
}
