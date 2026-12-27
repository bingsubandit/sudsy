//! Writing a sorted list of import statements back into the source: every statement keeps the
//! comments on the lines above it and after it, the blank lines between statements go (an order
//! may ask for one between groups), and `#if` regions stay as they are behind the sorted
//! statements. A list with another preprocessor directive between its statements is left alone.
//!
//! concept: sorted-imports
//! what: Import statements ordered by group, name and case, with blank lines between groups.
//! tools: isort, google-java-format, ktlint import-ordering, StyleCop SA1210, PHP-CS-Fixer ordered_imports, buf format
//! reads: family:imports, grammar:imports

use super::entry::{self, Entry, item, starts_run};
use super::order::{Order, compare};
use crate::tree::{code_start, entry_range};
use core_syntax::{Grammar, SyntaxNode, TextRange};

/// How one list is written: `#if` regions stay verbatim behind the sorted statements.
struct Plan {
    /// From the first statement (or `#if` region) to the end of the last.
    span: TextRange,
    /// Per entry: inside an `#if` region.
    in_region: Vec<bool>,
    /// Where the lead (comments above) of each entry starts, after any region before it.
    lead_from: Vec<usize>,
    /// The regions, `#if` line start to `#endif` line end, in source order.
    regions: Vec<(usize, usize)>,
    /// Where the documentation lines directly above the first statement start (its code start
    /// when it has none).
    doc_start: usize,
}

#[derive(Default)]
struct Scan {
    depth: usize,
    start: usize,
    consumed: usize,
    regions: Vec<(usize, usize)>,
}

/// Walks the lines of `source[from..to]`, counting `#if` nesting. `None` for another directive
/// (not in front of the first statement, `first`) or an `#endif` without `#if`.
fn scan(source: &str, from: usize, to: usize, state: &mut Scan, first: bool) -> Option<()> {
    let mut at = from;
    for line in source[from..to].split_inclusive('\n') {
        let t = line.trim_start();
        if t.starts_with("#if") {
            if state.depth == 0 {
                state.start = if first { at } else { from.max(state.consumed) };
            }
            state.depth += 1;
        } else if t.starts_with("#endif") {
            state.depth = state.depth.checked_sub(1)?;
            if state.depth == 0 {
                state.consumed = at + line.trim_end().len();
                state.regions.push((state.start, state.consumed));
            }
        } else if t.starts_with('#') && !t.starts_with("#el") && !first {
            return None;
        }
        at += line.len();
    }
    Some(())
}

/// Splits the list at its `#if` regions. `None` for any other directive or an unbalanced `#if`.
fn plan(entries: &[Entry], source: &str, g: &Grammar, order: &Order) -> Option<Plan> {
    let first = entries.first()?;
    let last = entries.last()?;
    let mut span = TextRange::new(code_start(&first.node, g), entry_range(&last.node, g).end());
    let mut st = Scan::default();
    let (mut in_region, mut lead_from) = (Vec::new(), Vec::new());
    let mut span_start = usize::from(span.start());
    let mut prev_end = 0;
    for (i, e) in entries.iter().enumerate() {
        let from = if i == 0 {
            usize::from(e.node.text_range().start())
        } else {
            prev_end
        }
        .max(st.consumed);
        scan(
            source,
            from,
            usize::from(code_start(&e.node, g)),
            &mut st,
            i == 0,
        )?;
        if i == 0 && st.depth > 0 {
            span_start = st.start;
        }
        lead_from.push(st.consumed.max(from));
        in_region.push(st.depth > 0);
        prev_end = usize::from(entry_range(&e.node, g).end());
    }
    let mut end = usize::from(span.end());
    if st.depth > 0 {
        let to = end + source[end..].find("#endif")? + 6;
        scan(source, end, to, &mut st, false)?;
        end = st.consumed.max(to);
    }
    // A region in front of the first statement (`#if DEBUG` / `#define`) is no part of the list.
    let first_code = usize::from(code_start(&first.node, g));
    st.regions.retain(|&(_, to)| to > first_code);
    let doc_start = doc_start(source, first_code, order);
    if span_start == usize::from(code_start(&first.node, g)) {
        span_start = doc_start;
    }
    span = TextRange::new(span_start.try_into().ok()?, end.try_into().ok()?);
    (st.depth == 0).then_some(Plan {
        doc_start,
        span,
        in_region,
        lead_from,
        regions: st.regions,
    })
}

/// The start of the lines directly above `code` (no blank line between) that begin with one of
/// the documentation prefixes of `order`: they belong to the statement, not to the list.
fn doc_start(source: &str, code: usize, order: &Order) -> usize {
    let mut at = code;
    while let Some(prev_end) = source[..at]
        .rfind('\n')
        .filter(|&n| source[n + 1..at].trim().is_empty())
    {
        let line_start = source[..prev_end].rfind('\n').map_or(0, |n| n + 1);
        let line = source[line_start..prev_end].trim_start();
        if !order
            .doc_prefixes
            .iter()
            .any(|p| line.starts_with(p.as_str()))
        {
            break;
        }
        at = line_start + (source[line_start..prev_end].len() - line.len());
    }
    at
}

/// The comment lines of `source[from..to]`, each on a line of its own.
fn lead_text(source: &str, from: usize, to: usize, newline: &str) -> String {
    source[from..to]
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let t = l.trim_start();
            let l = if t.starts_with("//") || t.starts_with("/*") {
                t
            } else {
                l
            };
            format!("{}{newline}", l.trim_end())
        })
        .collect()
}

fn written(entries: &[Entry], plan: &Plan, source: &str, g: &Grammar, order: &Order) -> String {
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let bodies: Vec<TextRange> = entries.iter().map(|e| entry_range(&e.node, g)).collect();
    // The comment lines above each statement; those above the first stay in front of the list unless they are documentation.
    let leads: Vec<String> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let to = usize::from(code_start(&e.node, g));
            let from = if i == 0 {
                plan.doc_start
            } else {
                plan.lead_from[i]
            };
            lead_text(source, from, to, newline)
        })
        .collect();
    let main: Vec<usize> = order
        .sorted_unique(entries)
        .into_iter()
        .filter(|&i| !plan.in_region[i])
        .collect();
    let mut out = String::new();
    for (n, &i) in main.iter().enumerate() {
        if n > 0 {
            out.push_str(newline);
            if order.blank_between(&entries[main[n - 1]], &entries[i]) {
                out.push_str(newline);
            }
        }
        out.push_str(&leads[i]);
        if !order.list_kinds.is_empty() {
            out.push_str(&with_sorted_lists(
                &entries[i].node,
                bodies[i],
                source,
                g,
                order,
            ));
        } else {
            out.push_str(&source[bodies[i]]);
        }
    }
    for &(from, to) in &plan.regions {
        if !out.is_empty() {
            out.push_str(newline);
        }
        out.push_str(source[from..to].trim_start_matches(['\r', '\n']));
    }
    out
}

/// The text of an import list (a node tagged `import-list`) with its items in order; a list with a
/// comment stays.
fn sorted_list(list: &SyntaxNode, source: &str, g: &Grammar, order: &Order) -> String {
    let text = |e: &core_syntax::SyntaxElement| -> String {
        match e {
            core_syntax::SyntaxElement::Node(n) => sorted_node(n, source, g, order),
            core_syntax::SyntaxElement::Token(t) => t.text().to_string(),
        }
    };
    let mut items: Vec<String> = vec![String::new()];
    let (mut open, mut close) = (String::new(), String::new());
    let all: Vec<_> = list.children_with_tokens().collect();
    for (i, e) in all.iter().enumerate() {
        match e {
            core_syntax::SyntaxElement::Token(t) if i == 0 => open = t.text().to_string(),
            core_syntax::SyntaxElement::Token(t) if i + 1 == all.len() => {
                close = t.text().to_string();
            }
            core_syntax::SyntaxElement::Token(t) if t.text() == "," => items.push(String::new()),
            _ => {
                if let Some(cur) = items.last_mut() {
                    cur.push_str(&text(e));
                }
            }
        }
    }
    let mut items: Vec<String> = items
        .into_iter()
        .map(|i| i.trim().to_string())
        .filter(|i| !i.is_empty())
        .collect();
    let marks = g
        .comments
        .line
        .iter()
        .chain(g.comments.block.iter().map(|b| &b.0));
    if marks
        .into_iter()
        .any(|m| items.iter().any(|i| i.contains(m.as_str())))
    {
        return source[list.text_range()].to_string();
    }
    items.sort_by(|a, b| compare(a, b, order.compare));
    format!("{open}{}{close}", items.join(", "))
}

fn is_list(order: &Order, g: &Grammar, kind: core_syntax::SyntaxKind) -> bool {
    order
        .list_kinds
        .iter()
        .any(|k| g.kind_by_name(k) == Some(kind))
}

fn sorted_node(node: &SyntaxNode, source: &str, g: &Grammar, order: &Order) -> String {
    if is_list(order, g, node.kind()) {
        return sorted_list(node, source, g, order);
    }
    node.children_with_tokens()
        .map(|e| match e {
            core_syntax::SyntaxElement::Node(n) => sorted_node(&n, source, g, order),
            core_syntax::SyntaxElement::Token(t) => t.text().to_string(),
        })
        .collect()
}

/// The text of `range` of the statement with every import list in order.
fn with_sorted_lists(
    node: &SyntaxNode,
    range: TextRange,
    source: &str,
    g: &Grammar,
    order: &Order,
) -> String {
    let mut out = String::new();
    let mut at = usize::from(range.start());
    let mut walk = node.preorder();
    while let Some(event) = walk.next() {
        let core_syntax::WalkEvent::Enter(n) = event else {
            continue;
        };
        if !is_list(order, g, n.kind()) {
            continue;
        }
        walk.skip_subtree();
        let r = n.text_range();
        let (from, to) = (usize::from(r.start()), usize::from(r.end()));
        if from < at || to > usize::from(range.end()) {
            continue;
        }
        out.push_str(&source[at..from]);
        out.push_str(&sorted_list(&n, source, g, order));
        at = to;
    }
    out.push_str(&source[at..usize::from(range.end())]);
    out
}

/// Does the text of the statements, or between them, hold a comment?
fn has_comment(nodes: &[SyntaxNode], source: &str, g: &Grammar) -> bool {
    let marks: Vec<&str> = g
        .comments
        .line
        .iter()
        .map(String::as_str)
        .chain(g.comments.block.iter().map(|b| b.0.as_str()))
        .collect();
    let (Some(first), Some(last)) = (nodes.first(), nodes.last()) else {
        return false;
    };
    let all = &source[first.text_range().start().into()..last.text_range().end().into()];
    marks.iter().any(|m| all.contains(m))
}

/// The edits that sort the runs of import statements of `root`: the text of a range and what it
/// becomes.
pub fn sort_edits(
    root: &SyntaxNode,
    source: &str,
    g: &Grammar,
    order: &Order,
) -> Vec<(TextRange, String)> {
    let mut edits = Vec::new();
    let split = order.blank_splits.then_some(source);
    // A subtree whose text holds no import keyword has no import statement: it is not entered.
    let keywords = &g.imports().keywords;
    let holds = |node: &SyntaxNode| {
        let text = &source[node.text_range()];
        keywords.iter().any(|k| text.contains(k.as_str()))
    };
    if !holds(root) {
        return edits;
    }
    let mut walk = root.preorder();
    while let Some(event) = walk.next() {
        let core_syntax::WalkEvent::Enter(node) = event else {
            continue;
        };
        if node.parent().is_some() && !g.has_tag(node.kind(), "import") && !holds(&node) {
            walk.skip_subtree();
            continue;
        }
        if g.has_tag(node.kind(), "type-declaration") || g.has_tag(node.kind(), "function") {
            walk.skip_subtree();
            continue;
        }
        if !g.has_tag(node.kind(), "import") {
            continue;
        }
        let first = item(&node);
        if !starts_run(&first, g, split) {
            continue;
        }
        let nodes = entry::run(&first, g, split);
        if !order.skip_attrs.is_empty()
            && nodes.iter().any(|n| {
                n.children().any(|a| {
                    let text: String = a
                        .descendants_with_tokens()
                        .filter_map(|e| e.into_token())
                        .filter(|t| !g.is_trivia(t.kind()))
                        .map(|t| t.text().to_string())
                        .collect();
                    order.skip_attrs.contains(&text)
                })
            })
        {
            continue;
        }
        let entries = entry::entries(&nodes, source, g);
        if entries.len() != nodes.len() || (!order.keep_comments && has_comment(&nodes, source, g))
        {
            continue;
        }
        let Some(plan) = plan(&entries, source, g, order) else {
            continue;
        };
        let new = written(&entries, &plan, source, g, order);
        if source[plan.span] != new {
            edits.push((plan.span, new));
        }
    }
    edits
}

/// `source` with the runs of import statements sorted by `order`, or `None` when they are.
pub fn sort_source(root: &SyntaxNode, source: &str, g: &Grammar, order: &Order) -> Option<String> {
    let edits = sort_edits(root, source, g, order);
    if edits.is_empty() {
        return None;
    }
    let mut out = source.to_string();
    for (span, new) in edits.into_iter().rev() {
        out.replace_range(usize::from(span.start())..usize::from(span.end()), &new);
    }
    Some(out)
}
