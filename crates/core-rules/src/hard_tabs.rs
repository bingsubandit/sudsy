//! `no-hard-tabs`: a tab character anywhere in a line, one report per run of tabs. Tokens of the
//! kinds the option `ignore_kinds` names (front matter, code) are not looked at.
//!
//! concept: hard-tabs
//! what: Tab characters in the text of a file, except inside tokens of named kinds.
//! tools: markdownlint MD010

use crate::Edit;
use crate::options::{Check, Opt, OptionDecl};
use crate::rule;
use crate::rule::{FileContext, RuleContext};
use core_syntax::{TextRange, TextSize};

rule! {
    pub NoHardTabs {
        id: "no-hard-tabs",
        category: Style,
        default: Off,
        fix: Unsafe,
        description: "Reports a tab character in a line; a run of tabs is one report. The option \
              `ignore_kinds` lists token kinds whose tabs are not reported (for example the code \
              of a Markdown fence), `fix_kinds` the kinds whose tabs the fix may replace, and `indentation_only` reports only the tabs in the white \
              space that starts a line.",
        why: "A tab is as wide as each reader's editor and tool makes it, so text that is \
              aligned with tabs looks different in a diff, in a review and on the web. Spaces \
              look the same everywhere. Some formats (YAML indentation) do not accept tabs at \
              all.\n\
              To fix, replace the tab with spaces. The fix writes the spaces up to the next tab \
              stop (`tab_size`); it is unsafe because a tab can be data the rule cannot see (a column of a table). A tab that is not in white space or a comment (a string, a recipe, a heredoc, a text of a language) is reported without a fix.",
        example: "\tindented with a tab   // reported at the tab",
        options: [
            OptionDecl {
                name: "ignore_kinds",
                default: Opt::List(&[]),
                check: Check::Any,
                description: "Kinds of tokens whose tabs are not reported (for example the code of a fence).",
            },
            OptionDecl {
                name: "fix_kinds",
                default: Opt::List(&[]),
                check: Check::Any,
                description: "Kinds of tokens whose tabs the fix may replace besides white space and comments (the text of a Markdown paragraph).",
            },
            OptionDecl {
                name: "indentation_only",
                default: Opt::Bool(false),
                check: Check::Any,
                description: "Report only the tabs in the whitespace that starts a line.",
            },
            OptionDecl {
                name: "tab_size",
                default: Opt::Int(4),
                check: Check::Any,
                description: "The distance between tab stops, for the spaces that the fix writes.",
            },
        ],
    }

    fn check_file(&self, file: &FileContext<'_>, ctx: &mut RuleContext<'_>) {
        if !file.text.contains('\t') {
            return;
        }
        let skipped = crate::tree::token_ranges(
            file.root,
            file.grammar,
            ctx.options.list("ignore_kinds").as_slice(),
        );
        // Tokens and nodes whose tabs are data or syntax (a string, a recipe line, a heredoc): reported, never
        // replaced.
        let data: Vec<TextRange> = file
            .root
            .descendants_with_tokens()
            .filter(|e| {
                file.grammar.has_tag(e.kind(), "string") || file.grammar.has_tag(e.kind(), "tab-data")
            })
            .map(|e| e.text_range())
            .collect();
        let fixable = crate::tree::token_ranges(
            file.root,
            file.grammar,
            ctx.options.list("fix_kinds").as_slice(),
        );
        let bytes = file.text.as_bytes();
        let leading = ctx.options.bool("indentation_only");
        // With `indentation_only`: whether only blanks lie between the line start and `at`.
        let mut line_start = true;
        let mut at = 0;
        while at < bytes.len() {
            let b = bytes[at];
            if b == b'\n' || b == b'\r' {
                line_start = true;
            } else if b != b'\t' && b != b' ' {
                line_start = false;
            }
            if bytes[at] != b'\t' || (leading && !line_start) {
                at += 1;
                continue;
            }
            let start = at;
            while bytes.get(at) == Some(&b'\t') {
                at += 1;
            }
            let range = TextRange::new(TextSize::from(start as u32), TextSize::from(at as u32));
            if skipped.iter().any(|s| s.contains_range(range)) {
                // not looked at
            } else if data.iter().any(|s| s.contains_range(range))
                || !(spacing(file, start) || fixable.iter().any(|s| s.contains_range(range)))
            {
                ctx.report(range, "hard tab");
            } else {
                let size = usize::try_from(ctx.options.int("tab_size")).unwrap_or(4).max(1);
                let spaces = " ".repeat(expanded_width(file.text, start, at, size));
                ctx.report_fix(
                    range,
                    "hard tab",
                    ("Replace the tabs with spaces", vec![Edit::replace(range, spaces)]),
                );
            }
        }
    }
}

/// Whether the tab at byte `at` lies in white space or a comment: only there is a tab a layout
/// choice. In any other token (a heredoc body, a regex, a template string, a raw block) it can be data.
fn spacing(file: &FileContext<'_>, at: usize) -> bool {
    file.root
        .token_at_offset(TextSize::from(at as u32))
        .right_biased()
        .is_some_and(|t| {
            file.grammar.has_tag(t.kind(), "trivia") || file.grammar.has_tag(t.kind(), "comment")
        })
}

/// The width in columns of the tabs at `start..end`, with tab stops every `size` columns from
/// the start of their line.
fn expanded_width(text: &str, start: usize, end: usize, size: usize) -> usize {
    let line = text[..start].rfind(['\n', '\r']).map_or(0, |i| i + 1);
    let mut col = 0;
    for c in text[line..start].chars() {
        col = if c == '\t' {
            col + size - col % size
        } else {
            col + 1
        };
    }
    let from = col;
    for _ in text[start..end].chars() {
        col += size - col % size;
    }
    col - from
}
