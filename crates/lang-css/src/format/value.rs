//! Component-value trees (preludes, properties, values) as flat item lists, and the printer for
//! values and at-rule parameters.
//!
//! concept: new component-value-layout, delimited-list
//! what: Component-value trees of values and at-rule parameters printed by value kind.
//! tools: Prettier postcss values

use super::{Pr, text};
use crate::Dialect;
use crate::generated::kind as k;
use core_format::context::verbatim_text;
use core_format::doc::{self, Doc};
use core_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, TextRange, TextSize};

pub(crate) enum Item {
    Tok(SyntaxToken),
    /// A name directly followed by its arguments.
    Func(SyntaxToken, Grp),
    Grp(Grp),
}

pub(crate) struct Grp {
    pub node: SyntaxNode,
    pub open: SyntaxToken,
    pub close: SyntaxToken,
    pub items: Vec<Item>,
}

pub(crate) fn is_trivia(kind: SyntaxKind) -> bool {
    core_syntax::kind::in_mask(k::TRIVIA_MASK, kind)
}

/// The significant children of a `Prelude`, `Property`, `Value`, `Function` or `Group` node.
/// Comments between the first and the last of them are items too.
pub(crate) fn items(node: &SyntaxNode) -> Vec<Item> {
    collect(node, false)
}

/// [`items`] with the comments before the first and after the last as well, for a node whose
/// edges nobody else prints.
pub(crate) fn items_with_edges(node: &SyntaxNode) -> Vec<Item> {
    collect(node, true)
}

fn collect(node: &SyntaxNode, edges: bool) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    let elements: Vec<SyntaxElement> = node.children_with_tokens().collect();
    let significant = |e: &SyntaxElement| match e {
        SyntaxElement::Token(t) => !is_trivia(t.kind()),
        SyntaxElement::Node(_) => true,
    };
    let first = elements.iter().position(significant).unwrap_or(0);
    let last = elements.iter().rposition(significant).unwrap_or(0);
    for (i, e) in elements.into_iter().enumerate() {
        match e {
            SyntaxElement::Token(t) if !is_trivia(t.kind()) => out.push(Item::Tok(t)),
            SyntaxElement::Token(t)
                if matches!(t.kind(), k::COMMENT | k::LINE_COMMENT)
                    && (edges || first < i && i < last) =>
            {
                out.push(Item::Tok(t));
            }
            SyntaxElement::Node(n) if matches!(n.kind(), k::GROUP | k::FUNCTION) => {
                // The comments around a nested node's tokens are in the node.
                let (lead, trail) = edge_comments(&n);
                if edges || i > first {
                    out.extend(lead.into_iter().map(Item::Tok));
                }
                if n.kind() == k::GROUP {
                    out.push(Item::Grp(grp(n)));
                } else {
                    let mut inner = items(&n).into_iter();
                    if let (Some(Item::Tok(name)), Some(Item::Grp(g))) =
                        (inner.next(), inner.next())
                    {
                        out.push(Item::Func(name, g));
                    }
                }
                if edges || i < last {
                    out.extend(trail.into_iter().map(Item::Tok));
                }
            }
            _ => {}
        }
    }
    out
}

/// The comments before the first and after the last significant token of a node.
fn edge_comments(node: &SyntaxNode) -> (Vec<SyntaxToken>, Vec<SyntaxToken>) {
    let toks: Vec<SyntaxToken> = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .collect();
    let first = toks.iter().position(|t| !is_trivia(t.kind())).unwrap_or(0);
    let last = toks.iter().rposition(|t| !is_trivia(t.kind())).unwrap_or(0);
    let comments = |range: &[SyntaxToken]| {
        range
            .iter()
            .filter(|t| matches!(t.kind(), k::COMMENT | k::LINE_COMMENT))
            .cloned()
            .collect()
    };
    (comments(&toks[..first]), comments(&toks[last + 1..]))
}

fn grp(node: SyntaxNode) -> Grp {
    let mut inner = items(&node);
    let (Some(Item::Tok(close)), true) = (inner.pop(), !inner.is_empty()) else {
        unreachable!("a group has its delimiters");
    };
    let Item::Tok(open) = inner.remove(0) else {
        unreachable!("a group starts with its opener");
    };
    Grp {
        node,
        open,
        close,
        items: inner,
    }
}

impl Item {
    pub fn start(&self) -> TextSize {
        match self {
            Item::Tok(t) | Item::Func(t, _) => t.text_range().start(),
            Item::Grp(g) => g.open.text_range().start(),
        }
    }

    pub fn end(&self) -> TextSize {
        match self {
            Item::Tok(t) => t.text_range().end(),
            Item::Func(_, g) | Item::Grp(g) => g.close.text_range().end(),
        }
    }

    pub fn token(&self) -> &SyntaxToken {
        match self {
            Item::Tok(t) | Item::Func(t, _) => t,
            Item::Grp(g) => &g.open,
        }
    }

    pub fn tok(&self, kind: SyntaxKind) -> Option<&SyntaxToken> {
        match self {
            Item::Tok(t) if t.kind() == kind => Some(t),
            _ => None,
        }
    }

    pub fn is_word(&self, words: &[&str]) -> bool {
        self.tok(k::IDENT)
            .is_some_and(|t| words.contains(&t.text()))
    }

    /// The first character of `==`, `!=`, `<`, `>`, `<=` or `>=`.
    pub fn is_comparison(&self) -> bool {
        ["=", "!", "<", ">"].iter().any(|d| self.is_delim(d))
    }

    pub fn is_delim(&self, text: &str) -> bool {
        self.tok(k::DELIM).is_some_and(|t| t.text() == text)
    }
}

/// The items between top-level commas, and whether a comma ends the list.
pub(crate) fn split_commas(items: &[Item]) -> (Vec<&[Item]>, bool) {
    let mut segs: Vec<&[Item]> = items.split(|i| i.tok(k::COMMA).is_some()).collect();
    let trailing = segs.len() > 1 && segs.last().is_some_and(|s| s.is_empty());
    if trailing {
        segs.pop();
    }
    (segs, trailing)
}

/// Source text from the first to the last significant token of a node.
pub(crate) fn raw_text(node: &SyntaxNode) -> String {
    let toks: Vec<SyntaxToken> = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .collect();
    let first = toks.iter().position(|t| !is_trivia(t.kind()));
    let last = toks.iter().rposition(|t| !is_trivia(t.kind()));
    match (first, last) {
        (Some(f), Some(l)) => toks[f..=l].iter().map(|t| t.text()).collect(),
        _ => String::new(),
    }
}

/// Comments between the first and the last significant token of `node` that [`items`] does not
/// carry: a line comment, or a block comment outside `inside` (the value of a declaration).
pub(crate) fn unhandled_comments(node: &SyntaxNode, inside: Option<TextRange>) -> bool {
    let toks: Vec<SyntaxToken> = node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .collect();
    let first = toks.iter().position(|t| !is_trivia(t.kind()));
    let last = toks.iter().rposition(|t| !is_trivia(t.kind()));
    let (Some(f), Some(l)) = (first, last) else {
        return false;
    };
    toks[f..l].iter().any(|t| {
        matches!(t.kind(), k::COMMENT | k::LINE_COMMENT)
            && !inside.is_some_and(|r| r.contains_range(t.text_range()))
    })
}

/// Where in the output a list of component values stands.
#[derive(Clone, Copy)]
pub(crate) struct St {
    /// Never broken: the inside of at-rule parameters' parentheses, of `url()` and of brackets.
    pub flat: bool,
    /// At-rule parameters: the list breaks after its commas and at its spaces, but not inside
    /// parentheses.
    pub params: bool,
    /// The top level of a declaration's value.
    pub top: bool,
    /// A top-level comma list with a multi-word item goes one item per line.
    pub break_multi: bool,
    /// Inside `calc()`: `*` and `/` get spaces.
    pub calc: bool,
    /// Inside parentheses: `:` is followed by a space.
    pub group: bool,
    /// A grid property: the line breaks of the value stay.
    pub grid: bool,
    /// Media queries: only the commas break.
    pub media: bool,
    /// A top-level comma list that does not fit starts on a new line (not after a Less variable).
    pub soft_start: bool,
    /// At-rule parameters whose parentheses are arguments that break one per line (`@include`).
    pub args: bool,
    /// The value of a `$variable`: its SCSS maps always break.
    pub dollar: bool,
    /// The parent group is a map or the named arguments of a call (`key: value` entries); `ops`:
    /// the entry being printed has an arithmetic operator.
    pub map: bool,
    pub ops: bool,
    /// The parent group is the arguments of a function.
    pub fun: bool,
    /// The group about to print holds the arguments of a function.
    pub call: bool,
    /// The parameters of an SCSS control directive: a comparison operator stays with the word
    /// before it.
    pub ctrl: bool,
    /// The group about to print is the configuration of `@use ... with (...)`.
    pub config: bool,
    /// Inside `url()`: `*` and `:` stay tight.
    pub url: bool,
    /// The group about to print is the key of a map entry: it breaks only when it does not fit.
    pub key: bool,
    /// The value of a `font` property: `/` after a call stays as written.
    pub font: bool,
    /// The arguments of a color adjuster (`blackness(+ 20%)`): a leading sign keeps its space.
    pub adjuster: bool,
}

impl St {
    /// The value of a declaration; `break_multi` is false for a custom property.
    pub fn value(break_multi: bool) -> Self {
        St {
            flat: false,
            params: false,
            top: true,
            break_multi,
            calc: false,
            group: false,
            grid: false,
            media: false,
            soft_start: true,
            args: false,
            dollar: false,
            map: false,
            ops: false,
            fun: false,
            call: false,
            ctrl: false,
            config: false,
            url: false,
            key: false,
            font: false,
            adjuster: false,
        }
    }

    /// The parameters of an at-rule.
    pub fn params() -> Self {
        St {
            params: true,
            break_multi: false,
            ..St::value(false)
        }
    }
}

const COLOR_ADJUSTERS: &[&str] = &[
    "red",
    "green",
    "blue",
    "alpha",
    "a",
    "rgb",
    "hue",
    "h",
    "saturation",
    "s",
    "lightness",
    "l",
    "whiteness",
    "w",
    "blackness",
    "b",
    "tint",
    "shade",
    "blend",
    "blenda",
    "contrast",
    "hsl",
    "hsla",
    "hwb",
    "hwba",
];

fn number_kind(kind: SyntaxKind) -> bool {
    matches!(kind, k::NUMBER | k::DIMENSION | k::PERCENTAGE)
}

/// In an SCSS control directive: a space that never breaks, before a comparison or `and`, `or`,
/// `not` and after `in`, `from`, `through`, `end`.
fn glued(prev: &Item, next: &Item) -> bool {
    next.is_comparison()
        || next.is_delim("*")
        || next.is_delim("+")
        || next.is_delim("-")
        || next.is_word(&["and", "or", "not"])
        || prev.is_word(&["in", "from", "through", "end"])
}

/// Does a blank line follow the comma, which stands on the line of the item before it?
fn blank_after(tok: &SyntaxToken) -> bool {
    let mut before = tok.prev_token();
    while let Some(t) = before.clone().filter(|t| t.kind() == k::WHITESPACE) {
        before = t.prev_token();
    }
    if before.is_some_and(|t| t.kind() == k::NEWLINE) {
        return false;
    }
    let mut breaks = 0;
    let mut next = tok.next_token();
    while let Some(t) = next {
        match t.kind() {
            k::NEWLINE => breaks += 1,
            k::WHITESPACE => {}
            _ => break,
        }
        next = t.next_token();
    }
    breaks > 1
}

/// Is the comma separated item more than one word? (`a b`, `1px/2px`; as Prettier's value parser
/// reads them, so is `-b` after a comma, but not `a/b`.)
fn multi_word(seg: &[Item], index: usize) -> bool {
    match seg {
        [Item::Tok(t)] => {
            index > 0
                && t.kind() == k::IDENT
                && t.text().starts_with('-')
                && !t.text().starts_with("--")
        }
        [] | [_] => false,
        // Not a word: `a/b` is one, `1px/2px` and `~"x"` are not.
        _ => {
            seg.windows(2).any(|w| w[0].end() != w[1].start())
                || !seg.iter().all(|i| {
                    matches!(i, Item::Tok(t) if matches!(t.kind(),
                        k::IDENT | k::DELIM | k::HASH | k::VARIABLE | k::AT_KEYWORD))
                })
        }
    }
}

/// Does the list print one item per line, starting on a new line (as `transition` does)?
pub(crate) fn breaks_list(items: &[Item], st: St) -> bool {
    let (segs, _) = split_commas(items);
    st.top
        && st.break_multi
        && segs.len() > 1
        && segs.iter().enumerate().any(|(i, s)| multi_word(s, i))
}

impl Pr<'_, '_> {
    /// The items as written, with runs of blanks as one space and strings in the preferred quote.
    pub fn plain(&self, items: &[Item]) -> String {
        self.plain_numbers(items, false)
    }

    /// [`plain`](Self::plain), with `numbers` in their canonical spelling.
    pub fn plain_numbers(&self, items: &[Item], numbers: bool) -> String {
        let mut out = String::new();
        let mut end = None;
        for it in items {
            // Less `@a   [b]`: a lookup after blanks is kept as written.
            if let (Some(e), Item::Grp(g)) = (end, it)
                && e != it.start()
                && self.dialect == Dialect::Less
                && g.open.kind() == k::L_BRACKET
            {
                out.push_str(&" ".repeat(usize::from(it.start() - e)));
                out.push_str(&raw_text(&g.node));
                end = Some(it.end());
                continue;
            }
            if end.is_some_and(|e| e != it.start()) {
                out.push(' ');
            }
            end = Some(it.end());
            match it {
                Item::Tok(t) if t.kind() == k::STRING => {
                    out.push_str(&text::string(t.text(), self.single))
                }
                Item::Tok(t) if numbers && t.kind() == k::NUMBER => {
                    out.push_str(&text::number(t.text()))
                }
                Item::Tok(t) if numbers && t.kind() == k::PERCENTAGE => {
                    out.push_str(&text::percentage(t.text()))
                }
                Item::Tok(t) if numbers && t.kind() == k::DIMENSION => {
                    out.push_str(&text::dimension(t.text()))
                }
                Item::Tok(t) => out.push_str(t.text()),
                Item::Func(name, g) => {
                    out.push_str(name.text());
                    out.push_str(&self.plain_group(g, numbers));
                }
                Item::Grp(g) => out.push_str(&self.plain_group(g, numbers)),
            }
        }
        out
    }

    fn plain_group(&self, g: &Grp, numbers: bool) -> String {
        // The blanks inside an interpolation are one space.
        let pad = |gap: bool| {
            if gap && g.open.kind() == k::INTERP_OPEN {
                " "
            } else {
                ""
            }
        };
        let first = g
            .items
            .first()
            .is_some_and(|i| i.start() != g.open.text_range().end());
        let last = g
            .items
            .last()
            .is_some_and(|i| i.end() != g.close.text_range().start());
        format!(
            "{}{}{}{}{}",
            g.open.text(),
            pad(first),
            self.plain_numbers(&g.items, numbers),
            pad(last),
            g.close.text()
        )
    }

    pub fn list(&self, items: &[Item], st: St) -> Doc {
        let (segs, trailing) = split_commas(items);
        // A top-level trailing comma has no use in SCSS and Less; in CSS it is a token of the value.
        let trailing = trailing && (self.dialect == Dialect::Css || !(st.top && !st.params));
        let inner = St { top: false, ..st };
        let mut docs: Vec<Doc> = segs.iter().map(|s| self.segment(s, inner)).collect();
        if trailing {
            let last = docs.pop().unwrap_or(Doc::Nil);
            docs.push(doc::concat(vec![last, doc::lit(",")]));
        }
        if docs.len() == 1 {
            return docs.remove(0);
        }
        // The comma belongs to the item before it, as `fill` measures the items.
        let hard = breaks_list(items, st);
        let n = docs.len();
        let mut parts = Vec::with_capacity(n * 2);
        for (i, d) in docs.into_iter().enumerate() {
            if i + 1 < n {
                parts.push(doc::concat(vec![d, doc::lit(",")]));
                // A blank line after a comma inside parentheses stays.
                let comma = segs[..=i].iter().map(|s| s.len() + 1).sum::<usize>() - 1;
                let blank =
                    st.group && matches!(items.get(comma), Some(Item::Tok(c)) if blank_after(c));
                parts.push(if blank && !st.flat {
                    doc::concat(vec![doc::line(), doc::hardline()])
                } else if st.flat {
                    doc::lit(" ")
                } else if hard {
                    doc::hardline()
                } else {
                    doc::line()
                });
            } else {
                parts.push(d);
            }
        }
        let broken = |first: Doc, parts: Vec<Doc>| {
            doc::indent(doc::concat(std::iter::once(first).chain(parts).collect()))
        };
        if st.flat || !st.top {
            doc::concat(parts)
        } else if hard {
            broken(doc::hardline(), parts)
        } else if st.ctrl {
            doc::group(broken(Doc::Nil, vec![doc::fill(parts)]))
        } else if st.params {
            doc::group(broken(Doc::Nil, parts))
        } else {
            let start = if st.soft_start {
                doc::softline()
            } else {
                Doc::Nil
            };
            doc::group(broken(start, vec![doc::fill(parts)]))
        }
    }

    /// Items between two commas: words separated where the source has space.
    fn segment(&self, items: &[Item], st: St) -> Doc {
        let st = St {
            ops: items
                .iter()
                .any(|i| ["+", "-", "*", "/", "%"].iter().any(|d| i.is_delim(d))),
            ..st
        };
        // A line comment first in an entry is on a line of its own; block comments break from
        // the rest only when they do not fit, and a map after them is indented.
        if let [first, rest @ ..] = items
            && !rest.is_empty()
            && first.tok(k::LINE_COMMENT).is_some()
        {
            return doc::concat(vec![
                self.item(first, st),
                doc::hardline(),
                self.segment(rest, st),
            ]);
        }
        let lead = items
            .iter()
            .take_while(|i| i.tok(k::COMMENT).is_some())
            .count();
        if lead > 0 && lead < items.len() {
            let mut v = Vec::with_capacity(lead * 2 + 1);
            for c in &items[..lead] {
                v.push(self.item(c, st));
                v.push(doc::line());
            }
            v.push(doc::indent(self.segment(&items[lead..], st)));
            return doc::group(doc::concat(v));
        }
        let mut parts: Vec<Doc> = Vec::new();
        let mut cur: Vec<Doc> = Vec::new();
        let colon = |i: &Item| st.group && !st.url && i.tok(k::COLON).is_some();
        let gap = |a: usize, b: usize| items[a].end() != items[b].start();
        // `*` always has spaces around it, `/` only in `calc()` and when it has some already.
        // (`a*b`, `--x-*` and `*=` are words.)
        let number = |i: &Item| matches!(i, Item::Tok(t) if number_kind(t.kind()));
        let interp =
            |i: Option<&Item>| matches!(i, Some(Item::Grp(g)) if g.open.kind() == k::INTERP_OPEN);
        let star = |j: usize| {
            items[j].is_delim("*")
                && !st.url
                && !interp(items.get(j.wrapping_sub(1)))
                && !interp(items.get(j + 1))
                && !(j > 0
                    && !gap(j - 1, j)
                    && (items[j - 1].tok(k::IDENT).is_some()
                        || self.dialect == Dialect::Less
                            && items[j - 1].tok(k::AT_KEYWORD).is_some()))
                && !(j + 1 < items.len() && !gap(j, j + 1) && items[j + 1].is_delim("="))
        };
        // SCSS and Less `/`: spaced when the source spaces it before, after a function or
        // parenthesis, or between a number and a word; `$a/2` is a word and `$a/ 2` keeps its
        // space after.
        let slash = |j: usize| {
            let (Some(left), Some(right)) = (items.get(j.wrapping_sub(1)), items.get(j + 1)) else {
                return false;
            };
            let word =
                |i: &Item| matches!(i, Item::Tok(t) if matches!(t.kind(), k::IDENT | k::VARIABLE));
            let named = |i: &Item| word(i) || i.tok(k::AT_KEYWORD).is_some();
            let call = |i: &Item| {
                matches!(i, Item::Func(..))
                    || matches!(i, Item::Grp(g) if g.open.kind() == k::L_PAREN)
            };
            let plus = items[j].is_delim("+")
                && [left, right].iter().any(|i| {
                    matches!(i, Item::Func(..))
                        || self.dialect != Dialect::Css
                            && (i.tok(k::VARIABLE).is_some() || i.tok(k::AT_KEYWORD).is_some())
                })
                // Less: `@a+ 2` stays.
                && !(self.dialect == Dialect::Less
                    && left.tok(k::AT_KEYWORD).is_some()
                    && !matches!(right, Item::Func(..))
                    && !gap(j - 1, j));
            plus || items[j].is_delim("/")
                && !interp(Some(left))
                && !interp(Some(right))
                && (!st.font || self.dialect != Dialect::Css)
                && (call(left)
                    || call(right)
                    || self.dialect != Dialect::Css && (named(left) || named(right)))
                && (gap(j - 1, j)
                    || !gap(j, j + 1)
                        && (call(left)
                            || left.tok(k::AT_KEYWORD).is_some()
                            || number(left) && (named(right) || matches!(right, Item::Func(..))))
                    || gap(j, j + 1) && !word(left))
        };
        let muldiv = |j: usize| star(j) || slash(j) || st.calc && items[j].is_delim("/");
        // `with (...)`: the parenthesis stays on the line and breaks.
        let config = |j: usize| {
            self.dialect == Dialect::Scss
                && matches!(&items[j], Item::Grp(g) if g.open.kind() == k::L_PAREN)
                && j > 0
                && items[j - 1]
                    .tok(k::IDENT)
                    .is_some_and(|t| t.text() == "with")
        };
        let has_config = (0..items.len()).any(config);
        // A sign at the start or after an operator belongs to the number or parenthesis after it.
        let sign = |j: usize| {
            !(st.adjuster && j == 0 && items.len() > 1 && gap(0, 1))
                && (items[j].is_delim("+") || items[j].is_delim("-"))
                && (j == 0
                    || ["+", "-", "*", "/", "%"]
                        .iter()
                        .any(|d| items[j - 1].is_delim(d)))
                && match items.get(j + 1) {
                    Some(Item::Grp(g)) => g.open.kind() == k::L_PAREN,
                    Some(next) => number(next),
                    None => false,
                }
        };
        // `round(1) +2` is `round(1) + 2`: a sign after a call or a variable is an operator.
        let split_plus = |j: usize| {
            j > 0
                && matches!(&items[j], Item::Tok(t) if number_kind(t.kind()) && t.text().starts_with('+'))
                && match &items[j - 1] {
                    Item::Func(..) => true,
                    Item::Grp(g) => g.open.kind() == k::L_PAREN,
                    Item::Tok(t) => match (self.dialect, t.kind()) {
                        (Dialect::Scss, k::VARIABLE) => true,
                        (Dialect::Less, k::AT_KEYWORD) => gap(j - 1, j),
                        _ => false,
                    },
                }
        };
        // `#{$a}/2px` is `#{$a}/ 2px` and `2px/#{$a}` is `2px /#{$a}`.
        let tight_interp_slash = |j: usize| {
            !st.url
                && j >= 1
                && j + 1 < items.len()
                && items[j].is_delim("/")
                && !gap(j - 1, j)
                && !gap(j, j + 1)
                && interp(items.get(j - 1)) != interp(items.get(j + 1))
        };
        // A binary `+` or `-` standing alone before a parenthesis gets a space after it.
        let spaced_sign = |j: usize| {
            self.dialect == Dialect::Css
                && j >= 2
                && (items[j - 1].is_delim("+") || items[j - 1].is_delim("-"))
                && !sign(j - 1)
                && gap(j - 2, j - 1)
                && matches!(&items[j], Item::Grp(g) if g.open.kind() == k::L_PAREN)
        };
        // `...` (arguments) is glued to what comes before.
        let dots = |j: usize| {
            items[j].is_delim(".")
                && (items
                    .get(j + 1)
                    .is_some_and(|n| n.is_delim(".") && !gap(j, j + 1))
                    || j > 0 && items[j - 1].is_delim("."))
        };
        // `50.` is `50`: a dot right after a number, alone or before `...`, is part of the number.
        let number_dot = |j: usize| {
            let run = items[j..]
                .iter()
                .enumerate()
                .take_while(|(n, d)| d.is_delim(".") && (*n == 0 || !gap(j + n - 1, j + n)))
                .count();
            j > 0 && number(&items[j - 1]) && !gap(j - 1, j) && matches!(run, 1 | 4)
        };
        let grid = st.grid && !st.group;
        let mut broke = false;
        let mut colon_at: Option<(usize, doc::GroupId)> = None;
        for (i, it) in items.iter().enumerate() {
            if number_dot(i) {
                continue;
            }
            if i > 0 {
                let prev = &items[i - 1];
                // A word right after a parenthesis (`url(a)print`) is a new word.
                let after_paren = matches!(prev, Item::Func(..))
                    || prev.tok(k::URL).is_some()
                    || matches!(prev, Item::Grp(g) if g.open.kind() == k::L_PAREN);
                let word = matches!(it, Item::Tok(t) if matches!(t.kind(),
                    k::IDENT | k::STRING | k::NUMBER | k::DIMENSION | k::PERCENTAGE | k::HASH));
                // Less lookups: `@map[key]`.
                let lookup = self.dialect == Dialect::Less
                    && matches!(it, Item::Grp(g) if g.open.kind() == k::L_BRACKET);
                let after_comment = prev.tok(k::LINE_COMMENT).is_some();
                let space = if after_comment || split_plus(i) || spaced_sign(i) {
                    true
                } else if tight_interp_slash(i) {
                    interp(items.get(i + 1))
                } else if tight_interp_slash(i - 1) {
                    interp(items.get(i.wrapping_sub(2)))
                } else if sign(i - 1)
                    || dots(i)
                    || colon(it)
                    || colon(prev)
                    || lookup
                    || it.tok(k::SEMICOLON).is_some()
                {
                    false
                } else {
                    st.ctrl && it.is_comparison() && matches!(prev, Item::Grp(_))
                        || muldiv(i)
                        || muldiv(i - 1)
                        || prev.end() != it.start()
                        || after_paren && word
                        || prev.tok(k::STRING).is_some()
                            && (it.tok(k::STRING).is_some() || matches!(it, Item::Func(..)))
                };
                if space {
                    parts.push(doc::concat(std::mem::take(&mut cur)));
                    // A line comment in at-rule parameters stays on the line it was on.
                    let own_line = st.params
                        && !st.group
                        && it.tok(k::LINE_COMMENT).is_some()
                        && it.token().parent().is_some_and(|p| {
                            self.cx
                                .has_line_break(&p, TextRange::new(prev.end(), it.start()))
                        });
                    parts.push(if after_comment || own_line {
                        doc::hardline()
                    } else if grid {
                        let range = TextRange::new(prev.end(), it.start());
                        let parent = it.token().parent();
                        if parent.is_some_and(|p| self.cx.has_line_break(&p, range)) {
                            broke = true;
                            doc::hardline()
                        } else {
                            doc::lit(" ")
                        }
                    } else if st.flat || st.media || st.ctrl && glued(prev, it) || has_config {
                        doc::lit(" ")
                    } else {
                        doc::line()
                    });
                }
            }
            // The name of a media feature or `:--x` in a parenthesis is lowercase.
            let lower = st.params
                && st.group
                && matches!(it, Item::Tok(t) if t.kind() == k::IDENT && !t.text().starts_with("--"))
                && items.get(i + 1).is_some_and(|n| n.tok(k::COLON).is_some());
            cur.push(match it {
                // The line after a colon breaks only when what follows does not fit after it.
                _ if colon(it) && (st.flat || st.media) => doc::lit(": "),
                _ if colon(it) => {
                    let id = doc::new_group_id();
                    colon_at.get_or_insert((cur.len(), id));
                    doc::group_with_id(id, doc::concat(vec![doc::lit(":"), doc::line()]))
                }
                Item::Tok(t) if lower => doc::text(t.text().to_ascii_lowercase()),
                Item::Tok(t) if split_plus(i) => {
                    let n = match t.kind() {
                        k::NUMBER => text::number(t.text()),
                        k::PERCENTAGE => text::percentage(t.text()),
                        _ => text::dimension(t.text()),
                    };
                    doc::text(format!("+ {}", n.trim_start_matches('+')))
                }
                // A map that is a key stays as written.
                Item::Grp(_) if items.get(i + 1).is_some_and(colon) => {
                    self.item(it, St { key: true, ..st })
                }
                Item::Grp(_)
                    if items
                        .get(i.wrapping_sub(1))
                        .is_some_and(|p| matches!(p, Item::Tok(t) if t.text() == "with")) =>
                {
                    self.item(it, St { config: true, ..st })
                }
                _ => self.item(it, st),
            });
        }
        // A `key: value` entry whose value does not fit goes on the next line, indented.
        if let (true, Some((at, id))) = (parts.is_empty(), colon_at) {
            let tail = cur.split_off(at + 1);
            cur[at] = doc::group_with_id(
                id,
                doc::concat(vec![doc::lit(":"), doc::indent(doc::line())]),
            );
            let value = doc::indent_if_break(id, doc::concat(tail));
            // A group as key makes the entry three words, which Prettier indents.
            cur.push(if at > 0 && matches!(items[at - 1], Item::Grp(_)) {
                doc::indent(value)
            } else {
                value
            });
        }
        parts.push(doc::concat(cur));
        match parts.len() {
            1 => parts.remove(0),
            _ if st.flat || st.media => doc::concat(parts),
            _ if has_config => doc::concat(parts),
            _ if broke => doc::indent(doc::concat(vec![doc::hardline(), doc::fill(parts)])),
            // Control directives break at every space or at none.
            _ if st.ctrl => doc::group(doc::indent(doc::concat(parts))),
            _ => doc::group(doc::indent(doc::fill(parts))),
        }
    }

    fn item(&self, it: &Item, st: St) -> Doc {
        match it {
            Item::Tok(t) => self.value_token(t),
            Item::Func(name, g) => {
                let lower = name.text().to_ascii_lowercase();
                // A `url()` that holds a call breaks like any function.
                let url = lower == "url" && !g.items.iter().any(|i| matches!(i, Item::Func(..)));
                if lower == "url"
                    && let [inner @ Item::Func(..)] = g.items.as_slice()
                {
                    return doc::concat(vec![
                        self.value_token(name),
                        doc::text(g.open.text()),
                        self.item(inner, st),
                        doc::text(g.close.text()),
                    ]);
                }
                // `@supports selector(ns|*)`: a selector, not a value, so its colons and bars stay put.
                if lower == "selector" && st.params && g.open.kind() == k::L_PAREN {
                    let raw = raw_text(&g.node);
                    return doc::concat(vec![
                        self.value_token(name),
                        doc::text("("),
                        // (a line comment keeps the line break that ends it)
                        verbatim_text(if raw.contains("//") {
                            &raw[1..raw.len() - 1]
                        } else {
                            raw[1..raw.len() - 1].trim()
                        }),
                        doc::text(")"),
                    ]);
                }
                let st = St {
                    adjuster: COLOR_ADJUSTERS.contains(&lower.as_str()),
                    calc: st.calc || lower.ends_with("calc"),
                    flat: st.flat || url,
                    url: st.url || url,
                    ..st
                };
                doc::concat(vec![
                    self.value_token(name),
                    self.group(g, St { call: true, ..st }),
                ])
            }
            Item::Grp(g) => self.group(g, st),
        }
    }

    fn group(&self, g: &Grp, st: St) -> Doc {
        match g.open.kind() {
            k::L_PAREN | k::L_BRACKET => {
                if g.items.is_empty() {
                    return doc::text(format!("{}{}", g.open.text(), g.close.text()));
                }
                let flat =
                    st.flat || st.params && !st.args && !st.config || g.open.kind() == k::L_BRACKET;
                // A SCSS map (`(key: value, ...)`) of a variable, a function argument or another
                // map breaks one entry per line, with a trailing comma.
                let entries = self.dialect == Dialect::Scss
                    && split_commas(&g.items).0[0]
                        .get(1)
                        .is_some_and(|i| i.tok(k::COLON).is_some());
                let is_map = entries && !st.call;
                let single = matches!(g.items.as_slice(), [_]);
                let force = (is_map || st.map && !single && !st.call)
                    && (st.dollar || if st.map { !st.ops } else { st.fun })
                    || st.config;
                // A trailing comma is dropped; a breaking map gets one back.
                // Comments at the end stay after the comma that breaking adds.
                let at = g
                    .items
                    .iter()
                    .rposition(|i| i.tok(k::LINE_COMMENT).is_none())
                    .map_or(0, |p| p + 1);
                let (head, tail) = g.items.split_at(at);
                let body = match head.split_last() {
                    // (in CSS an empty last argument is one: `var(--a,)` has an empty fallback)
                    Some((last, rest))
                        if last.tok(k::COMMA).is_some() && self.dialect != Dialect::Css =>
                    {
                        rest
                    }
                    _ => head,
                };
                // In the arguments of `@include`, a comment after a comma has a line of its own.
                let own = !flat && st.args && body.len() != head.len();
                let comments = doc::concat(
                    tail.iter()
                        .flat_map(|c| {
                            [
                                if own {
                                    doc::concat(vec![doc::hardline(), self.item(c, st)])
                                } else {
                                    doc::line_suffix(doc::concat(vec![
                                        doc::lit(" "),
                                        self.item(c, st),
                                    ]))
                                },
                                doc::break_parent(),
                            ]
                        })
                        .collect(),
                );
                let inner = self.list(
                    body,
                    St {
                        flat,
                        top: false,
                        group: true,
                        map: entries,
                        fun: st.call,
                        call: false,
                        config: false,
                        key: false,
                        ..st
                    },
                );
                let (open, close) = (doc::text(g.open.text()), doc::text(g.close.text()));
                // Block comments after the last comma are the last entry: no comma follows them.
                let comments_last = head.last().is_some_and(|i| i.tok(k::COMMENT).is_some())
                    && head.iter().any(|i| i.tok(k::COMMA).is_some());
                // Only comments: they stand on their own lines.
                if head.is_empty() && !flat {
                    let lines: Vec<Doc> = g.items.iter().map(|c| self.item(c, st)).collect();
                    return doc::concat(vec![
                        open,
                        doc::indent(doc::concat(vec![
                            doc::hardline(),
                            doc::join(&doc::hardline(), lines),
                        ])),
                        doc::hardline(),
                        close,
                    ]);
                }
                if flat {
                    doc::concat(vec![open, inner, comments, close])
                } else {
                    let comma = if own && !tail.is_empty() {
                        doc::lit(",")
                    } else if force && !st.config && !comments_last {
                        doc::if_break(doc::lit(","), Doc::Nil)
                    } else {
                        Doc::Nil
                    };
                    let (inside, after) = if own && !tail.is_empty() {
                        (vec![comma, comments], Doc::Nil)
                    } else {
                        (Vec::new(), doc::concat(vec![comma, comments]))
                    };
                    doc::group(doc::concat(vec![
                        open,
                        doc::indent(doc::concat([vec![doc::softline(), inner], inside].concat())),
                        after,
                        doc::softline(),
                        close,
                        if force && !st.key {
                            doc::break_parent()
                        } else {
                            Doc::Nil
                        },
                    ]))
                }
            }
            // Interpolation: its content is a value.
            k::INTERP_OPEN => doc::concat(vec![
                doc::text(g.open.text()),
                self.list(
                    &g.items,
                    St {
                        flat: true,
                        top: false,
                        group: true,
                        ..st
                    },
                ),
                doc::text(g.close.text()),
            ]),
            // Braces: as written, but for the blanks inside them and after a colon.
            _ => {
                let raw = raw_text(&g.node);
                if raw.contains('\n') {
                    verbatim_text(&raw)
                } else {
                    doc::text(self.braces(g))
                }
            }
        }
    }

    fn braces(&self, g: &Grp) -> String {
        let mut out = String::from(g.open.text());
        let mut prev: Option<&Item> = None;
        for it in &g.items {
            let colon = it.tok(k::COLON).is_some();
            if let Some(p) = prev
                && (p.tok(k::COLON).is_some() || p.end() != it.start() && !colon)
            {
                out.push(' ');
            }
            match it {
                Item::Grp(g) if g.open.kind() == k::L_BRACE => out.push_str(&self.braces(g)),
                _ => out.push_str(&self.plain(std::slice::from_ref(it))),
            }
            prev = Some(it);
        }
        out.push_str(g.close.text());
        out
    }

    pub fn value_token(&self, t: &SyntaxToken) -> Doc {
        let s = t.text();
        if text::attached_to_word(t) {
            return doc::text(s);
        }
        doc::text(match t.kind() {
            k::NUMBER => text::number(s),
            k::PERCENTAGE => text::percentage(s),
            k::DIMENSION => text::dimension(s),
            k::HASH => text::hash(s),
            k::STRING => text::string(s, self.single),
            k::URL => text::url(s),
            k::IDENT => text::keyword(s),
            k::LINE_COMMENT => return doc::concat(vec![doc::text(s), doc::break_parent()]),
            _ => s.to_string(),
        })
    }
}
