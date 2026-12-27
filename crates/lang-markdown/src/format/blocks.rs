//! Block rendering: the blocks of a container, lists, fences.
//!
//! concept: new markdown-block-layout
//! what: Blocks of a container rendered to lines: lists, fences, headings.
//! tools: Prettier markdown

use super::*;
use core_syntax::SyntaxNodeExt;

impl Render<'_> {
    pub(super) fn blocks(&self, parent: &SyntaxNode, tight: bool) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let (mut ignore, mut nth, mut prev_list) = (false, 0, None::<bool>);
        // The block after a list kept as written is kept too: a list's new marker could be the
        // other's, an indented block could join the list once unindented.
        let mut prev_kept = false;
        let mut prev: Option<SyntaxElement> = None;
        let chain = if parent.kind() == k::BLOCK_QUOTE || parent.kind() == k::LIST_ITEM {
            self.cs().chain_in(parent)
        } else {
            self.cs().chain(parent)
        };
        let top = parent.kind() == k::DOCUMENT;
        for e in Self::block_elems(parent) {
            let ordered = match &e {
                SyntaxElement::Node(n) if n.kind() == k::LIST => Some(self.ordered(n)),
                _ => None,
            };
            let after_list = ordered.is_some() && ordered == prev_list;
            nth = if after_list { nth + 1 } else { 0 };
            let after_kept_list = prev_list.is_some() && prev_kept;
            prev_list = ordered;
            let kept = ignore || self.keep(&e, top) || after_kept_list;
            prev_kept = kept;
            let mut lines = if kept {
                self.verbatim(&e)
            } else {
                match &e {
                    SyntaxElement::Node(n) => self.node_block(n, nth),
                    SyntaxElement::Token(t) => self.token_block(t, out.is_empty() && top),
                }
            };
            ignore = matches!(&e, SyntaxElement::Node(n) if n.kind() == k::HTML
                && significant(n).next().is_some_and(|t| t.kind() == k::HTML_COMMENT && is_ignore(t.text())));
            if lines.is_empty() {
                continue;
            }
            let defs = prev.as_ref().is_some_and(|p| {
                core_format::adjacent::stay_together(
                    &self.together,
                    p.kind(),
                    e.kind(),
                    self.blank_between(p, &e, &chain),
                )
            });
            if !out.is_empty() && !tight && !defs {
                out.push(String::new());
            }
            out.append(&mut lines);
            prev = Some(e);
        }
        out
    }

    /// Indented code from the source: its first line has lost its indentation in the token.
    pub(super) fn indented(&self, t: &SyntaxToken) -> Vec<String> {
        let chain = self.cs().chain_of_token(t);
        let from = self.cs().line_start(start(t));
        let text = &self.src[from..end(t)];
        let mut lines = raw_lines_all(text, &chain);
        // A container's marker on the first line (`-     code`) cannot be told from the code.
        lines[0] = strip(&text[..text.find('\n').unwrap_or(text.len())], &chain).to_string();
        while lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.pop();
        }
        lines
    }

    pub(super) fn ordered(&self, list: &SyntaxNode) -> bool {
        significant(list)
            .find(|t| t.kind() == k::LIST_MARKER)
            .is_some_and(|t| t.text().trim().starts_with(|c: char| c.is_ascii_digit()))
    }

    pub(super) fn token_block(&self, t: &SyntaxToken, first: bool) -> Vec<String> {
        let kind = t.kind();
        if kind == k::THEMATIC_BREAK {
            // `---` at the top of a document, or as the first thing in an item, would start front matter or a list.
            let in_item = t.parent().is_some_and(|p| p.kind() == k::LIST_ITEM);
            vec![if first || in_item { "***" } else { "---" }.into()]
        } else if kind == k::INDENTED_CODE {
            self.indented(t)
        } else if kind == k::HTML_BLOCK || kind == k::HTML_COMMENT {
            // The text of an HTML block ends where its last line does.
            let mut lines = raw_lines(t.text(), &self.cs().chain_of_token(t));
            if let Some(l) = lines.last_mut() {
                *l = l.trim_end().to_string();
            }
            lines
        } else if kind == k::LINK_DEF && !t.text().trim().contains('\n') {
            // Blanks between the parts collapse; a title keeps its text.
            let text = t.text().trim();
            let at = text
                .char_indices()
                .zip(text.chars().skip(1))
                .find(|((i, c), n)| *i > 0 && c.is_whitespace() && matches!(n, '"' | '\'' | '('))
                .map_or(text.len(), |((i, _), _)| i + 1);
            let (head, title) = text.split_at(at);
            let parts: Vec<&str> = head.split_whitespace().collect();
            vec![
                format!("{} {title}", parts.join(" "))
                    .trim_end()
                    .to_string(),
            ]
        } else {
            raw_lines(t.text(), &self.cs().chain_of_token(t))
        }
    }

    pub(super) fn node_block(&self, n: &SyntaxNode, nth: usize) -> Vec<String> {
        let kind = n.kind();
        if kind == k::HTML {
            significant(n)
                .next()
                .map_or(Vec::new(), |t| self.token_block(&t, false))
        } else if kind == k::INLINE {
            self.inline_lines(n)
        } else if kind == k::HEADING {
            let level = heading_level(self.src, n);
            let text = n
                .child(k::INLINE)
                .map(|i| self.inline_lines(&i).join(" "))
                .unwrap_or_default();
            let text = without_closing(&text).to_string();
            vec![
                format!("{} {text}", "#".repeat(level))
                    .trim_end()
                    .to_string(),
            ]
        } else if kind == k::BLOCK_QUOTE {
            let lines = self.blocks(n, false);
            if lines.is_empty() {
                return vec![">".into()];
            }
            lines
                .into_iter()
                .map(|l| {
                    if l.is_empty() {
                        ">".into()
                    } else {
                        format!("> {l}")
                    }
                })
                .collect()
        } else if kind == k::LIST {
            self.list(n, nth)
        } else if kind == k::FENCED_CODE {
            self.fenced(n)
        } else if kind == k::TABLE {
            self.table(n)
        } else {
            Vec::new()
        }
    }

    /// Is there a blank line between the end of `a` and the start of `b`?
    pub(super) fn blank_between(
        &self,
        a: &SyntaxElement,
        b: &SyntaxElement,
        chain: &[Cont],
    ) -> bool {
        let (_, Some(last)) = elem_ends(a) else {
            return false;
        };
        let (Some(first), _) = elem_ends(b) else {
            return false;
        };
        let from = start(&last) + last.text().trim_end().len();
        let gap = &self.src[from.min(start(&first))..start(&first)];
        let parts: Vec<&str> = gap.split('\n').collect();
        parts.len() > 2
            && parts[1..parts.len() - 1]
                .iter()
                .any(|l| strip(l, chain).trim().is_empty())
    }

    /// A blank line between the blocks of the item: they are separated by one in the output.
    pub(super) fn item_spread(&self, item: &SyntaxNode) -> bool {
        let inside = self.cs().chain_in(item);
        let kids = Self::block_elems(item);
        kids.windows(2)
            .any(|w| self.blank_between(&w[0], &w[1], &inside))
    }

    /// A blank line after the item, or inside it: the next item is separated by one.
    pub(super) fn item_loose(&self, items: &[SyntaxNode], i: usize) -> bool {
        self.item_spread(&items[i])
            || items.get(i + 1).is_some_and(|n| {
                let (a, b) = (
                    SyntaxElement::Node(items[i].clone()),
                    SyntaxElement::Node(n.clone()),
                );
                self.blank_between(&a, &b, &self.cs().chain(&items[i]))
            })
    }

    pub(super) fn list(&self, list: &SyntaxNode, nth: usize) -> Vec<String> {
        let items: Vec<SyntaxNode> = list.children().collect();
        let ordered = self.ordered(list);
        let number = |i: usize| -> String {
            let num = |n: &SyntaxNode| {
                significant(n)
                    .find(|t| t.kind() == k::LIST_MARKER)
                    .and_then(|t| {
                        t.text()
                            .trim()
                            .trim_end_matches(['.', ')'])
                            .parse::<u64>()
                            .ok()
                    })
            };
            let first = num(&items[0]).unwrap_or(1);
            // `0. 0. 0.` and `1. 1. 1.` keep their number.
            let step = match items.get(1).and_then(num) {
                Some(second) if second == first && first <= 1 => 0,
                _ => 1,
            };
            // A marker has at most 9 digits: past that the numbers stay the first.
            let step = if first + step * items.len() as u64 > 999_999_999 {
                0
            } else {
                step
            };
            format!(
                "{}{}",
                first + step * i as u64,
                if nth.is_multiple_of(2) { "." } else { ")" }
            )
        };
        let starts_with_break = items.iter().any(|item| {
            significant(item)
                .find(|t| !matches!(t.kind(), k::LIST_MARKER | k::TASK_MARKER))
                .is_some_and(|t| t.kind() == k::THEMATIC_BREAK)
        });
        let mut out: Vec<String> = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let loose = self.item_spread(item);
            let raw = if ordered {
                format!("{} ", number(i))
            } else if nth.is_multiple_of(2) {
                "- ".into()
            } else if starts_with_break {
                // `* ***` is one thematic break, not an item holding one.
                "+ ".into()
            } else {
                "* ".into()
            };
            let pad = self.tab.saturating_sub(raw.len()).min(3);
            let mut marker = format!("{raw}{}", " ".repeat(pad));
            if let Some(t) = significant(item)
                .take(2)
                .find(|t| t.kind() == k::TASK_MARKER)
            {
                marker.push_str(if t.text().contains(['x', 'X']) {
                    "[x] "
                } else {
                    "[ ] "
                });
            }
            let body = self.blocks(item, !loose);
            if i > 0 && self.item_loose(&items, i - 1) {
                out.push(String::new());
            }
            let indent = " ".repeat(raw.len() + pad);
            if body.is_empty() {
                out.push(marker.trim_end().to_string());
            }
            for (j, l) in body.iter().enumerate() {
                out.push(match (j, l.is_empty()) {
                    (0, _) => format!("{marker}{l}"),
                    (_, true) => String::new(),
                    _ => format!("{indent}{l}"),
                });
            }
        }
        out
    }

    /// The content lines of a fenced block without the indentation of its containers and fence:
    /// the line's range in the source and its text.
    pub(super) fn fence_content(&self, n: &SyntaxNode) -> Vec<(usize, usize, &str)> {
        (self.cs().fence_lines(n, k::FENCE).0.into_iter())
            .map(|(start, prefix, end)| (start, end, &self.src[start + prefix..end]))
            .collect()
    }

    pub(super) fn fenced(&self, n: &SyntaxNode) -> Vec<String> {
        let info = n
            .token(k::INFO)
            .map(|t| t.text().trim().to_string())
            .unwrap_or_default();
        let lines: Vec<String> = (self.fence_content(n).into_iter())
            .map(|(_, _, line)| line.to_string())
            .collect();
        let tilde = info.contains('`');
        let ch = if tilde { '~' } else { '`' };
        let longest = lines
            .iter()
            .map(|l| {
                let t = l.trim_start();
                t.chars().take_while(|c| *c == ch).count()
            })
            .max()
            .unwrap_or(0);
        let fence = ch.to_string().repeat((longest + 1).max(3));
        let mut out = vec![format!("{fence}{info}")];
        out.extend(lines);
        out.push(fence);
        out
    }
}
