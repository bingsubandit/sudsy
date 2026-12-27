//! concept: signature-layout
//! what: Parameter lists and signature heads wrapped as a unit.
//! tools: google-java-format method signatures, ktlint function-signature, Prettier function parameters
//! reads: tag:parameter

use super::list::{ListLayout, ListStyle, TrailingComma, delimited_list};
use crate::FormatCtx;
use crate::doc::{self, Doc, GroupId};
use crate::error::FormatError;
use core_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

/// A declaration's signature: `<T> Type name(params) throws A`, laid out as one group.
pub struct Signature {
    /// The type parameters (`<T>`) in front of the head.
    pub type_params: Option<Doc>,
    /// What stands between the type parameters and the parameters (return type, name). When
    /// type parameters stand in front, a head that does not fit moves below them.
    pub head: Option<Doc>,
    /// The parameter list, and the group of its items (see [`ListStyle::inner_id`]).
    pub params: Doc,
    pub params_id: Option<GroupId>,
    /// Clauses after the parameters (`throws`): each stays on the line of the `)` when it fits and
    /// otherwise, or when the parameters are one per line, goes to a line of its own.
    pub tail: Vec<Doc>,
    /// Indentation levels of the continuation lines.
    pub continuation: usize,
}

fn cont(levels: usize, d: Doc) -> Doc {
    (0..levels).fold(d, |d, _| doc::indent(d))
}

pub fn signature(s: Signature) -> Doc {
    let moved = doc::new_group_id();
    let mut parts = Vec::new();
    let hung = s.type_params.is_some() && s.head.is_some();
    match (s.type_params, s.head) {
        (Some(tp), Some(head)) => {
            parts.push(tp);
            parts.push(doc::group_with_id(
                moved,
                cont(s.continuation, doc::concat(vec![doc::line(), head])),
            ));
        }
        (tp, head) => parts.extend(tp.into_iter().chain(head)),
    }
    parts.push(if hung {
        let params = doc::shared(s.params);
        doc::if_break_in(moved, cont(s.continuation, params.clone()), params)
    } else {
        s.params
    });
    for t in s.tail {
        let t = doc::shared(t);
        let own_line = doc::concat(vec![doc::hardline(), t.clone()]);
        let fits = doc::group(doc::concat(vec![doc::line(), t]));
        parts.push(cont(
            s.continuation,
            match s.params_id {
                Some(id) => doc::if_break_in(id, own_line, fits),
                None => fits,
            },
        ));
    }
    doc::group(doc::concat(parts))
}

/// The list of parameters of a signature: one per line from `min_params` of them on (`usize::MAX`:
/// never), else `otherwise`.
pub fn parameter_list(
    cx: &FormatCtx<'_>,
    node: &SyntaxNode,
    min_params: usize,
    trailing_comma: TrailingComma,
    otherwise: ListLayout,
) -> Result<Doc, FormatError> {
    let count = node
        .children()
        .filter(|c| !c.text_range().is_empty())
        .count();
    let style = ListStyle {
        trailing_comma,
        layout: if count >= min_params || (min_params != usize::MAX && wraps_annotated(cx, node)) {
            ListLayout::Break
        } else {
            otherwise
        },
        ..ListStyle::default()
    };
    delimited_list(cx, node, &style)
}

/// Does the option `signature_wrap_annotated` ask for one parameter per line and a parameter
/// have an annotation among its modifiers?
fn wraps_annotated(cx: &FormatCtx<'_>, node: &SyntaxNode) -> bool {
    let g = cx.grammar;
    cx.options
        .flag(core_config::opt::SIGNATURE_WRAP_ANNOTATED, false)
        && node.children().any(|p| {
            p.children().any(|m| {
                g.has_tag(m.kind(), "modifiers")
                    && m.children().any(|a| g.has_tag(a.kind(), "annotation"))
            })
        })
}

/// What [`declaration`] needs to know of its grammar.
pub struct DeclarationKinds<'a> {
    /// A function (its `where` follows the `)`); else an `impl`-like block.
    pub function: bool,
    pub clause: SyntaxKind,
    pub params: SyntaxKind,
    pub ret: SyntaxKind,
    /// The generic parameters of a function: they break when their line, with the `(` after
    /// them and three columns more, does not fit.
    pub generics: Option<SyntaxKind>,
    /// The kinds of node that hold the body.
    pub bodies: &'a [SyntaxKind],
}

/// Lays out a run of elements in sequence, each by the given printer.
pub type PlainRun<'a> = dyn Fn(
        &[SyntaxElement],
        &dyn Fn(&SyntaxElement) -> Result<Doc, FormatError>,
    ) -> Result<Doc, FormatError>
    + 'a;

/// How a language prints the parts of [`declaration`].
pub struct DeclarationHooks<'a> {
    pub print: &'a dyn Fn(&SyntaxElement) -> Result<Doc, FormatError>,
    /// The parameter list, with the group id its items must use.
    pub params: &'a dyn Fn(&SyntaxNode, GroupId) -> Result<Doc, FormatError>,
    pub ret: &'a dyn Fn(&SyntaxNode) -> Result<Doc, FormatError>,
    /// The words of a run laid out in sequence, each part by the given printer.
    pub plain: &'a PlainRun<'a>,
}

/// A function or an `impl` (`els`: the elements after the leading comments): the parameters break
/// before the return type, `where` follows the `)` of parameters that stand one per line (an
/// `impl`: the line of the header), the body brace starts a line after a `where` or a header that
/// broke, and an empty body is `{}` only when the head is one line.
pub fn declaration(
    cx: &FormatCtx<'_>,
    els: &[SyntaxElement],
    kinds: &DeclarationKinds<'_>,
    hooks: &DeclarationHooks<'_>,
) -> Result<Doc, FormatError> {
    let is_fn = kinds.function;
    let stop = els
        .iter()
        .position(|e| e.kind() == kinds.clause || kinds.bodies.contains(&e.kind()))
        .unwrap_or(els.len());
    let (pre, post) = els.split_at(stop);
    let params_id = doc::new_group_id();
    // (the group of the generic parameters of a function: broken, the parameters break too)
    let generics_id = doc::new_group_id();
    let print = |e: &SyntaxElement| match e {
        // (no parameters: the parentheses part when the header is too long)
        SyntaxElement::Node(p)
            if p.kind() == kinds.params && crate::seq::kids(cx, p).len() == 2 =>
        {
            Ok(doc::group_with_id(
                params_id,
                doc::concat(vec![doc::lit("("), doc::softline(), doc::lit(")")]),
            ))
        }
        SyntaxElement::Node(p) if p.kind() == kinds.params => {
            let d = (hooks.params)(p, params_id)?;
            Ok(if is_fn && kinds.generics.is_some() {
                doc::if_break_in(generics_id, d.clone().broken_tail(), d)
            } else {
                d
            })
        }
        SyntaxElement::Node(g) if is_fn && Some(g.kind()) == kinds.generics => {
            let d = (hooks.print)(e)?;
            Ok(match (d.flat_width(), d.clone().try_flattened()) {
                (Some(w), Some(flat)) => doc::fits_at_cursor_line(
                    w + 4,
                    flat,
                    doc::group_broken_with_id(generics_id, d.broken_tail()),
                ),
                _ => d,
            })
        }
        // (flat as long as the parameters are, so that they break before the type does)
        SyntaxElement::Node(r) if r.kind() == kinds.ret => {
            let d = (hooks.ret)(r)?;
            Ok(doc::if_break_in(params_id, d.clone(), d.flattened()))
        }
        _ => (hooks.print)(e),
    };
    let seq_by = |els: &[SyntaxElement]| (hooks.plain)(els, &print);
    let (clause, body) = match post.first() {
        Some(SyntaxElement::Node(w)) if w.kind() == kinds.clause => (Some(w), &post[1..]),
        _ => (None, post),
    };
    let empty = match body {
        [SyntaxElement::Node(b)] => {
            // (a block with a node inside is not empty: the body's text is never copied)
            let mut words = String::new();
            let mut tokens_only = true;
            for c in b.children_with_tokens() {
                match c {
                    SyntaxElement::Token(t) => words.push_str(t.text()),
                    SyntaxElement::Node(_) => {
                        tokens_only = false;
                        break;
                    }
                }
            }
            tokens_only
                && words
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .eq("{}".chars())
        }
        _ => false,
    };
    let has_ret = pre.iter().any(|e| e.kind() == kinds.ret);
    // (an `impl` with nothing in it keeps `where` and its one line on the header)
    let snug = if is_fn { !has_ret } else { empty };
    let clause_doc = match clause {
        Some(w) => {
            let space = match (is_fn, snug) {
                (true, true) => doc::if_break_in(params_id, doc::lit(" "), doc::hardline()),
                (false, true) => doc::lit(" "),
                _ => doc::hardline(),
            };
            let semi = matches!(body, [t] if crate::seq::is_tok(t, ";"));
            let tail = if body.is_empty() || semi {
                doc::nil()
            } else {
                doc::hardline()
            };
            let comma = (is_fn && !semi) || (!is_fn && !empty);
            super::clause_lines(cx, w, hooks.print, space, comma, tail)?
        }
        None => doc::nil(),
    };
    let braces = doc::concat(vec![doc::lit("{"), doc::hardline(), doc::lit("}")]);
    // (what follows the header: `broken` when an `impl` header moved its `for` below)
    let rest = |broken: bool| -> Result<Doc, FormatError> {
        let mut parts = vec![clause_doc.clone()];
        if empty {
            parts.push(if clause.is_some() {
                braces.clone()
            } else if is_fn {
                doc::concat(vec![
                    doc::lit(" "),
                    doc::if_break_in(params_id, braces.clone(), doc::lit("{}")),
                ])
            } else if broken {
                doc::concat(vec![doc::hardline(), braces.clone()])
            } else {
                doc::lit(" {}")
            });
        } else if matches!(body, [t] if crate::seq::is_tok(t, ";")) {
            parts.push((hooks.print)(&body[0])?);
        } else if !body.is_empty() {
            if clause.is_none() {
                parts.push(if is_fn || !broken {
                    super::compound::gap_before(cx, &body[0])
                } else {
                    doc::hardline()
                });
            }
            parts.push(seq_by(body)?);
        }
        Ok(doc::concat(parts))
    };
    // (an `impl` header that does not fit moves its `for` below, unless its type has at most one
    // generic argument)
    let for_at = pre
        .iter()
        .position(|e| crate::seq::is_tok(e, "for"))
        .filter(|_| !is_fn);
    let heads: Vec<Doc> = match for_at {
        None => vec![seq_by(pre)?],
        Some(at) => {
            let (left, right) = (seq_by(&pre[..at])?, seq_by(&pre[at..])?);
            let flat = doc::concat(vec![left.clone(), doc::lit(" "), right.clone()]);
            if pre[at..].iter().any(|e| separates(cx, e)) {
                let moved = doc::indent(doc::concat(vec![doc::hardline(), right]));
                vec![flat, doc::concat(vec![left, moved])]
            } else {
                vec![flat]
            }
        }
    };
    let mut cands = Vec::new();
    if let (false, true, Some(w)) = (is_fn, empty, clause) {
        // (an `impl` with a `where` clause and nothing in it: one line when it fits, else the
        // clause on lines of its own)
        let print_el = |e: &SyntaxElement| (hooks.print)(e);
        let words = crate::seq::kids(cx, w);
        let mut one = vec![doc::lit(" "), print_el(&words[0])?, doc::lit(" ")];
        let mut preds = Vec::new();
        for e in words.iter().skip(1).filter(|e| !crate::seq::is_tok(e, ",")) {
            preds.push(print_el(e)?);
        }
        let preds_len = preds.len();
        one.push(doc::join(&doc::lit(", "), preds));
        let one = doc::concat(one);
        let own = super::clause_lines(cx, w, &print_el, doc::hardline(), true, doc::hardline())?;
        let line = doc::concat(vec![heads[0].clone(), one, doc::lit(" {}")]);
        // (only a clause of one predicate)
        cands.extend(line.try_flattened().filter(|_| preds_len == 1));
        for h in heads {
            cands.push(doc::concat(vec![h, own.clone(), braces.clone()]));
        }
    } else {
        for (i, h) in heads.into_iter().enumerate() {
            cands.push(doc::concat(vec![h, rest(i > 0)?]));
        }
    }
    let body = if cands.len() == 1 {
        cands.remove(0)
    } else {
        doc::conditional_group(cands)
    };
    Ok(body)
}

/// Does `e` hold a comma that separates two items (not one that ends a list, which the source may or may not have)?
fn separates(cx: &FormatCtx<'_>, e: &SyntaxElement) -> bool {
    let next = |t: &core_syntax::SyntaxToken| {
        let mut n = t.next_token();
        while n.as_ref().is_some_and(|x| cx.grammar.is_trivia(x.kind())) {
            n = n.and_then(|x| x.next_token());
        }
        n
    };
    let tokens: Vec<core_syntax::SyntaxToken> = match e {
        SyntaxElement::Token(t) => vec![t.clone()],
        SyntaxElement::Node(n) => n
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .collect(),
    };
    tokens.iter().any(|t| {
        t.text() == ","
            && next(t).is_some_and(|n| !matches!(n.text(), ">" | ")" | "]" | "}"))
    })
}

/// `head: bounds {`: the bounds follow the colon on the line of the head when they fit there,
/// else they stand on a line of their own below it and the brace starts a line (an empty body is
/// `{` and `}` on lines of their own). `head` ends in the colon; `body` is the braces.
pub fn bounds_below(
    head: Doc,
    bounds: Doc,
    body: &SyntaxNode,
    print_body: &dyn Fn(&SyntaxNode) -> Result<Doc, FormatError>,
) -> Result<Doc, FormatError> {
    let id = doc::new_group_id();
    // (the group holds the bounds only: comments in front of the head would break it)
    let header = doc::concat(vec![
        head,
        doc::group_with_id(
            id,
            doc::concat(vec![
                doc::indent(doc::concat(vec![doc::line(), bounds])),
                // (the brace after them takes its columns)
                doc::reserve(2),
            ]),
        ),
    ]);
    let apart = if only_braces(body) {
        doc::concat(vec![
            doc::hardline(),
            doc::lit("{"),
            doc::hardline(),
            doc::lit("}"),
        ])
    } else {
        doc::concat(vec![doc::hardline(), print_body(body)?])
    };
    let beside = doc::concat(vec![doc::lit(" "), print_body(body)?]);
    Ok(doc::concat(vec![
        header,
        doc::fits_stop(),
        doc::if_break_in(id, apart, beside),
    ]))
}

/// Is the node a pair of braces with nothing inside?
fn only_braces(b: &SyntaxNode) -> bool {
    let mut words = String::new();
    for c in b.children_with_tokens() {
        match c {
            SyntaxElement::Token(t) => words.push_str(t.text()),
            SyntaxElement::Node(_) => return false,
        }
    }
    words
        .chars()
        .filter(|c| !c.is_whitespace())
        .eq("{}".chars())
}
