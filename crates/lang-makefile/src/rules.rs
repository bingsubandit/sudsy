//! The rules of checkmake (minphony, phonydeclared, timestampexpanded, maxbodylength,
//! uniquetargets) and the rules of the Shell language on the commands of a recipe.
//!
//! concept: new min-phony, new phony-declared, new timestamp-expanded, new unique-targets, unique-names, max-family
//! what: min-phony: A target that must exist and be declared `.PHONY` (checkmake `minphony`)
//! what: phony-declared: A target with no recipe that is not declared `.PHONY` (checkmake `phonydeclared`); targets that start with a `.` are special and skipped
//! what: timestamp-expanded: A variable whose value runs `date` and that is not simply expanded (`:=`, `::=`): every use runs `date` again and the values differ within one build (checkmake `timestamp
//! what: unique-targets: A target defined by more than one rule, which merges prerequisites and overrides recipes (checkmake `uniquetargets`)

use crate::generated::kind as k;
use core_rules::{Check, Opt, OptionDecl, Rule, RuleContext, rule};
use core_syntax::{SyntaxNode, SyntaxNodeExt, SyntaxToken, TextRange};

pub static RULES: &[&dyn Rule] = &[
    &MinPhony,
    &PhonyDeclared,
    &TimestampExpanded,
    &UniqueTargets,
];

/// The words of a `Targets` or `Prereqs` node (references and quoted strings count as words).
fn words(node: &SyntaxNode) -> Vec<SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| matches!(t.kind(), k::WORD | k::MAKE_REF))
        .collect()
}

/// The target names of a rule with the range of each.
fn targets(rule: &SyntaxNode) -> Vec<SyntaxToken> {
    rule.child(k::TARGETS)
        .map(|n| words(&n))
        .unwrap_or_default()
}

fn rules(doc: &SyntaxNode) -> Vec<SyntaxNode> {
    doc.descendants().filter(|n| n.kind() == k::RULE).collect()
}

/// The names a `.PHONY` rule declares.
fn phony(doc: &SyntaxNode) -> Vec<String> {
    rules(doc)
        .iter()
        .filter(|r| targets(r).iter().any(|t| t.text() == ".PHONY"))
        .flat_map(|r| r.children().filter(|n| n.kind() == k::PREREQS))
        .flat_map(|p| words(&p))
        .map(|t| t.text().to_string())
        .collect()
}

/// The commands of a rule: its recipe lines, those of the same recipe's conditionals included.
fn body(rule: &SyntaxNode) -> impl Iterator<Item = SyntaxNode> {
    rule.child(k::RECIPE)
        .into_iter()
        .flat_map(|r| r.descendants().filter(|n| n.kind() == k::RECIPE_LINE))
}

/// The line of the first target: where checkmake reports a rule.
fn head(rule: &SyntaxNode) -> Option<TextRange> {
    targets(rule).first().map(|t| t.text_range())
}

rule! {
    pub MinPhony {
        id: "min-phony",
        category: Suspicious,
        default: Off,
        description: "Reports a target of the `required` option (default `all`, `clean` and `test`) that \
                  is not declared `.PHONY`, on the last `.PHONY` line, or on the last rule when there \
                  is none.",
        why: "Conventional targets (`all`, `clean`, `test`) do not name files. If a file with that \
                  name appears, `make` considers the target up to date and does nothing.\n\
                  To fix, add the target to `.PHONY`.",
        example: ".PHONY: all   # `clean` and `test` are missing",
        options: [OptionDecl {
            name: "required",
            default: Opt::List(&["all", "clean", "test"]),
            check: Check::Any,
            description: "The targets every Makefile must declare `.PHONY`.",
        }],
        kinds: &[k::DOCUMENT],
    }

    fn check(&self, doc: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        let all = rules(doc);
        let declared = phony(doc);
        let at = all
            .iter()
            .rev()
            .find(|r| targets(r).iter().any(|t| t.text() == ".PHONY"))
            .or(all.last())
            .and_then(head)
            .unwrap_or_default();
        for name in ctx.options.list("required") {
            let defined = all.iter().any(|r| targets(r).iter().any(|t| t.text() == name));
            if !defined {
                ctx.report(at, format!("required target `{name}` is missing"));
            } else if !declared.iter().any(|d| d == name) {
                ctx.report(at, format!("required target `{name}` is not declared `.PHONY`"));
            }
        }
    }
}

rule! {
    pub PhonyDeclared {
        id: "phony-declared",
        category: Suspicious,
        default: Off,
        description: "Reports a target with no recipe that is not declared `.PHONY`. Targets that start \
                  with a `.` are special and are not reported.",
        why: "A target without a recipe that is not a file only groups other targets. If a file of \
                  that name appears, `make` stops running it, so the behaviour of the Makefile depends \
                  on what is in the directory.\n\
                  To fix, add the target to `.PHONY`.",
        example: "all: build   # `all` is not in .PHONY",
        kinds: &[k::DOCUMENT],
    }

    fn check(&self, doc: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        let declared = phony(doc);
        for r in rules(doc) {
            if body(&r).next().is_some() || r.descendants_with_tokens().any(|e| e.kind() == k::SEMI) {
                continue;
            }
            for t in targets(&r) {
                if !t.text().starts_with('.') && !declared.iter().any(|d| d == t.text()) {
                    ctx.report(t.text_range(), format!("target `{}` should be declared `.PHONY`", t.text()));
                }
            }
        }
    }
}

/// Does the value hold the word `date` as a command (`$(shell date)`, `a date`), not `date=...` or `dates`?
fn runs_date(value: &str) -> bool {
    value.match_indices(" date").any(|(i, w)| {
        value[i + w.len()..]
            .chars()
            .next()
            .is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '=' | '.')))
    })
}

rule! {
    pub TimestampExpanded {
        id: "timestamp-expanded",
        category: Suspicious,
        default: Warn,
        description: "Reports a variable whose value runs `date` and that is not simply expanded (`:=`, \
                  `::=`): every use runs `date` again and the values differ within one build.",
        why: "A recursively expanded variable (`=`) runs its text each time it is used, so a build \
                  that uses `TS = $(shell date)` twice gets two different times, and file names built \
                  from it do not match.\n\
                  To fix, write `TS := $(shell date +%s)`, which runs once.",
        example: "STAMP = $(shell date +%s)   # use :=",
        options: [OptionDecl {
            name: "any-date-text",
            default: Opt::Bool(false),
            check: Check::Any,
            description: "Also report a value that only has ` date` in its text (`date=now`, `dates`), as checkmake does.",
        }],
        kinds: &[k::ASSIGN],
    }

    fn check(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        if !ctx.file.text[node.text_range()].contains(" date") {
            return;
        }
        let mut tokens = node.tokens();
        let (Some(name), Some(op), Some(value)) = (
            tokens.find(|t| t.kind() == k::WORD),
            tokens.find(|t| t.kind() == k::OP),
            tokens.find(|t| t.kind() == k::VALUE),
        ) else {
            return;
        };
        let value = value.text().trim();
        let date = if ctx.options.bool("any-date-text") {
            value.contains(" date")
        } else {
            runs_date(value)
        };
        if !matches!(op.text(), ":=" | "::=") && date {
            ctx.report(
                name.text_range(),
                format!("variable `{}` possibly contains a timestamp and should be simply expanded", name.text()),
            );
        }
    }
}

rule! {
    pub UniqueTargets {
        id: "unique-targets",
        category: Suspicious,
        default: Off,
        description: "Reports a target defined by more than one rule, which merges prerequisites and \
                  overrides recipes. Double-colon rules, `.PHONY` and the targets of the `ignore` \
                  option are not reported.",
        why: "Several rules for one target add their prerequisites and only one of them may have a \
                  recipe; `make` uses the last and warns about the override. The recipe that runs \
                  depends on the order of the rules.\n\
                  To fix, merge the rules, or rename a target.",
        example: "build:\nbuild:   # defined twice",
        options: [OptionDecl {
            name: "ignore",
            default: Opt::List(&[]),
            check: Check::Any,
            description: "Targets that may be defined more than once.",
        }],
        kinds: &[k::DOCUMENT],
    }

    fn check(&self, doc: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        let ignore = ctx.options.list("ignore");
        let mut seen: Vec<String> = Vec::new();
        for r in rules(doc) {
            if r.children_with_tokens().any(|e| e.kind() == k::COLON && e.to_string() == "::") {
                continue;
            }
            for t in targets(&r) {
                let name = t.text();
                if name == ".PHONY" || ignore.contains(&name) {
                    continue;
                }
                if seen.iter().any(|s| s == name) {
                    ctx.report(t.text_range(), format!("target `{name}` is defined more than once"));
                } else {
                    seen.push(name.to_string());
                }
            }
        }
    }
}
