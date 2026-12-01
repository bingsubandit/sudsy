//! Compound statements: a head, a body and the continuation clauses that follow it (`else`, the
//! `while` of a `do`). A body that is a block (`#block`) or an empty statement
//! (`#empty-statement`) stays on the head's line; any other statement goes on the next line,
//! indented, when it does not fit. A continuation keyword joins the `}` of a block body and
//! stands on a line of its own after any other body.
//!
//! concept: compound-statement
//! what: A head, a body and the continuation clauses (else, while of do) of a compound statement.
//! tools: Prettier if, while and do statements, google-java-format control statements
//! reads: tag:empty-statement

use crate::FormatCtx;
use crate::comments::{self, CommentKind};
use crate::doc::{self, Doc};
use crate::seq::{first, last};
use core_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

/// Where a body that is not a block goes (a language option such as `short_ifs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Join {
    /// On the next line when the enclosing group breaks (the head's group).
    Hang,
    /// On the head's line when the whole fits, else on the next line.
    Fits,
    /// Always on the next line.
    Never,
}

/// The body of a compound statement after its head. `inline`: a body that is not a block still
/// follows on the line (`else if`); `join`: where any other body goes.
pub fn body(
    cx: &FormatCtx<'_>,
    body: &SyntaxElement,
    printed: Doc,
    inline: bool,
    join: Join,
) -> Doc {
    let (g, kind) = (cx.grammar, body.kind());
    // (`while (x);`; with a comment before the `;` it is a body like any other)
    let bare = first(cx, body).is_none_or(|t| comments::leading_comments(g, &t).is_empty());
    if g.has_tag(kind, "empty-statement") && bare {
        printed
    } else if inline || g.has_tag(kind, "block") {
        doc::concat(vec![gap_before(cx, body), printed])
    } else {
        moved(printed, join)
    }
}

/// `keyword condition body` with a braced body: the keyword and the condition form a group, and the
/// body (its opening brace) goes on a line of its own when that group breaks, else after a blank.
pub fn condition_head(keyword: Doc, condition: Doc, body: Doc) -> Doc {
    condition_head_with(keyword, condition, body, doc::hardline())
}

/// [`condition_head`] where the brace of a head that broke follows `brace_break`
/// ([`doc::closer_break`]: it stays on the line of a condition that ends in closing brackets).
pub fn condition_head_with(keyword: Doc, condition: Doc, body: Doc, brace_break: Doc) -> Doc {
    let id = doc::new_group_id();
    doc::concat(vec![
        doc::group_with_id(id, doc::concat(vec![keyword, doc::lit(" "), condition])),
        doc::if_break_in(id, brace_break, doc::lit(" ")),
        body,
    ])
}

/// The elements of a conditional chain `if cond body else body` (the `else` followed by a body or
/// another chain, `head` and `otherwise` the texts of the two keywords): each `head` keyword with
/// its condition and braced body as [`condition_head`], the `else` joined to the `}` of a block
/// ([`continuation`]), and the body after it ([`body`], inline, joining the line when it fits).
/// Any other element follows after a blank. `print` lays out one element.
pub fn conditional_chain(
    cx: &FormatCtx<'_>,
    els: &[SyntaxElement],
    head: &str,
    otherwise: &str,
    print: &dyn Fn(&SyntaxElement) -> Result<Doc, crate::FormatError>,
) -> Result<Doc, crate::FormatError> {
    let is =
        |e: &SyntaxElement, text: &str| matches!(e, SyntaxElement::Token(t) if t.text() == text);
    let mut parts = Vec::new();
    let mut i = 0;
    while i < els.len() {
        let e = &els[i];
        let after_else = i > 0 && is(&els[i - 1], otherwise);
        match e {
            _ if is(e, head) && i + 2 < els.len() => {
                parts.push(condition_head_with(
                    print(e)?,
                    print(&els[i + 1])?,
                    print(&els[i + 2])?,
                    doc::closer_break(),
                ));
                i += 2;
            }
            SyntaxElement::Token(kw) if i > 0 && kw.text() == otherwise => {
                parts.push(continuation(cx, &els[i - 1], kw));
                parts.push(print(e)?);
            }
            _ if after_else => {
                parts.push(body(cx, e, print(e)?, true, Join::Fits));
            }
            _ => {
                if i > 0 {
                    parts.push(doc::lit(" "));
                }
                parts.push(print(e)?);
            }
        }
        i += 1;
    }
    Ok(doc::concat(parts))
}

/// A piece of a compound statement on one line: printed text, or a braced body.
pub enum Part {
    Text(Doc),
    Block(SyntaxNode),
}

/// The compound statement of `parts` on one line (`if c { a } else { b }`) when every text piece
/// is flat, every body is a one-statement block of a kind of `kinds`
/// ([`super::one_statement_block`]) and it fits within `width` columns; else `normal`.
pub fn one_line_compound(
    cx: &FormatCtx<'_>,
    parts: Vec<Part>,
    kinds: &[SyntaxKind],
    width: usize,
    normal: Doc,
) -> Doc {
    let flat: Option<Vec<Doc>> = parts
        .into_iter()
        .map(|p| match p {
            Part::Text(d) => d.flat_width().map(|_| d),
            Part::Block(b) => super::one_statement_block(cx, &b, kinds),
        })
        .collect();
    match flat {
        Some(f) => doc::one_line_within(width, doc::concat(f), normal),
        None => normal,
    }
}

/// A body on the line after its head, or joined to it when it fits.
fn moved(printed: Doc, join: Join) -> Doc {
    match join {
        Join::Hang => doc::indent(doc::concat(vec![doc::line(), printed])),
        Join::Fits => doc::group(doc::indent(doc::concat(vec![doc::line(), printed]))),
        Join::Never => doc::indent(doc::concat(vec![doc::hardline(), printed])),
    }
}

/// A blank before a body, or a line break when a line comment ends the line of the keyword in
/// front of it (`else // c`).
fn gap_before(cx: &FormatCtx<'_>, body: &SyntaxElement) -> Doc {
    let prev = first(cx, body)
        .and_then(|t| t.prev_token())
        .and_then(|mut t| {
            while cx.grammar.is_trivia(t.kind()) {
                t = t.prev_token()?;
            }
            Some(t)
        });
    let ends_line = prev.is_some_and(|t| {
        !matches!(t.text(), ")" | ";" | "]" | "}")
            && comments::trailing_comments(cx.grammar, &t)
                .iter()
                .any(|c| c.kind != CommentKind::Block)
    });
    if ends_line {
        doc::hardline()
    } else {
        doc::lit(" ")
    }
}

/// What stands between `prev` (the body before a continuation keyword `kw`) and `kw`: a blank
/// after a block, a line break after anything else or after a line comment, and the blank line
/// the source has before a comment in front of `kw`.
pub fn continuation(cx: &FormatCtx<'_>, prev: &SyntaxElement, kw: &SyntaxToken) -> Doc {
    let g = cx.grammar;
    let line_comment = last(cx, prev).is_some_and(|t| {
        comments::trailing_comments(g, &t)
            .iter()
            .any(|c| c.kind == CommentKind::Line)
    });
    let mut parts = vec![if g.has_tag(prev.kind(), "block") && !line_comment {
        doc::lit(" ")
    } else {
        doc::hardline()
    }];
    if !comments::leading_comments(g, kw).is_empty() && blank_before_first_comment(cx, kw) {
        parts.extend([doc::hardline(), doc::hardline()]);
    }
    doc::concat(parts)
}

/// Do two line breaks come before the first comment in front of `tok`?
fn blank_before_first_comment(cx: &FormatCtx<'_>, tok: &SyntaxToken) -> bool {
    let mut run = Vec::new();
    let mut cur = tok.prev_token();
    while let Some(t) = cur.filter(|t| cx.grammar.is_trivia(t.kind())) {
        cur = t.prev_token();
        run.push(t);
    }
    run.iter()
        .rev()
        .take_while(|t| !cx.grammar.has_tag(t.kind(), "comment"))
        .map(|t| comments::count_breaks(t.text()))
        .sum::<usize>()
        > 1
}

/// A block of kind `block` with no statement and no comment, as an element of a conditional chain
/// with an `else`: its closing brace stands on a line of its own.
pub fn empty_block_apart(cx: &FormatCtx<'_>, e: &SyntaxElement, block: SyntaxKind) -> Option<Doc> {
    let SyntaxElement::Node(b) = e else {
        return None;
    };
    let text = b.text().to_string();
    (b.kind() == block
        && crate::seq::kids(cx, b).len() == 2
        && !text.contains("//")
        && !text.contains("/*"))
    .then(|| doc::concat(vec![doc::lit("{"), doc::hardline(), doc::lit("}")]))
}

/// What a `let` with an `else` needs to know of its grammar.
pub struct LetElse<'a> {
    /// The kind of the `else` part (a word and a block).
    pub kind: SyntaxKind,
    /// The kinds of statement a one-line form may hold in its block.
    pub statements: &'a [SyntaxKind],
    /// The most columns of the one-line form.
    pub width: usize,
}

/// The tokens after the initializer of a `let` (`els`, from the one after the `=`), `assigned`
/// the printed `lhs = init`: the `else` stays behind a head that ends in closing brackets only, or
/// on a head of one line; else it stands on a line of its own, as the brace of an `if`. The whole
/// statement goes on one line when it fits `style.width`.
pub fn let_else(
    cx: &FormatCtx<'_>,
    els: &[SyntaxElement],
    init: usize,
    assigned: Doc,
    style: &LetElse<'_>,
    print: &dyn Fn(&SyntaxElement) -> Result<Doc, crate::FormatError>,
    print_all: &dyn Fn(&[SyntaxElement]) -> Result<Doc, crate::FormatError>,
) -> Result<Doc, crate::FormatError> {
    let else_parts = els
        .iter()
        .position(|e| e.kind() == style.kind)
        .and_then(|le| {
            let SyntaxElement::Node(l) = &els[le] else {
                return None;
            };
            let lk = crate::seq::kids(cx, l);
            let [w, SyntaxElement::Node(b)] = lk.as_slice() else {
                return None;
            };
            let mut parts = vec![
                Part::Text(print_all(&els[..le]).ok()?),
                Part::Text(doc::lit(" ")),
                Part::Text(print(w).ok()?),
                Part::Text(doc::lit(" ")),
                Part::Block(b.clone()),
            ];
            for e in &els[le + 1..] {
                parts.push(Part::Text(print(e).ok()?));
            }
            Some(parts)
        });
    let id = doc::new_group_id();
    let mut head = vec![assigned];
    let mut tail = Vec::new();
    for e in &els[init + 1..] {
        let part = print(e)?;
        if e.kind() == style.kind {
            tail.push(doc::if_break_in(id, doc::hardline(), doc::lit(" ")));
        } else if !crate::seq::is_tok(e, ";") {
            head.push(doc::lit(" "));
        }
        if tail.is_empty() {
            head.push(part);
        } else {
            tail.push(part);
        }
    }
    let d = doc::concat(vec![
        doc::group_with_id(id, doc::concat(head)),
        doc::concat(tail),
    ]);
    Ok(match else_parts {
        Some(p) => one_line_compound(cx, p, style.statements, style.width, d),
        None => d,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::printer::{PrintOptions, print};

    fn render(join: Join) -> String {
        let mut d = doc::concat(vec![doc::lit("if (a)"), moved(doc::lit("b();"), join)]);
        print(&mut d, &PrintOptions::default())
    }

    #[test]
    fn the_brace_moves_below_a_head_that_breaks() {
        let render = |cond: &'static str| {
            let mut d = condition_head(doc::lit("if"), doc::lit(cond), doc::lit("{}"));
            print(
                &mut d,
                &PrintOptions {
                    line_width: 12,
                    ..PrintOptions::default()
                },
            )
        };
        assert_eq!(render("a"), "if a {}");
        assert_eq!(render("aaaaaaaaaaaa"), "if aaaaaaaaaaaa\n{}");
    }

    #[test]
    fn a_compound_stays_on_one_line_within_its_width() {
        use crate::{DefaultFormatter, DirectiveTable, ResolvedOptions};
        let g = core_syntax::grammars::json();
        let (options, table) = (ResolvedOptions::default(), DirectiveTable::default());
        let cx = FormatCtx::new(g, &options, &table, &DefaultFormatter);
        let render = |width, text: Doc| {
            let mut d = one_line_compound(
                &cx,
                vec![Part::Text(text), Part::Text(doc::lit(" b"))],
                &[],
                width,
                doc::lit("normal"),
            );
            print(&mut d, &PrintOptions::default())
        };
        assert_eq!(render(10, doc::lit("a")), "a b");
        assert_eq!(render(2, doc::lit("a")), "normal");
        assert_eq!(render(10, doc::hardline()), "normal");
    }

    #[test]
    fn a_body_joins_the_head_only_when_the_policy_lets_it_fit() {
        assert_eq!(render(Join::Fits), "if (a) b();");
        assert_eq!(render(Join::Never), "if (a)\n  b();");
    }
}
