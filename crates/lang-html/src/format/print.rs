//! Prettier's printer-html: elements, tags with borrowed markers, children with the whitespace
//! model, text as a fill of words, attributes.
//!
//! concept: new markup-layout, text-fill
//! what: markup-layout: Elements, tags, attributes and children laid out by the whitespace model.
//! tools: markup-layout: Prettier printer-html

use super::model::{Dialect, N, T, Tree, is_ws, pre_like};
use core_format::EmbedMode;
use core_format::context::{comment_text, verbatim_text};
use core_format::doc::{self, Doc, GroupId};
use core_format::embed as embed_text;
use core_format::requote::{Entities, requote};
use core_format::shapes;
use core_syntax::template_actions::GO as ACTIONS;

mod angular;
mod embed;
mod microsyntax;

/// Formats code of another language: language, mode, code, width, single quotes (see
/// `core_format::Embedder`); `None` when embedded formatting is off.
pub type Embed<'a> = &'a dyn Fn(&str, EmbedMode, &str, usize, bool) -> Option<String>;

/// `dialect: template-open`: a template block may end an element elsewhere, so an end tag the
/// source lacks is not written: `All` in a file that has actions, `AtEof` (the element runs to the
/// end of the file, a template includes it in another) in one that has none. `No`: every
/// omitted end tag is written.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeepEnds {
    No,
    AtEof,
    All,
}

pub struct Opts<'a> {
    pub grammar: &'a core_syntax::Grammar,
    pub dialect: Dialect,
    /// Vue and Svelte: the content of `<script>` and `<style>` is indented.
    pub indent_blocks: bool,
    pub embed: Option<Embed<'a>>,
    pub width: usize,
    pub tab: usize,
    pub bracket_same_line: bool,
    /// The attribute limit, slash gap and void style of start tags.
    pub tags: core_format::tag_layout::TagLayout,
    /// `{{ }}` actions are kept as written (`dialect: template`).
    pub template_actions: bool,
    /// Which omitted end tags stay omitted.
    pub keep_ends: KeepEnds,
    /// The mode of embedded expressions: `Expression`, or `ExpressionIndented` (`indent_expression_operands`).
    pub expression_mode: EmbedMode,
    pub content_lines: core_format::content_lines::ContentLines,
    pub indent_comment_lines: bool,
}

pub struct P<'a> {
    pub t: &'a Tree<'a>,
    pub o: Opts<'a>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Bl {
    Empty,
    Soft,
    Line,
    Hard,
}

impl Bl {
    fn doc(self) -> Doc {
        match self {
            Bl::Empty => doc::nil(),
            Bl::Soft => doc::softline(),
            Bl::Line => doc::line(),
            Bl::Hard => doc::hardline(),
        }
    }
}

fn s(x: impl Into<String>) -> Doc {
    doc::text(x)
}

/// The quote of a template literal in embedded script.
const TEMPLATE: char = '`';

fn trim_preserve_indentation(v: &str) -> &str {
    embed_text::trim_blank_lines(v, is_ws)
}

fn dedent(v: &str) -> String {
    embed_text::dedent(v, TEMPLATE)
}

/// The entities of the quotes in a value.
const QUOTES: Entities = Entities {
    single: "&apos;",
    double: "&quot;",
};

fn unescape_quotes(v: &str) -> String {
    QUOTES.plain(v)
}

impl P<'_> {
    fn n(&self, id: usize) -> &N<'_> {
        &self.t.n[id]
    }

    fn text_like(&self, id: usize) -> bool {
        matches!(self.n(id).t, T::Text | T::Comment)
    }

    /// A template action, which is written as it stands: no marker of it moves to a neighbor.
    fn kept_action(&self, id: usize) -> bool {
        self.o.template_actions && self.n(id).t == T::Interp
    }

    /// Does the last descendant of `id` count as text? (An interpolation's content does.)
    fn ends_in_text(&self, id: usize) -> bool {
        let last = self.last_descendant(id);
        self.text_like(last)
            || matches!(
                self.n(last).t,
                T::Interp | T::Mustache | T::Icu | T::IcuCase
            )
    }

    fn last_descendant(&self, id: usize) -> usize {
        match self.n(id).kids.last() {
            Some(&c) => self.last_descendant(c),
            None => id,
        }
    }

    fn explicit_close(&self, id: usize) -> bool {
        self.n(id).close_start.is_some()
    }

    fn has_ignore(&self, id: usize) -> bool {
        self.n(id).prev.is_some_and(|p| {
            self.n(p).t == T::Comment
                && core_format::ignore::is_marker(self.o.grammar, "ignore", &self.n(p).value)
        })
    }

    fn preserve(&self, id: usize) -> bool {
        pre_like(self.t, id) && self.n(id).kids.iter().any(|&c| self.n(c).t != T::Text)
    }

    // The five ways a tag borrows a marker of its neighbor.
    fn borrow_prev_close_end(&self, id: usize) -> bool {
        let n = self.n(id);
        n.prev.is_some_and(|p| {
            self.n(p).t != T::Doctype && !self.text_like(p) && !self.kept_action(p)
        }) && n.lead_ss
            && !n.lead_sp
    }

    fn borrow_last_child_close_end(&self, id: usize) -> bool {
        let Some(&l) = self.n(id).kids.last() else {
            return false;
        };
        let c = self.n(l);
        c.trail_ss && !c.trail_sp && !self.ends_in_text(l) && !pre_like(self.t, id)
    }

    fn borrow_parent_close_start(&self, id: usize) -> bool {
        let n = self.n(id);
        n.next.is_none() && !n.trail_sp && n.trail_ss && self.ends_in_text(id)
    }

    fn borrow_next_open_start(&self, id: usize) -> bool {
        let n = self.n(id);
        n.next
            .is_some_and(|x| !self.text_like(x) && !self.kept_action(x))
            && self.text_like(id)
            && n.trail_ss
            && !n.trail_sp
    }

    fn borrow_parent_open_end(&self, id: usize) -> bool {
        let n = self.n(id);
        n.prev.is_none() && n.lead_ss && !n.lead_sp
    }

    fn should_not_print_closing(&self, id: usize) -> bool {
        let n = self.n(id);
        !n.self_closing
            && !self.explicit_close(id)
            && (self.has_ignore(id)
                || self.preserve(n.parent)
                || (n.t == T::Element
                    && !n.void
                    && match self.o.keep_ends {
                        KeepEnds::No => false,
                        KeepEnds::AtEof => n.end >= self.t.src.trim_end().len(),
                        KeepEnds::All => true,
                    }))
    }

    fn open_start_marker(&self, id: usize) -> String {
        let n = self.n(id);
        match n.t {
            T::Doctype => if n.value.eq_ignore_ascii_case("html") {
                "<!doctype"
            } else {
                "<!DOCTYPE"
            }
            .into(),
            T::Interp => "{{".into(),
            T::Mustache | T::Icu => "{".into(),
            _ => format!("<{}", n.name),
        }
    }

    fn open_end_marker(&self) -> &'static str {
        ">"
    }

    fn close_start_marker(&self, id: usize) -> String {
        if self.should_not_print_closing(id) {
            return String::new();
        }
        format!("</{}", self.n(id).name)
    }

    /// A space stands before the `/>` of the element.
    fn slash_gap(&self, id: usize) -> bool {
        self.o
            .tags
            .slash_gap(self.n(id).self_closing, self.n(id).void)
    }

    /// A void element written without the `/`.
    fn slashless(&self, id: usize) -> bool {
        self.o.tags.slashless(self.n(id).void)
    }

    fn close_end_marker(&self, id: usize) -> &'static str {
        if self.n(id).t == T::Interp {
            "}}"
        } else if matches!(self.n(id).t, T::Mustache | T::Icu) {
            "}"
        } else if self.should_not_print_closing(id) {
            ""
        } else if self.n(id).t == T::Element && self.n(id).self_closing && !self.slashless(id) {
            "/>"
        } else {
            ">"
        }
    }

    fn open_prefix(&self, id: usize) -> String {
        let n = self.n(id);
        if self.borrow_parent_open_end(id) {
            self.open_end_marker().into()
        } else if self.borrow_prev_close_end(id) {
            self.close_end_marker(n.prev.expect("prev")).into()
        } else {
            String::new()
        }
    }

    fn close_suffix(&self, id: usize) -> String {
        let n = self.n(id);
        if self.borrow_parent_close_start(id) {
            self.close_start_marker(n.parent)
        } else if self.borrow_next_open_start(id) {
            self.open_start_marker(n.next.expect("next"))
        } else {
            String::new()
        }
    }

    fn close_prefix(&self, id: usize) -> String {
        if self.borrow_last_child_close_end(id) {
            let l = *self.n(id).kids.last().expect("last child");
            self.close_end_marker(l).into()
        } else {
            String::new()
        }
    }

    fn close_start(&self, id: usize) -> String {
        if self
            .n(id)
            .kids
            .last()
            .is_some_and(|&l| self.borrow_parent_close_start(l))
        {
            String::new()
        } else {
            self.close_prefix(id) + &self.close_start_marker(id)
        }
    }

    fn close_end(&self, id: usize) -> String {
        let n = self.n(id);
        let borrowed = match n.next {
            Some(x) => self.borrow_prev_close_end(x),
            None => self.borrow_last_child_close_end(n.parent),
        };
        if borrowed {
            String::new()
        } else {
            self.close_end_marker(id).to_string() + &self.close_suffix(id)
        }
    }

    fn closing_tag(&self, id: usize) -> Doc {
        let start = if self.n(id).self_closing {
            String::new()
        } else {
            self.close_start(id)
        };
        s(start + &self.close_end(id))
    }

    fn open_start(&self, id: usize) -> String {
        if self
            .n(id)
            .prev
            .is_some_and(|p| self.borrow_next_open_start(p))
        {
            String::new()
        } else {
            self.open_prefix(id) + &self.open_start_marker(id)
        }
    }

    fn open_end(&self, id: usize) -> &'static str {
        if self
            .n(id)
            .kids
            .first()
            .is_some_and(|&f| self.borrow_parent_open_end(f))
        {
            ""
        } else {
            self.open_end_marker()
        }
    }

    // Line breaks between and inside nodes.
    fn line_of_end(&self, id: usize) -> usize {
        self.t.line(self.n(id).end)
    }

    fn has_leading_lb(&self, id: usize) -> bool {
        let n = self.n(id);
        n.lead_sp
            && match n.prev {
                Some(p) => self.line_of_end(p) < self.t.line(n.start),
                None => {
                    let p = self.n(n.parent);
                    p.t == T::Root || self.t.line(p.tag_end) < self.t.line(n.start)
                }
            }
    }

    fn has_trailing_lb(&self, id: usize) -> bool {
        let n = self.n(id);
        n.trail_sp
            && match n.next {
                Some(x) => self.t.line(self.n(x).start) > self.line_of_end(id),
                None => {
                    let p = self.n(n.parent);
                    p.t == T::Root
                        || p.close_start
                            .is_some_and(|c| self.t.line(c) > self.line_of_end(id))
                }
            }
    }

    fn surrounding_lb(&self, id: usize) -> bool {
        self.has_leading_lb(id) && self.has_trailing_lb(id)
    }

    fn prefer_hard_trailing(&self, id: usize) -> bool {
        self.surrounding_lb(id)
            || (self.n(id).t == T::Comment && self.n(id).trail_sp)
            || (self.n(id).t == T::Element && self.n(id).name == "br")
    }

    fn prefer_hard_leading(&self, id: usize) -> bool {
        self.surrounding_lb(id)
            || (self.n(id).t == T::Comment && self.n(id).lead_sp)
            || self
                .n(id)
                .prev
                .is_some_and(|p| self.prefer_hard_trailing(p))
    }

    fn force_next_empty_line(&self, id: usize) -> bool {
        self.n(id).next.is_some_and(|x| {
            self.n(id).t == T::Front || self.line_of_end(id) + 1 < self.t.line(self.n(x).start)
        })
    }

    fn force_break_children(&self, id: usize) -> bool {
        let n = self.n(id);
        n.t == T::Element
            && !n.kids.is_empty()
            && (matches!(n.name.as_ref(), "html" | "head" | "ul" | "ol" | "select")
                || (n.display.starts_with("table") && n.display != "table-cell"))
    }

    fn force_break_content(&self, id: usize) -> bool {
        let n = self.n(id);
        if self.force_break_children(id) {
            return true;
        }
        if n.t == T::Element
            && !n.kids.is_empty()
            && (matches!(n.name.as_ref(), "body" | "script" | "style")
                || n.kids
                    .iter()
                    .any(|&c| self.n(c).kids.iter().any(|&g| self.n(g).t != T::Text)))
        {
            return true;
        }
        match (n.kids.first(), n.kids.last()) {
            (Some(&f), Some(&l)) if f == l => {
                self.n(f).t != T::Text
                    && self.has_leading_lb(f)
                    && (!self.n(l).trail_ss || self.has_trailing_lb(l))
            }
            _ => false,
        }
    }

    fn between(&self, prev: usize, next: usize) -> Bl {
        let (p, n) = (self.n(prev), self.n(next));
        if self.text_like(prev) && self.text_like(next) {
            return if p.trail_ss {
                if p.trail_sp {
                    if self.prefer_hard_leading(next) {
                        Bl::Hard
                    } else {
                        Bl::Line
                    }
                } else {
                    Bl::Empty
                }
            } else if self.prefer_hard_leading(next) {
                Bl::Hard
            } else {
                Bl::Soft
            };
        }
        if (self.borrow_next_open_start(prev)
            && (self.has_ignore(next)
                || !n.kids.is_empty()
                || n.self_closing
                || (n.t == T::Element && !n.attrs.is_empty())))
            || (p.t == T::Element && p.self_closing && self.borrow_prev_close_end(next))
        {
            return Bl::Empty;
        }
        let deep_borrow = self.borrow_prev_close_end(next)
            && p.kids.last().is_some_and(|&l| {
                self.borrow_parent_close_start(l)
                    // (an interpolation holds one text, which borrows the same marker)
                    && (self.n(l).t == T::Interp
                        || self
                            .n(l)
                            .kids
                            .last()
                            .is_some_and(|&ll| self.borrow_parent_close_start(ll)))
            });
        if !n.lead_ss || self.prefer_hard_leading(next) || deep_borrow {
            Bl::Hard
        } else if n.lead_sp {
            Bl::Line
        } else {
            Bl::Soft
        }
    }

    /// The node as in the source, but for the markers its neighbors borrow.
    fn as_written(&self, id: usize) -> Doc {
        let n = self.n(id);
        let start = n.start
            + if n.prev.is_some_and(|p| self.borrow_next_open_start(p)) {
                self.open_start_marker(id).len()
            } else {
                0
            };
        let end = n.end
            - if n.next.is_some_and(|x| self.borrow_prev_close_end(x)) {
                self.close_end_marker(id).len()
            } else {
                0
            };
        doc::concat(vec![
            s(self.open_prefix(id)),
            verbatim_text(&self.t.src[start..end.max(start)]),
            s(self.close_suffix(id)),
        ])
    }

    // Nodes.
    fn print_child(&self, id: usize) -> Doc {
        if self.has_ignore(id) {
            return self.as_written(id);
        }
        if self.custom_block(id) {
            return self
                .custom_block_formatted(id)
                .unwrap_or_else(|| self.as_written(id));
        }
        match self.n(id).t {
            T::Element => self.element(id),
            T::Text => self.text(id),
            T::Comment => doc::concat(vec![
                s(self.open_prefix(id)),
                comment_text(
                    &self.t.src[self.n(id).start..self.n(id).end],
                    self.o.indent_comment_lines && !self.n(self.n(id).parent).indent_sens,
                    "-->",
                ),
                s(self.close_suffix(id)),
            ]),
            T::Doctype => {
                let n = self.n(id);
                let mut body = n.value.split_whitespace().collect::<Vec<_>>().join(" ");
                if body.len() >= 4
                    && body[..4].eq_ignore_ascii_case("html")
                    && body[4..]
                        .chars()
                        .next()
                        .is_none_or(|c| !c.is_alphanumeric() && c != '_')
                {
                    body.replace_range(..4, "html");
                }
                doc::concat(vec![
                    doc::group(s(self.open_start(id) + " " + &body)),
                    s(self.close_end(id)),
                ])
            }
            T::Interp => self.interpolation(id),
            T::Front => self.front_matter(id),
            T::Mustache => self.mustache(id),
            T::Block => self.block_doc(id),
            T::NgBlock => self.ng_block_doc(id),
            T::Let => self.ng_let_doc(id),
            T::Icu => self.icu_doc(id),
            T::Branch | T::IcuCase => doc::nil(),
            T::Root => doc::nil(),
        }
    }

    pub fn children(&self, id: usize) -> Doc {
        let kids = &self.n(id).kids;
        if self.force_break_children(id) {
            let mut out = vec![doc::break_parent()];
            for &c in kids {
                if let Some(p) = self.n(c).prev {
                    out.push(doc::hardline());
                    if self.force_next_empty_line(p) {
                        out.push(doc::hardline());
                    }
                }
                out.push(self.print_child(c));
            }
            return doc::concat(out);
        }
        let ids: Vec<GroupId> = kids.iter().map(|_| doc::new_group_id()).collect();
        let mut out = Vec::new();
        for (i, &c) in kids.iter().enumerate() {
            let n = self.n(c);
            if self.text_like(c) {
                if let Some(p) = n.prev
                    && self.text_like(p)
                {
                    let bl = self.between(p, c);
                    if bl != Bl::Empty {
                        if self.force_next_empty_line(p) {
                            out.push(doc::concat(vec![
                                doc::hardline(),
                                doc::hardline(),
                                self.print_child(c),
                            ]));
                        } else {
                            out.push(doc::concat(vec![bl.doc(), self.print_child(c)]));
                        }
                        continue;
                    }
                }
                out.push(self.print_child(c));
                continue;
            }
            let (mut prev_parts, mut leading, mut trailing, mut next_parts) =
                (vec![], vec![], vec![], vec![]);
            if let Some(p) = n.prev {
                let bl = self.between(p, c);
                if bl != Bl::Empty {
                    if self.force_next_empty_line(p) {
                        prev_parts.extend([doc::hardline(), doc::hardline()]);
                    } else if bl == Bl::Hard {
                        prev_parts.push(doc::hardline());
                    } else if self.text_like(p) {
                        leading.push(bl.doc());
                    } else {
                        leading.push(doc::if_break_in(ids[i - 1], doc::nil(), doc::softline()));
                    }
                }
            }
            if let Some(x) = n.next {
                let bl = self.between(c, x);
                if bl != Bl::Empty {
                    if self.force_next_empty_line(c) {
                        if self.text_like(x) {
                            next_parts.extend([doc::hardline(), doc::hardline()]);
                        }
                    } else if bl == Bl::Hard {
                        if self.text_like(x) {
                            next_parts.push(doc::hardline());
                        }
                    } else {
                        trailing.push(bl.doc());
                    }
                }
            }
            let mut inner = vec![self.print_child(c)];
            inner.extend(trailing);
            leading.push(doc::group_with_id(ids[i], doc::concat(inner)));
            prev_parts.push(doc::group(doc::concat(leading)));
            prev_parts.extend(next_parts);
            out.push(doc::concat(prev_parts));
        }
        doc::concat(out)
    }

    fn text(&self, id: usize) -> Doc {
        let n = self.n(id);
        let p = self.n(n.parent);
        let (prefix, suffix) = (self.open_prefix(id), self.close_suffix(id));
        if let Some(code) = self.embedded_content(id) {
            return code;
        }
        if p.ws_sens {
            if p.indent_sens {
                return doc::concat(vec![s(prefix), verbatim_text(&n.value), s(suffix)]);
            }
            let body = dedent(trim_preserve_indentation(&n.value));
            // (a script's template literal keeps its lines: they are the string)
            let lines: Vec<Doc> = if p.name == "script" {
                vec![embed_text::lines(&body, TEMPLATE)]
            } else {
                body.split('\n').map(s).collect()
            };
            return doc::concat(vec![
                s(prefix),
                doc::join(&doc::hardline(), lines),
                s(suffix),
            ]);
        }
        shapes::fill::words(&n.value, is_ws, &prefix, &suffix, &[("<![CDATA[", "]]>")])
    }

    fn attribute(&self, id: usize, name: &str, value: &Option<&str>, braced: bool) -> Doc {
        let Some(v) = value else {
            return s(name);
        };
        if braced {
            return self
                .braced_attribute(id, name, v)
                .unwrap_or_else(|| doc::concat(vec![s(format!("{name}=")), verbatim_text(v)]));
        }
        if self.o.dialect == Dialect::Angular
            && let Some(d) = self.angular_attribute(id, name, v)
        {
            return d;
        }
        if let Some(d) = self.embedded_attribute(id, name, v) {
            return d;
        }
        let class = name.eq_ignore_ascii_case("class") && !v.contains("{{") && !v.trim().is_empty();
        let (q, value) = if class {
            let v = v
                .split(is_ws)
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let (q, value) = requote(&[(false, &v)], &QUOTES);
            (q, value.into_owned().into())
        } else if self.o.template_actions && v.contains("{{") {
            requote(&ACTIONS.pieces(v), &QUOTES)
        } else {
            requote(&[(false, v)], &QUOTES)
        };
        doc::concat(vec![
            s(format!("{name}={q}")),
            verbatim_text(&value),
            s(q.to_string()),
        ])
    }

    fn attributes(&self, id: usize) -> Doc {
        let n = self.n(id);
        if n.attrs.is_empty() {
            return s(if self.slash_gap(id) { " " } else { "" });
        }
        let force_not_to_break = n.name == "script"
            && n.attrs.len() == 1
            && n.attrs[0].name.eq_ignore_ascii_case("src")
            && n.kids.is_empty();
        let per_line = self.o.tags.per_line(n.attrs.len());
        let sep = if per_line {
            doc::hardline()
        } else {
            doc::line()
        };
        let printed: Vec<Doc> = n
            .attrs
            .iter()
            .map(|a| self.attribute(id, &a.name, &a.value, a.braced))
            .collect();
        let mut parts = vec![doc::indent(doc::concat(vec![
            if force_not_to_break {
                s(" ")
            } else {
                doc::line()
            },
            doc::join(&sep, printed),
        ]))];
        let slash = self.slash_gap(id);
        if n.kids
            .first()
            .is_some_and(|&f| self.borrow_parent_open_end(f))
            || (n.self_closing && self.borrow_last_child_close_end(n.parent))
            || force_not_to_break
            || self.o.bracket_same_line
        {
            parts.push(s(if slash { " " } else { "" }));
        } else {
            parts.push(if slash { doc::line() } else { doc::softline() });
        }
        doc::concat(parts)
    }

    fn opening_tag(&self, id: usize) -> Doc {
        let tail = if self.n(id).self_closing {
            ""
        } else {
            self.open_end(id)
        };
        doc::concat(vec![s(self.open_start(id)), self.attributes(id), s(tail)])
    }

    /// A root block of a Vue file other than `template`, `script` and `style`.
    fn custom_block(&self, id: usize) -> bool {
        let n = self.n(id);
        self.o.dialect == Dialect::Vue
            && n.t == T::Element
            && n.parent == 0
            && (!matches!(n.name.as_ref(), "template" | "script" | "style")
                || (n.name == "template"
                    && n.attrs
                        .iter()
                        .any(|a| a.name == "lang" && a.value != Some("html"))))
    }

    /// The content of a root `<script>` or `<style>` of a Vue file starts at the margin.
    fn unindented(&self, id: usize) -> bool {
        let n = self.n(id);
        matches!(self.o.dialect, Dialect::Vue | Dialect::Svelte)
            && !self.o.indent_blocks
            && n.parent == 0
            && matches!(n.name.as_ref(), "script" | "style")
    }

    fn depth(&self, id: usize) -> usize {
        let mut d = 0;
        let mut p = self.n(id).parent;
        while p != 0 {
            d += 1;
            p = self.n(p).parent;
        }
        d
    }

    fn element(&self, id: usize) -> Doc {
        let n = self.n(id);
        if self.preserve(id) {
            let mut start = n.tag_end;
            if n.kids
                .first()
                .is_some_and(|&f| self.borrow_parent_open_end(f))
            {
                start -= 1;
            }
            let mut end = n.close_start.unwrap_or(n.end);
            if n.kids
                .last()
                .is_some_and(|&l| self.borrow_parent_close_start(l))
            {
                end += self.close_start_marker(id).len();
            } else if self.borrow_last_child_close_end(id) {
                end -= self.close_end_marker(*n.kids.last().expect("last")).len();
            }
            let end = end.max(start);
            // The text is kept as written, an interpolation in it is formatted.
            let mut parts = vec![doc::group(self.opening_tag(id))];
            let mut at = start;
            for &k in &n.kids {
                let c = self.n(k);
                if c.t == T::Interp
                    && c.start >= at
                    && c.end <= end
                    && let Some(flat) = self.interpolation_text(k)
                {
                    parts.push(verbatim_text(&self.t.src[at..c.start]));
                    parts.push(s(flat));
                    at = c.end;
                }
            }
            parts.push(verbatim_text(&self.t.src[at..end]));
            parts.push(self.closing_tag(id));
            return doc::concat(parts);
        }
        let attrs = doc::new_group_id();
        let elem = |inner: Doc| {
            doc::group(doc::concat(vec![
                doc::group_with_id(attrs, self.opening_tag(id)),
                inner,
                self.closing_tag(id),
            ]))
        };
        let (Some(&first), Some(&last)) = (n.kids.first(), n.kids.last()) else {
            return elem(if n.dangling_sp && n.dangling_ss {
                doc::line()
            } else {
                doc::nil()
            });
        };
        let (f, l) = (self.n(first), self.n(last));
        // `<span>{{ expression }}</span>`: the interpolation hugs the tags unless the attributes break.
        let hug = n.kids.len() == 1
            && matches!(f.t, T::Interp | T::Icu)
            && f.lead_ss
            && !f.lead_sp
            && l.trail_ss
            && !l.trail_sp;
        let free_elements = n.kids.iter().any(|&c| self.n(c).t == T::Element)
            && n.kids
                .iter()
                .all(|&c| !self.n(c).lead_ss && !self.n(c).trail_ss);
        let (hug, force_break) = self.o.content_lines.decide(
            &n.name,
            n.attrs.len(),
            free_elements,
            hug,
            self.force_break_content(id),
        );
        let before = if hug {
            doc::if_break_in(attrs, doc::softline(), doc::nil())
        } else if f.lead_sp && f.lead_ss {
            doc::line()
        } else if f.t == T::Text && n.ws_sens && n.indent_sens {
            doc::if_break(s("\n"), doc::nil())
        } else {
            doc::softline()
        };
        let borrowed = match n.next {
            Some(x) => self.borrow_prev_close_end(x),
            None => self.borrow_last_child_close_end(n.parent),
        };
        let after = if borrowed {
            if l.trail_sp && l.trail_ss {
                s(" ")
            } else {
                doc::nil()
            }
        } else if hug {
            doc::if_break_in(attrs, doc::softline(), doc::nil())
        } else if l.trail_sp && l.trail_ss {
            doc::line()
        } else if (l.t == T::Text && n.ws_sens && n.indent_sens)
            || (l.t == T::Comment && ends_with_indent(&l.value, self.o.tab * self.depth(id)))
        {
            doc::nil()
        } else {
            doc::softline()
        };
        elem(doc::concat(vec![
            if force_break {
                doc::break_parent()
            } else {
                doc::nil()
            },
            if self.unindented(id) {
                doc::concat(vec![before, self.children(id)])
            } else if hug {
                doc::indent_if_break(attrs, doc::concat(vec![before, self.children(id)]))
            } else {
                doc::indent(doc::concat(vec![before, self.children(id)]))
            },
            after,
        ]))
    }
}

/// `\n[\t ]{width}$`
fn ends_with_indent(v: &str, width: usize) -> bool {
    v.rfind('\n').is_some_and(|i| {
        let tail = &v[i + 1..];
        tail.len() == width && tail.chars().all(|c| c == ' ' || c == '\t')
    })
}

pub fn block(t: &Tree<'_>, o: Opts<'_>) -> Doc {
    let p = P { t, o };
    doc::group(p.children(0))
}
