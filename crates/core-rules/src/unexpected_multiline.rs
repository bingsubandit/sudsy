//! `no-unexpected-multiline`: a bracket or a template that starts a line right after an expression
//! continues that expression where the layout reads as two statements (`a` / `(b)` calls `a(b)`
//! in a language that inserts no semicolon there). The node kinds that count are the values of the
//! `kinds` option of the language's `rule no-unexpected-multiline` row (which also lists the rule
//! for the language), the opener of an `#index` or `#call` node is the token before its
//! `arguments`, that of a node with `#raw-strings` (a tagged template) the first token of its last
//! child; the row's `skip` tokens (`?.`) in the node exempt it. The unsafe fix writes the row's
//! `terminator` after the expression above when nothing is left open between the start of its
//! statement and that point.
//!
//! concept: unexpected-multiline
//! what: A line break between an expression and the bracket or template that continues it.
//! tools: eslint no-unexpected-multiline
//! rules: no-unexpected-multiline
//! reads: rule:no-unexpected-multiline

use crate::Edit;
use crate::remove_node::enclosing;
use crate::rule;
use crate::rule::RuleContext;
use core_syntax::{Grammar, SyntaxNode, SyntaxToken, TextRange};

const ID: &str = "no-unexpected-multiline";

/// Does the language's grammar have the `rule no-unexpected-multiline` row?
pub fn applies(g: &Grammar) -> bool {
    g.rule_row(ID).is_some()
}

/// The values of the row's option `name`.
fn row<'g>(g: &'g Grammar, name: &str) -> &'g [String] {
    g.rule_row(ID)
        .and_then(|r| r.options.iter().find(|(n, _)| n == name))
        .map_or(&[], |(_, v)| v)
}

/// The last code token before `t`.
fn code_before(t: &SyntaxToken, g: &Grammar) -> Option<SyntaxToken> {
    std::iter::successors(t.prev_token(), |p| p.prev_token()).find(|p| !g.is_trivia(p.kind()))
}

/// Is nothing left open between the start of the statement around `node` and `end`?
fn balanced(node: &SyntaxNode, end: core_syntax::TextSize, g: &Grammar) -> bool {
    let Some(statement) = enclosing(node, g) else {
        return false;
    };
    let mut depth = 0i32;
    for t in statement
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .take_while(|t| t.text_range().end() <= end)
    {
        match t.text() {
            "(" | "[" | "{" | "${" => depth += 1,
            ")" | "]" | "}" => depth -= 1,
            _ => {}
        }
    }
    depth == 0
}

rule! {
    pub UnexpectedMultiline {
        id: "no-unexpected-multiline",
        category: Suspicious,
        default: Warn,
        fix: Unsafe,
        description: "Reports a line that begins with `(`, `[` or a template literal right after a \
              line that ends an expression, where the two lines are one expression: `var d = a` \
              followed by `(b);` calls `a(b)`. A line that begins with `/`, `+` or another operator \
              is not reported. The unsafe fix ends the first expression with a semicolon.",
        why: "Automatic semicolon insertion does not insert a semicolon before `(`, `[` or a \
              template, so the new line continues the expression above: `a` followed by `(b)` is \
              a call and followed by `[b]` is a property access, and the program runs with a \
              different meaning than the layout shows.\n\
              To fix, end the statement with a semicolon, or join the lines on purpose.",
        example: "var a = b\n(c || d).e()   // reported",
        tags: &["index", "call", "raw-strings"],
    }

    fn check(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        let g = ctx.file.grammar;
        if !row(g, "kinds").iter().any(|k| k == g.name(node.kind())) {
            return;
        }
        // a node on one line has no newline in it
        if !ctx.file.text[node.text_range()].contains('\n') {
            return;
        }
        let (open, what) = if g.has_tag(node.kind(), "index") || g.has_tag(node.kind(), "call") {
            let Some(arguments) = g.slot(node, "arguments") else {
                return;
            };
            let Some(open) =
                std::iter::successors(arguments.prev_sibling_or_token(), |e| e.prev_sibling_or_token())
                    .filter_map(|e| e.into_token())
                    .find(|t| !g.is_trivia(t.kind()))
            else {
                return;
            };
            let what = if g.has_tag(node.kind(), "index") {
                format!("object and {} of property access", open.text())
            } else {
                format!("function and {} of function call", open.text())
            };
            (open, what)
        } else {
            let Some(open) = node.children().last().and_then(|q| {
                q.descendants_with_tokens()
                    .filter_map(|e| e.into_token())
                    .find(|t| !g.is_trivia(t.kind()))
            }) else {
                return;
            };
            (open, "template tag and template literal".to_string())
        };
        let Some(prev) = code_before(&open, g) else {
            return;
        };
        let gap = TextRange::new(prev.text_range().end(), open.text_range().start());
        if !ctx.file.text[gap].contains('\n') {
            return;
        }
        let skip = row(g, "skip");
        if node
            .children_with_tokens()
            .filter_map(|e| e.into_token())
            .any(|t| skip.iter().any(|s| s == t.text()))
        {
            return;
        }
        let range = open.text_range();
        let fix = row(g, "terminator").first().and_then(|t| {
            let end = prev.text_range().end();
            balanced(node, end, g).then(|| {
                ("End the statement above", vec![Edit::insert(end, t.clone())])
            })
        });
        ctx.report_fix(range, format!("Unexpected newline between {what}."), fix);
    }
}
