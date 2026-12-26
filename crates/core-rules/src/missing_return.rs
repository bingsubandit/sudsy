//! The family `missing-return`: a function that declares a return type and whose end can be
//! reached without a `return`, on the flow graph of its body (`core_flow::build`). The functions are
//! the `#function` nodes with a `body` slot (a bodiless one is abstract); the type is the node of the
//! slot `return_type` (a leading `:` or `->` is left out) or, without one, the type that the
//! doc comment names. A generator (a `#yield` in its own body) returns by itself. Params:
//! - `skip-types`: the types that need no value, words (`void never mixed`); a union with one of them is skipped;
//! - `skip-names` (optional): functions that return nothing by nature, words (`__construct`);
//! - `doc` (optional): a regex whose first group is the return type a doc comment gives
//!   (`@return\s+(.+)`: the type is cut at the first space outside brackets); `doc-start` as in [`crate::doc_comments`];
//! - `noreturn-types` (optional): the types of a function that never returns (`never`);
//! - `message` with `{type}`.
//!
//! A statement that is a call to a function of the file that never returns, by name (its type is
//! in `noreturn-types`, or its end is unreachable and it has no `return`), ends the flow.
//!
//! The report is at the last statement of the body.
//!
//! concept: missing-return
//! what: A function with a declared return type whose end is reachable without a return.
//! tools: phpstan return.missing, typescript TS2366
//! rules: missing-return
//! reads: family:missing-return, tag:function

use crate::doc_comments::{holder, leading_doc_text, words};
use crate::tree::significant_range;
use crate::{Family, Params, Rule, RuleContext, RuleMeta};
use crate::{Meta, meta_regex};
use core_flow::{build as flow_of, reachability};
use core_syntax::{Grammar, SyntaxElement, SyntaxNode};

pub const FAMILY: Family = Family {
    name: "missing-return",
    build,
};

struct Missing {
    meta: &'static RuleMeta,
    message: String,
    skip: Vec<String>,
    skip_names: Vec<String>,
    noreturn: Vec<String>,
    doc: Option<Meta>,
    doc_start: Vec<String>,
}

fn build(meta: &'static RuleMeta, mut p: Params) -> Result<Box<dyn Rule>, String> {
    let message = p.text("message")?;
    let skip = words(&p.text("skip-types")?);
    let skip_names = words(&p.optional("skip-names").unwrap_or_default());
    let noreturn = words(&p.optional("noreturn-types").unwrap_or_default());
    let doc = match p.optional("doc") {
        Some(d) => Some(meta_regex(&d).map_err(|e| format!("param `doc`: {e}"))?),
        None => None,
    };
    let doc_start = words(&p.optional("doc-start").unwrap_or_default());
    p.done()?;
    Ok(Box::new(Missing {
        meta,
        message,
        skip,
        skip_names,
        noreturn,
        doc,
        doc_start,
    }))
}

/// The type at the start of `text`: up to the first space outside brackets (`array{int, bool}|null a list`).
fn type_prefix(text: &str) -> &str {
    let mut depth = 0i32;
    for (i, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' | '>' => depth -= 1,
            c if c.is_whitespace() && depth <= 0 => return &text[..i],
            _ => {}
        }
    }
    text
}

/// Does the body of `n` yield (nested functions left out)?
fn yields(n: &SyntaxNode, g: &Grammar) -> bool {
    let mut stack: Vec<SyntaxNode> = n.children().collect();
    while let Some(c) = stack.pop() {
        if g.has_tag(c.kind(), "yield") {
            return true;
        }
        if !g.has_tag(c.kind(), "function") {
            stack.extend(c.children());
        }
    }
    false
}

/// The text of the last code token of an element (the name of a callee or a function).
fn last_name(e: &SyntaxElement, g: &Grammar, text: &str) -> Option<String> {
    let token = match e {
        SyntaxElement::Token(t) => Some(t.clone()),
        SyntaxElement::Node(n) => n
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| !g.is_trivia(t.kind()))
            .last(),
    }?;
    Some(text[token.text_range()].to_ascii_lowercase())
}

/// The nodes below `n`, nested functions left out.
fn own_nodes(n: &SyntaxNode, g: &Grammar) -> Vec<SyntaxNode> {
    let (mut out, mut stack) = (Vec::new(), n.children().collect::<Vec<_>>());
    while let Some(c) = stack.pop() {
        if !g.has_tag(c.kind(), "function") {
            stack.extend(c.children());
        }
        out.push(c);
    }
    out
}

impl Missing {
    /// The names of the functions of the file that never return.
    fn never_returning(&self, ctx: &RuleContext<'_>) -> Vec<String> {
        let g = ctx.file.grammar;
        let text = ctx.file.text;
        let (mut never, mut other) = (Vec::new(), Vec::new());
        for f in ctx.file.root.descendants() {
            if !g.has_tag(f.kind(), "function") {
                continue;
            }
            let (Some(SyntaxElement::Node(body)), Some(name)) =
                (g.slot(&f, "body"), g.slot(&f, "name"))
            else {
                continue;
            };
            let Some(name) = last_name(&name, g, text) else {
                continue;
            };
            let by_type = self.declared(&f, ctx).is_some_and(|(t, _)| {
                t.split(|c: char| !c.is_alphanumeric() && c != '_')
                    .any(|w| self.noreturn.iter().any(|n| n.eq_ignore_ascii_case(w)))
            });
            let by_body = || {
                !yields(&f, g)
                    && !own_nodes(&body, g)
                        .iter()
                        .any(|n| g.has_tag(n.kind(), "return"))
                    && flow_of(g, text, &f).is_some_and(|fl| !fl.reach().block[fl.end])
            };
            if by_type || by_body() {
                never.push(name);
            } else {
                other.push(name);
            }
        }
        never.retain(|n| !other.contains(n));
        never
    }

    /// Can the end of the flow of `node` be reached when the calls of `never` end it?
    fn reached_with(
        &self,
        flow: &core_flow::Flow,
        node: &SyntaxNode,
        never: &[String],
        ctx: &RuleContext<'_>,
    ) -> bool {
        let g = ctx.file.grammar;
        let text = ctx.file.text;
        let spans: Vec<(u32, u32)> = own_nodes(node, g)
            .iter()
            .filter(|s| g.has_tag(s.kind(), "expression-statement"))
            .filter(|s| {
                s.children().next().is_some_and(|c| {
                    g.has_tag(c.kind(), "call")
                        && g.slot(&c, "callee")
                            .and_then(|e| last_name(&e, g, text))
                            .is_some_and(|n| never.contains(&n))
                })
            })
            .map(|s| {
                let r = significant_range(s, g);
                (u32::from(r.start()), u32::from(r.end()))
            })
            .collect();
        let at = |op: &core_flow::Op| spans.iter().any(|(a, b)| (*a..*b).contains(&op.start));
        let r = reachability(&flow.graph, &at);
        r.block[flow.end] && r.cut[flow.end].is_none()
    }

    /// The declared return type of `n`: the native one, else the one of its doc comment.
    fn declared(&self, n: &SyntaxNode, ctx: &RuleContext<'_>) -> Option<(String, bool)> {
        let g = ctx.file.grammar;
        if let Some(e) = g.slot(n, "return_type") {
            let range = match &e {
                SyntaxElement::Node(t) => significant_range(t, g),
                SyntaxElement::Token(t) => t.text_range(),
            };
            let text =
                ctx.file.text[range].trim_start_matches([':', '-', '>', ' ', '\t', '\n', '\r']);
            return Some((text.to_string(), false));
        }
        let doc = leading_doc_text(&holder(g, n), g, &self.doc_start)?;
        let found = self.doc.as_ref()?.captures_iter(&doc).next()?;
        let m = found.get_group(1)?;
        Some((type_prefix(&doc[m.start..m.end]).to_string(), true))
    }
}

impl Rule for Missing {
    fn meta(&self) -> &'static RuleMeta {
        self.meta
    }

    fn bodies(&self) -> bool {
        false
    }

    fn tags(&self) -> &[&'static str] {
        &["function"]
    }

    fn check(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        let g = ctx.file.grammar;
        let Some(SyntaxElement::Node(body)) = g.slot(node, "body") else {
            return;
        };
        if let Some(SyntaxElement::Node(name)) = g.slot(node, "name") {
            let name = ctx.file.text[significant_range(&name, g)].to_string();
            if self
                .skip_names
                .iter()
                .any(|s| s.eq_ignore_ascii_case(&name))
            {
                return;
            }
        } else if let Some(SyntaxElement::Token(name)) = g.slot(node, "name") {
            let name = &ctx.file.text[name.text_range()];
            if self.skip_names.iter().any(|s| s.eq_ignore_ascii_case(name)) {
                return;
            }
        }
        let Some((declared, from_doc)) = self.declared(node, ctx) else {
            return;
        };
        // a native type is a union of names; a doc type can nest them (`array{int, bool}|null`,
        // `($a is null ? static : void)`): a skipped word anywhere in it counts
        let skipped = |m: &str| self.skip.iter().any(|s| s.eq_ignore_ascii_case(m.trim()));
        if declared.is_empty()
            || if from_doc {
                declared
                    .split(|c: char| !c.is_alphanumeric() && c != '_')
                    .any(skipped)
            } else {
                declared.split('|').any(skipped)
            }
        {
            return;
        }
        if yields(node, g) {
            return;
        }
        if let Some(flow) = flow_of(g, ctx.file.text, node)
            && flow.reach().block[flow.end]
            && (self.noreturn.is_empty() || {
                let never = self.never_returning(ctx);
                never.is_empty() || self.reached_with(&flow, node, &never, ctx)
            })
        {
            let at = body.children().last().unwrap_or(body);
            let range = significant_range(&at, g);
            ctx.report(range, self.message.replace("{type}", &declared));
        }
    }
}
