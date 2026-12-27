//! CSS, SCSS and Less formatting: Prettier's output for rules, selectors, declarations, values and
//! at-rules. Preludes and values are printed from the component-value tree (`value.rs`) and
//! selectors from the same items (`selector.rs`); a construct the printer does not know is kept as
//! written. SCSS and Less constructs (control flow, mixins, maps, guards) are kept as written, and
//! their rules and declarations go through the common printer.
//!
//! concept: block-and-statements, key-value-layout, token-case

mod check;
mod selector;
mod text;
mod value;

use crate::Dialect;
use crate::generated::kind as k;
use core_config::shared;
use core_format::comments;
use core_format::context::comment_doc;
use core_format::doc::{self, Doc};
use core_format::shapes::{dangling_comments, document, statement_sequence};
use core_format::{FormatCtx, FormatError, NodeFormatter};
use core_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, TextRange};
use std::borrow::Cow;
use value::{Item, St, items, items_with_edges, unhandled_comments};

include!("../schema.generated.rs");

pub struct CssFormatter {
    dialect: Dialect,
}

impl CssFormatter {
    pub const fn new(dialect: Dialect) -> Self {
        CssFormatter { dialect }
    }
}

/// What the printer works with: the context, the dialect and the quote option.
pub(crate) struct Pr<'a, 'b> {
    cx: &'a FormatCtx<'b>,
    dialect: Dialect,
    single: bool,
}

/// At-rules whose parameters are CSS and are printed as values in every dialect.
/// Properties whose value keeps the line breaks of the source.
const GRID: &[&str] = &[
    "grid",
    "grid-area",
    "grid-template",
    "grid-template-areas",
    "grid-template-columns",
    "grid-template-rows",
];

/// SCSS at-rules whose parameters are values; those in the second list take arguments.
const SCSS_AT_RULES: &[&str] = &[
    "if", "else", "each", "for", "while", "return", "debug", "warn", "error", "use", "forward",
    "extend", "at-root",
];
const SCSS_CALLS: &[&str] = &["include", "mixin", "function", "use", "forward"];

const CSS_AT_RULES: &[&str] = &[
    "charset",
    "import",
    "namespace",
    "media",
    "supports",
    "container",
    "layer",
    "property",
    "font-face",
    "font-feature-values",
    "counter-style",
    "page",
    "viewport",
    "document",
    "scope",
    "starting-style",
    "custom-media",
    "custom-selector",
    "keyframes",
    "-webkit-keyframes",
    "-moz-keyframes",
    "-o-keyframes",
];

impl NodeFormatter for CssFormatter {
    fn format_node(
        &self,
        node: &SyntaxNode,
        cx: &FormatCtx<'_>,
    ) -> Result<Option<Doc>, FormatError> {
        let pr = Pr {
            cx,
            dialect: self.dialect,
            single: cx.options.bool(SINGLE_QUOTE),
        };
        Ok(Some(match node.kind() {
            k::STYLESHEET if pr.declarations_only() => pr.declarations(node)?,
            k::STYLESHEET => document(cx, node, cx.options.max_blank_lines(), None)?,
            k::RULE => pr.rule(node)?,
            k::AT_RULE => pr.at_rule(node)?,
            k::DECLARATION => pr.declaration(node),
            k::STATEMENT => pr.statement(node),
            k::EMPTY => pr.empty(node),
            _ => return Ok(None),
        }))
    }

    fn value<'a>(&self, item: &'a SyntaxElement) -> Cow<'a, str> {
        match item {
            SyntaxElement::Token(t) => normalized(t),
            SyntaxElement::Node(n) => check::value(n).into(),
        }
    }
}

/// A token's text without what the formatter rewrites: case of keywords, hex digits and units,
/// the spelling of numbers, quotes and the space inside `url()`.
fn normalized(t: &SyntaxToken) -> Cow<'_, str> {
    let s = t.text();
    if text::attached_to_word(t) {
        return s.into();
    }
    match t.kind() {
        k::NUMBER => text::number(s).into(),
        k::PERCENTAGE => text::percentage(s).into(),
        k::DIMENSION => text::dimension(s).to_ascii_lowercase().into(),
        k::STRING => {
            let s = text::string(s, false);
            s[1..s.len() - 1].to_string().into()
        }
        k::URL => text::url(s).to_ascii_lowercase().into(),
        // The value of an attribute selector (`[a=B]`) keeps its case and gets quotes.
        k::IDENT if after_equals(t) => s.into(),
        k::IDENT | k::HASH | k::AT_KEYWORD => s.to_ascii_lowercase().into(),
        _ => s.into(),
    }
}

/// Does `=` come right before the token (blanks apart)?
fn after_equals(t: &SyntaxToken) -> bool {
    let mut prev = t.prev_token();
    while let Some(p) = prev.as_ref().filter(|p| value::is_trivia(p.kind())) {
        prev = p.prev_token();
    }
    prev.is_some_and(|p| p.text() == "=")
}

fn has_comments(node: &SyntaxNode) -> bool {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .any(|t| matches!(t.kind(), k::COMMENT | k::LINE_COMMENT))
}

fn child(node: &SyntaxNode, kind: SyntaxKind) -> Option<SyntaxNode> {
    node.children().find(|c| c.kind() == kind)
}

fn semicolon(node: &SyntaxNode) -> Option<SyntaxToken> {
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| t.kind() == k::SEMICOLON)
}

impl Pr<'_, '_> {
    /// Is the text a list of declarations a host hands over (`style=""`, see `parse`)?
    fn declarations_only(&self) -> bool {
        core_format::EmbedMode::of(self.cx.options) == Some(core_format::EmbedMode::Declarations)
    }

    /// The declarations of the rule `parse` wrapped them in, one per line, without the braces.
    fn declarations(&self, root: &SyntaxNode) -> Result<Doc, FormatError> {
        let block = root
            .descendants()
            .find(|n| n.kind() == k::BLOCK)
            .ok_or_else(|| FormatError::Shape("declarations".into()))?;
        let stmts: Vec<SyntaxNode> = block.children().collect();
        statement_sequence(self.cx, &stmts, self.cx.options.max_blank_lines())
    }

    /// `{`, the statements one per line and indented, `}`.
    fn block(&self, block: &SyntaxNode) -> Result<Doc, FormatError> {
        let cx = self.cx;
        let no_tokens = || FormatError::Shape("block without braces".into());
        let open = cx.first_token(block).ok_or_else(no_tokens)?;
        let close = cx.last_token(block).ok_or_else(no_tokens)?;
        let head = doc::concat(vec![self.lead(&open, false), doc::lit("{")]);
        let tail = doc::concat(vec![doc::lit("}"), cx.trailing_comments_doc(&close)]);
        let stmts: Vec<SyntaxNode> = block.children().collect();
        // A comment after `{` on its line is the first thing in the block.
        let opening = comments::trailing_comments(cx.grammar, &open);
        let closing = comments::leading_comments(cx.grammar, &close);
        let mut inner = vec![dangling_comments(&opening, false)];
        if !stmts.is_empty() {
            inner.push(doc::hardline());
            inner.push(statement_sequence(
                cx,
                &stmts,
                cx.options.max_blank_lines(),
            )?);
        }
        let blank_before =
            !stmts.is_empty() && comments::blank_lines_before(cx.grammar, &close) > 0;
        inner.push(dangling_comments(&closing, blank_before));
        Ok(doc::concat(vec![
            head,
            doc::indent(doc::concat(inner)),
            doc::hardline(),
            tail,
        ]))
    }

    /// The comments after a statement's `;` on its line, as text (they count for the width, as in
    /// Prettier).
    fn trail(&self, tok: &SyntaxToken) -> Doc {
        let cs = comments::trailing_comments(self.cx.grammar, tok);
        doc::concat(
            cs.iter()
                .flat_map(|c| [doc::lit(" "), comment_doc(c)])
                .collect(),
        )
    }

    /// The comments before a statement, each on its own line; `blank`: a blank line after the
    /// last one stays (not before a `{`).
    fn lead(&self, tok: &SyntaxToken, blank: bool) -> Doc {
        self.lead_with(tok, blank, false)
    }

    /// `lead`; `inline`: block comments stay on the line of what follows (the parameters of an
    /// at-rule, where a comment on its own line would be read back as trailing the name).
    fn lead_with(&self, tok: &SyntaxToken, blank: bool, inline: bool) -> Doc {
        let mut parts = Vec::new();
        let all = comments::leading_comments(self.cx.grammar, tok);
        for (i, c) in all.iter().enumerate() {
            parts.push(comment_doc(c));
            // Block comments on one line stay on it.
            if c.kind == comments::CommentKind::Block
                && (inline || i + 1 < all.len() && c.breaks_after == 0)
            {
                parts.push(doc::lit(" "));
                continue;
            }
            parts.push(doc::hardline());
            if c.breaks_after >= 2 && (blank || i + 1 < all.len()) {
                parts.push(doc::hardline());
            }
        }
        doc::concat(parts)
    }

    /// A prelude, property or value node printed by `print`; kept as written when it holds a
    /// comment inside or `print` gives up.
    fn node_with(&self, node: &SyntaxNode, print: impl FnOnce(&[Item]) -> Option<Doc>) -> Doc {
        self.node_with_lead(node, false, print)
    }

    fn node_with_lead(
        &self,
        node: &SyntaxNode,
        inline: bool,
        print: impl FnOnce(&[Item]) -> Option<Doc>,
    ) -> Doc {
        let cx = self.cx;
        let body = if unhandled_comments(node, Some(node.text_range())) {
            None
        } else {
            print(&items(node))
        };
        match (body, cx.first_token(node), cx.last_token(node)) {
            (Some(body), Some(first), Some(last)) => doc::concat(vec![
                self.lead_with(&first, true, inline),
                body,
                cx.trailing_comments_doc(&last),
            ]),
            _ => cx.verbatim_node(node),
        }
    }

    fn rule(&self, node: &SyntaxNode) -> Result<Doc, FormatError> {
        let block = child(node, k::BLOCK)
            .ok_or_else(|| FormatError::Shape("rule without a block".into()))?;
        let keyframes = node
            .ancestors()
            .skip(1)
            .find(|a| a.kind() == k::AT_RULE)
            .and_then(|a| self.cx.first_token(&a))
            .is_some_and(|t| t.text().to_ascii_lowercase().ends_with("keyframes"));
        let mut parts = Vec::new();
        if let Some(prelude) = child(node, k::PRELUDE) {
            // What is not a selector this printer knows is kept as written (a single line in the
            // preferred quotes).
            let one_line = !value::raw_text(&prelude).contains('\n');
            parts.push(self.node_with(&prelude, |i| {
                let plain = || {
                    let comment = i
                        .iter()
                        .any(|t| t.tok(k::COMMENT).or(t.tok(k::LINE_COMMENT)).is_some());
                    // An interpolation is read as written, but for its blanks.
                    let interp = i
                        .iter()
                        .any(|t| matches!(t, Item::Grp(g) if g.open.kind() == k::INTERP_OPEN));
                    ((one_line || interp) && !comment).then(|| doc::text(self.plain(i)))
                };
                self.selectors(i, keyframes, false).or_else(plain)
            }));
            // Comments before the `{` go on their own lines.
            let lead = self
                .cx
                .first_token(&block)
                .is_some_and(|o| !comments::leading_comments(self.cx.grammar, &o).is_empty());
            // A line comment after the last token of the prelude would swallow the `{`.
            let line_comment = self.cx.last_token(&prelude).is_some_and(|t| {
                comments::trailing_comments(self.cx.grammar, &t)
                    .iter()
                    .any(|c| c.kind == comments::CommentKind::Line)
            });
            parts.push(if lead || line_comment {
                doc::hardline()
            } else {
                doc::lit(" ")
            });
        }
        parts.push(self.block(&block)?);
        Ok(doc::concat(parts))
    }

    fn at_rule(&self, node: &SyntaxNode) -> Result<Doc, FormatError> {
        let cx = self.cx;
        let kw = cx
            .first_token(node)
            .ok_or_else(|| FormatError::Shape("at-rule without a name".into()))?;
        let prelude = child(node, k::PRELUDE);
        let pitems = prelude.as_ref().map(items).unwrap_or_default();
        let name = kw.text().to_ascii_lowercase();
        // `@var: value` (Less) and `@detached()` keep their name as written.
        let block = child(node, k::BLOCK);
        let sass = self.dialect == Dialect::Scss;
        let ctrl = sass && matches!(name.as_str(), "@if" | "@else" | "@each" | "@for" | "@while");
        let args = sass && SCSS_CALLS.contains(&&name[1..]);
        let css = CSS_AT_RULES.contains(&&name[1..])
            || sass && (args || SCSS_AT_RULES.contains(&&name[1..]));
        let variable = pitems.first().is_some_and(|i| {
            i.tok(k::COLON).is_some() && (!css || i.start() == kw.text_range().end())
        }) && (self.dialect == Dialect::Less || block.is_none());
        // Comments around the colon of a detached ruleset are kept as written.
        if variable
            && block.is_some()
            && (prelude.as_ref().is_some_and(has_comments)
                || node
                    .children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .skip_while(|t| t.kind() != k::AT_KEYWORD)
                    .any(|t| matches!(t.kind(), k::COMMENT | k::LINE_COMMENT)))
        {
            return Ok(doc::concat(vec![cx.verbatim_node(node), doc::lit(";")]));
        }
        let call = !css
            && matches!(pitems.first(), Some(Item::Grp(g)) if g.open.text_range().start() == kw.text_range().end());
        let mut parts = vec![
            self.lead(&kw, true),
            if variable || call {
                doc::text(kw.text())
            } else {
                doc::text(name.clone())
            },
        ];
        // A line comment after the name ends its line, the parameters start on the next.
        let kw_comments = comments::trailing_comments(cx.grammar, &kw);
        let line_after_name = prelude.is_some()
            && kw_comments
                .iter()
                .any(|c| c.kind == comments::CommentKind::Line);
        if line_after_name {
            for c in &kw_comments {
                parts.push(doc::lit(" "));
                parts.push(comment_doc(c));
            }
            parts.push(doc::hardline());
        } else {
            parts.push(cx.trailing_comments_doc(&kw));
        }
        if let Some(p) = &prelude {
            if variable && block.is_some() && pitems.len() == 1 {
                parts.push(doc::lit(":"));
            } else if variable && pitems.iter().any(|i| i.is_delim("`")) {
                // Less inline JavaScript is kept as written.
                let raw = value::raw_text(p);
                parts.push(doc::lit(": "));
                parts.push(doc::text(raw[1..].trim_start()));
            } else if variable && !has_comments(p) {
                parts.push(doc::lit(":"));
                let st = St {
                    soft_start: false,
                    ..St::value(true)
                };
                parts.push(doc::lit(" "));
                parts.push(self.declaration_value(&pitems[1..], st, ""));
            } else {
                if !call && !line_after_name {
                    parts.push(doc::lit(" "));
                }
                parts.push(if css && name != "@charset" && !call {
                    let st = St {
                        media: matches!(name.as_str(), "@media" | "@custom-media"),
                        args: args || ctrl,
                        ctrl,
                        ..St::params()
                    };
                    self.node_with_lead(p, true, |i| Some(self.list(i, st)))
                } else {
                    self.node_with_lead(p, true, |i| {
                        if i.iter().any(|t| t.tok(k::LINE_COMMENT).is_some()) {
                            return None;
                        }
                        Some(doc::text(if name == "@charset" {
                            value::raw_text(p)
                        } else {
                            self.plain(i)
                        }))
                    })
                });
            }
        }
        match block {
            Some(block) => {
                // A control directive's `{` goes on its own line when its parameters break.
                if ctrl && prelude.is_some() {
                    let params = parts.split_off(parts.len() - 1);
                    // `@while (...) {`: a parenthesis holds the breaks.
                    let paren =
                        matches!(pitems.as_slice(), [Item::Grp(g)] if g.open.kind() == k::L_PAREN);
                    let end = if paren { doc::lit(" ") } else { doc::line() };
                    parts.push(doc::group(doc::concat(
                        params.into_iter().chain([end]).collect(),
                    )));
                } else {
                    // Comments before the `{` go on their own lines.
                    let lead = cx
                        .first_token(&block)
                        .is_some_and(|o| !comments::leading_comments(cx.grammar, &o).is_empty());
                    // A line comment in the parameters is written after them, before the `{`.
                    let line_comment = prelude.as_ref().is_some_and(|p| {
                        p.descendants_with_tokens()
                            .filter_map(|e| e.into_token())
                            .any(|t| {
                                comments::trailing_comments(cx.grammar, &t)
                                    .iter()
                                    .any(|c| c.kind == comments::CommentKind::Line)
                            })
                    });
                    parts.push(if lead || line_comment {
                        doc::hardline()
                    } else {
                        doc::lit(" ")
                    });
                }
                parts.push(self.block(&block)?);
                // A Less detached ruleset (`@name: { }`) ends with `;`.
                if variable {
                    parts.push(doc::lit(";"));
                }
                if let Some(next) = child(node, k::AT_RULE) {
                    parts.push(doc::lit(" "));
                    parts.push(cx.format(&next)?);
                }
            }
            None => {
                parts.push(doc::lit(";"));
                if let Some(semi) = semicolon(node) {
                    parts.push(self.trail(&semi));
                }
            }
        }
        Ok(doc::concat(parts))
    }

    /// `prop: value;` and the flags after the value.
    fn declaration(&self, node: &SyntaxNode) -> Doc {
        let cx = self.cx;
        let (Some(prop), Some(first)) = (child(node, k::PROPERTY), cx.first_token(node)) else {
            return cx.verbatim_node(node);
        };
        let pitems = items(&prop);
        let name = match pitems.as_slice() {
            [Item::Tok(t)] if t.kind() == k::IDENT => {
                if t.text().starts_with("--") || self.in_icss(node) {
                    t.text().to_string()
                } else {
                    t.text().to_ascii_lowercase()
                }
            }
            [Item::Tok(t)] if matches!(t.kind(), k::VARIABLE | k::AT_KEYWORD) => {
                t.text().to_string()
            }
            // `$var` in CSS, `*zoom`, `+color`: as written.
            [Item::Tok(t), ..] if t.kind() == k::DELIM && matches!(t.text(), "$" | "*" | "+") => {
                self.plain(&pitems)
            }
            // `--#{$prefix}-x`, `#{$side}-padding`: as written.
            [first, rest @ ..]
                if pitems.windows(2).all(|w| w[0].end() == w[1].start())
                    && pitems
                        .iter()
                        .any(|i| matches!(i, Item::Grp(g) if g.open.kind() == k::INTERP_OPEN))
                    && std::iter::once(first).chain(rest).all(|i| match i {
                        Item::Tok(t) => matches!(t.kind(), k::IDENT | k::VARIABLE),
                        Item::Grp(g) => g.open.kind() == k::INTERP_OPEN,
                        Item::Func(..) => false,
                    }) =>
            {
                self.plain(&pitems)
            }
            _ => {
                let text = cx.verbatim_node(node);
                return if semicolon(node).is_some() {
                    text
                } else {
                    doc::concat(vec![text, doc::lit(";")])
                };
            }
        };
        let value = child(node, k::VALUE);
        // What stands between the property and the value (`:` and comments) is printed as written.
        let mut colon = None;
        let mut vstart = TextRange::empty(0.into()).start();
        let mut inside = value.as_ref().map(|v| v.text_range());
        if let (Some(v), Some(end)) = (&value, pitems.last().map(|i| i.end())) {
            let first = v
                .descendants_with_tokens()
                .filter_map(|e| e.into_token())
                .find(|t| !value::is_trivia(t.kind()));
            let from = first.as_ref().map_or(end, |t| t.text_range().start());
            let range = TextRange::new(end, from.max(end));
            let between = first
                .iter()
                .flat_map(|f| std::iter::successors(f.prev_token(), |t| t.prev_token()))
                .take_while(|t| t.text_range().start() >= end);
            let (mut block, mut line) = (false, false);
            for t in between {
                block |= t.kind() == k::COMMENT;
                line |= t.kind() == k::LINE_COMMENT;
            }
            if block && !line {
                let raw = node
                    .text()
                    .slice(range - node.text_range().start())
                    .to_string();
                colon = Some(raw.trim().to_string());
                vstart = from;
                inside = inside.map(|r| r.cover(range));
            }
        }
        if unhandled_comments(node, inside) {
            return self.kept_indented(node);
        }
        // `--x: { color: red }`: a block of declarations.
        if let Some(block) = value.as_ref().and_then(|v| child(v, k::BLOCK)) {
            let Ok(block) = self.block(&block) else {
                return cx.verbatim_node(node);
            };
            return doc::concat(vec![
                self.lead(&first, true),
                doc::text(name.clone()),
                colon.map_or(doc::lit(":"), doc::text),
                doc::lit(" "),
                block,
                doc::lit(";"),
                semicolon(node).map_or(Doc::Nil, |semi| self.trail(&semi)),
            ]);
        }
        // A custom property of blanks only keeps them.
        if value.is_none() && name.starts_with("--") {
            let blanks: String = node
                .children_with_tokens()
                .filter_map(|e| e.into_token())
                .skip_while(|t| t.kind() != k::COLON)
                .skip(1)
                .take_while(|t| t.kind() != k::SEMICOLON)
                .filter(|t| t.kind() == k::WHITESPACE)
                .map(|t| t.text().to_string())
                .collect();
            return doc::concat(vec![
                self.lead(&first, true),
                doc::text(format!("{name}:{blanks};")),
                semicolon(node).map_or(Doc::Nil, |semi| self.trail(&semi)),
            ]);
        }
        let mut vitems: Vec<Item> = value.map(|v| items_with_edges(&v)).unwrap_or_default();
        if colon.is_some() {
            vitems.retain(|i| i.start() >= vstart);
        }
        if matches!(vitems.first(), Some(Item::Grp(g)) if g.open.kind() == k::L_BRACE)
            || matches!(vitems.as_slice(), [Item::Tok(a), Item::Tok(b), ..]
                if a.text().eq_ignore_ascii_case("progid") && b.kind() == k::COLON)
        {
            return cx.verbatim_node(node);
        }
        let st = St {
            flat: name == "composes",
            grid: GRID.contains(&name.as_str()),
            dollar: name.starts_with('$'),
            font: name.contains("font"),
            ..St::value(!name.starts_with("--"))
        };
        // Without a `;`, a comment after the value stands after the `;` that is added.
        let semi = semicolon(node);
        let keep = match semi {
            Some(_) => vitems.len(),
            None => vitems
                .iter()
                .rposition(|i| i.tok(k::COMMENT).is_none() && i.tok(k::LINE_COMMENT).is_none())
                .map_or(vitems.len(), |p| p + 1),
        };
        // Line comments first in a value (no comma list) stay after the colon, the rest is indented
        // below them: the layout of a value with its comments after the colon.
        let comments = vitems[..keep]
            .iter()
            .take_while(|i| i.tok(k::LINE_COMMENT).is_some())
            .count();
        let value_doc = if comments > 0
            && comments < keep
            && colon.is_none()
            && !vitems[..keep].iter().any(|i| i.tok(k::COMMA).is_some())
        {
            let mut lines = Vec::new();
            for c in &vitems[1..comments] {
                lines.push(doc::hardline());
                lines.push(self.value_token(c.token()));
            }
            lines.push(doc::hardline());
            lines.push(self.declaration_value(&vitems[comments..keep], st, ";"));
            doc::concat(vec![
                doc::lit(" "),
                self.value_token(vitems[0].token()),
                doc::indent(doc::concat(lines)),
            ])
        } else {
            doc::concat(vec![
                doc::lit(" "),
                self.declaration_value(&vitems[..keep], st, ";"),
            ])
        };
        let mut parts = vec![
            self.lead(&first, true),
            doc::text(name.clone()),
            colon.map_or(doc::lit(":"), doc::text),
            value_doc,
            semi.map_or(Doc::Nil, |semi| self.trail(&semi)),
        ];
        for c in &vitems[keep..] {
            parts.push(doc::lit(" "));
            parts.push(self.value_token(c.token()));
        }
        doc::concat(parts)
    }

    /// A declaration kept as written; the lines after a line comment are indented one level.
    fn kept_indented(&self, node: &SyntaxNode) -> Doc {
        let cx = self.cx;
        let tokens = || {
            node.descendants_with_tokens()
                .filter_map(|e| e.into_token())
        };
        let raw = value::raw_text(node);
        let (Some(first), Some(last)) = (cx.first_token(node), cx.last_token(node)) else {
            return Doc::Nil;
        };
        if !tokens().any(|t| t.kind() == k::LINE_COMMENT)
            || tokens().any(|t| t.kind() == k::COMMENT && t.text().contains('\n'))
        {
            return cx.verbatim_node(node);
        }
        let mut lines = raw.lines();
        // The blanks before a first-line comment are one space.
        let head = lines.next().unwrap_or_default();
        let head = match head.find("//") {
            Some(at) => format!(
                "{} {}",
                head[..at].split_whitespace().collect::<Vec<_>>().join(" "),
                head[at..].trim_end()
            ),
            None => head.trim_end().to_string(),
        };
        let mut parts = vec![self.lead(&first, true), doc::text(head)];
        let rest = lines
            .filter(|l| !l.trim().is_empty())
            .map(|l| doc::concat(vec![doc::hardline(), doc::text(l.trim())]))
            .collect();
        parts.push(doc::indent(doc::concat(rest)));
        parts.push(cx.trailing_comments_doc(&last));
        doc::concat(parts)
    }

    /// Are the property names of the declaration keys that are read by their case: in an `:import` or
    /// `:export` rule (CSS modules), a Less detached ruleset (`@map: {`) or mixin definition
    /// (`.mixin() {`), whose properties `@map[key]` looks up?
    fn in_icss(&self, node: &SyntaxNode) -> bool {
        node.ancestors()
            .filter(|a| matches!(a.kind(), k::RULE | k::AT_RULE))
            .filter_map(|r| child(&r, k::PRELUDE).map(|p| (r.kind(), p)))
            .any(|(kind, p)| {
                // (the text is read only for the preludes that can be one of these)
                let mut words = p
                    .descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .filter(|t| !value::is_trivia(t.kind()));
                let first = words.next();
                let (head, call) = (
                    first.as_ref().and_then(|t| t.text().chars().next()),
                    words
                        .last()
                        .or(first)
                        .is_some_and(|t| t.text().ends_with(')')),
                );
                if !(head == Some(':')
                    || kind == k::RULE && call && matches!(head, Some('.' | '#')))
                {
                    return false;
                }
                let s = value::raw_text(&p);
                let s = s.trim();
                if kind == k::AT_RULE {
                    return s.starts_with(':');
                }
                let name = s.get(1..).map(|n| {
                    n.trim_start_matches(|c: char| c.is_alphanumeric() || c == '-' || c == '_')
                });
                s.starts_with(":import")
                    || s.starts_with(":export")
                    || (s.starts_with(['.', '#'])
                        && s.ends_with(')')
                        && name.is_some_and(|n| n.trim_start().starts_with('(')))
            })
    }

    /// The value of a declaration with its flags (`!important`) and the closing text.
    fn declaration_value(&self, vitems: &[Item], st: St, end: &'static str) -> Doc {
        let mut n = vitems.len();
        let mut flags = Vec::new();
        while n >= 2 && vitems[n - 2].is_delim("!") && vitems[n - 1].tok(k::IDENT).is_some() {
            if let Item::Tok(t) = &vitems[n - 1] {
                flags.push(format!(" !{}", t.text().to_ascii_lowercase()));
            }
            n -= 2;
        }
        flags.reverse();
        let mut vitems = &vitems[..n];
        // (a comma in front of a flag is not trailing: `--a: in oklab, !important`)
        let comma = !flags.is_empty() && vitems.last().is_some_and(|i| i.tok(k::COMMA).is_some());
        if comma {
            vitems = &vitems[..n - 1];
        }
        let value = self.list(vitems, st);
        let comma = if comma { "," } else { "" };
        doc::concat(vec![
            value,
            doc::text(comma),
            doc::text(flags.concat()),
            doc::text(end),
        ])
    }

    /// A stray `;` with comments: they stay around it.
    fn empty(&self, node: &SyntaxNode) -> Doc {
        match self.cx.first_token(node) {
            Some(semi) => doc::concat(vec![
                self.lead(&semi, true),
                doc::lit(";"),
                self.trail(&semi),
            ]),
            None => Doc::Nil,
        }
    }

    /// A statement that is neither a rule nor a declaration (a Less mixin call): as written, with
    /// the quotes of its strings and a `;`.
    fn statement(&self, node: &SyntaxNode) -> Doc {
        let cx = self.cx;
        let value = child(node, k::VALUE);
        // A `{ }` argument (a detached ruleset or an `each()` body) is kept as written.
        let braces = value.as_ref().is_some_and(|v| {
            v.descendants().any(|n| {
                n.kind() == k::GROUP && cx.first_token(&n).is_some_and(|t| t.kind() == k::L_BRACE)
            })
        });
        let Some(value) =
            value.filter(|v| !braces && !unhandled_comments(node, Some(v.text_range())))
        else {
            return cx.verbatim_node(node);
        };
        doc::concat(vec![
            self.node_with(&value, |i| {
                (!i.iter().any(|t| t.tok(k::LINE_COMMENT).is_some())).then(|| {
                    // (a statement that starts with a number is a call of a mixin named `.3D`; the
                    // arguments of a call can name a class, `.m(1X)`, so they are kept as written)
                    let named = matches!(i.first(), Some(Item::Tok(t) | Item::Func(t, _))
                            if matches!(t.kind(), k::NUMBER | k::DIMENSION)
                                || t.text().starts_with(['.', '#']));
                    doc::text(self.plain_numbers(i, !named))
                })
            }),
            doc::lit(";"),
            semicolon(node).map_or(Doc::Nil, |semi| self.trail(&semi)),
        ])
    }
}
