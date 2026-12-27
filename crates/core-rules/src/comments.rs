//! Shared comment rules, written against the grammar's comment syntax: `comment-space` and
//! `no-empty-comment`. They read comment tokens, so they cost nothing when off.
//!
//! concept: comment-space, no-empty-comment, no-single-line-block-comment, block-comment-after-open
//! what: Rules on comment tokens: text after the marker, no empty comments, no block comment on one line, none after an opening brace.
//! rules: comment-space, no-empty-comment, no-single-line-block-comment, block-comment-after-open
//! reads: rule:comment-space, rule:no-single-line-block-comment

use crate::diagnostic::Edit;
use crate::options::{Check, Opt, OptionDecl};
use crate::rule;
use crate::rule::{FileContext, RuleContext};
use crate::tree::{is_code, structured_trivia};
use core_syntax::{Grammar, SyntaxToken, TextRange};

/// The comment tokens of the file (line and block comments, and documentation exteriors).
fn comments<'a>(file: &'a FileContext<'a>) -> impl Iterator<Item = SyntaxToken> + 'a {
    file.root
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| file.grammar.has_tag(t.kind(), "comment"))
}

rule! {
    pub CommentSpace {
        id: "comment-space",
        category: Style,
        default: Off,
        fix: Safe,
        description: "Reports a line comment whose text starts right after the marker (`//text`, \
              `#text`). Not reported: a comment with nothing after the marker, a repeated marker \
              (`////`, `##`), a `--` separator line and a `#!` shebang on the first line. With \
              the option `block` it also checks block comments (`/*a*/`: text right after the \
              opening or before the closing delimiter). The fix inserts the space.",
        why: "One space after the marker is the common way to write comments, and it separates \
              the text from the marker so that the comment reads as text and not as a disabled \
              piece of code. A comment without it is also hard to tell from commented-out code \
              (`//foo();`).\n\
              To fix, add the space; the fix does it.",
        example: "//comment   // write: // comment",
        options: [OptionDecl {
            name: "line",
            default: Opt::Bool(true),
            check: Check::Any,
            description: "Check line comments (`// a`). Off, only block comments are checked \
                      (with `block`).",
        }, OptionDecl {
            name: "block",
            default: Opt::Bool(false),
            check: Check::Any,
            description: "Also check block comments: text right after the opening or before the \
                      closing delimiter is reported (`/*a*/`). Exempt: an empty comment, and a \
                      delimiter repeated (`/**`, `/***/`). The fix inserts the space.",
        }, OptionDecl {
            name: "tab",
            default: Opt::Bool(false),
            check: Check::Any,
            description: "Also report a tab right after the marker of a line comment \
                      (`//<tab>text`); the fix writes a single space for it.",
        }],
        format: true,
    }

    fn format_applies(
        &self,
        grammar: &Grammar,
        text: &str,
        own: &crate::options::RuleOptions,
        format: &core_config::ResolvedOptions,
    ) -> bool {
        let block = own.bool("block")
            && grammar
                .comments
                .block
                .as_ref()
                .is_some_and(|(open, close)| block_tight(text, open, close));
        let strict = format.strings(core_config::opt::COMMENT_SPACE_EXEMPT).next().is_some();
        let line = own.bool("line")
            && grammar
                .comments
                .line
                .as_deref()
                .is_some_and(|marker| line_tight(text, marker, strict, own.bool("tab")));
        block || line
    }

    fn check_file(&self, file: &FileContext<'_>, ctx: &mut RuleContext<'_>) {
        if ctx.options.bool("block")
            && let Some((open, close)) = &file.grammar.comments.block
        {
            block_space(file, ctx, open, close);
        }
        let Some(marker) = file.grammar.comments.line.as_deref() else {
            return;
        };
        if !ctx.options.bool("line") {
            return;
        }
        let repeated = marker.chars().last().unwrap_or(' ');
        // (the formatter: the language's exempt prefixes, and no other comment is exempt)
        let exempt_prefixes: Vec<&str> = ctx
            .format
            .as_ref()
            .map(|f| f.options.strings(core_config::opt::COMMENT_SPACE_EXEMPT).collect())
            .unwrap_or_default();
        let strict = !exempt_prefixes.is_empty();
        // (the language's tool directives, written without a space: its `comment-space` row)
        let directives = row_words(file.grammar, "comment-space", "exempt");
        let patterns: Vec<crate::Re> = row_words(file.grammar, "comment-space", "exempt_regex")
            .iter()
            .filter_map(|p| crate::Re::new(p).ok())
            .collect();
        // (only the comments that start at a marker with text right after it)
        let tab = ctx.options.bool("tab");
        for at in tight_markers(file.text, marker, strict, tab) {
            let Some(token) = file
                .root
                .token_at_offset(core_syntax::TextSize::from(u32::try_from(at).unwrap_or(u32::MAX)))
                .right_biased()
                .filter(|t| {
                    usize::from(t.text_range().start()) == at
                        && file.grammar.has_tag(t.kind(), "comment")
                })
            else {
                continue;
            };
            let Some(rest) = token.text().strip_prefix(marker) else {
                continue;
            };
            let start = token.text_range().start();
            if rest.starts_with('\t') && !rest.trim().is_empty() {
                let after = start + core_syntax::TextSize::of(marker);
                ctx.report_fix(
                    TextRange::new(start, after),
                    format!("a comment should start with a space after `{marker}`"),
                    ("Write a space", vec![Edit::replace(TextRange::at(after, 1.into()), " ")]),
                );
                continue;
            }
            let exempt = rest.trim().is_empty()
                || (usize::from(start) == 0 && rest.starts_with('!'))
                || directives.iter().any(|d| starts_with_nocase(token.text(), d))
                || patterns.iter().any(|re| re.is_match(token.text()))
                || if strict {
                    exempt_prefixes.iter().any(|p| token.text().starts_with(p))
                } else {
                    rest.starts_with([' ', repeated]) || rest.starts_with("--")
                };
            if exempt {
                continue;
            }
            let after = start + core_syntax::TextSize::of(marker);
            ctx.report_fix(
                TextRange::new(start, after),
                format!("a comment should start with a space after `{marker}`"),
                ("Insert a space", vec![Edit::insert(after, " ")]),
            );
        }
    }
}

/// The offsets of a line comment marker followed right away by text.
fn tight_markers<'a>(
    text: &'a str,
    marker: &'a str,
    strict: bool,
    tab: bool,
) -> impl Iterator<Item = usize> + 'a {
    let repeated = if strict {
        ' '
    } else {
        marker.chars().last().unwrap_or(' ')
    };
    text.match_indices(marker).filter_map(move |(at, _)| {
        text[at + marker.len()..]
            .chars()
            .next()
            .is_some_and(|c| (tab && c == '\t') || (!c.is_whitespace() && c != repeated))
            .then_some(at)
    })
}

/// Is a line comment marker followed right away by text?
fn line_tight(text: &str, marker: &str, strict: bool, tab: bool) -> bool {
    tight_markers(text, marker, strict, tab).next().is_some()
}

/// Is a block delimiter right against text (no walk of the comments without it)?
fn block_tight(text: &str, open: &str, close: &str) -> bool {
    let first = open.chars().last().unwrap_or(' ');
    let last = close.chars().next().unwrap_or(' ');
    text.match_indices(open).any(|(at, _)| {
        text[at + open.len()..]
            .chars()
            .next()
            .is_some_and(|c| !c.is_whitespace() && c != first)
    }) || text.match_indices(close).any(|(at, _)| {
        text[..at]
            .chars()
            .next_back()
            .is_some_and(|c| !c.is_whitespace() && c != last)
    })
}

/// The space of block comments: `/*a*/` wants `/* a */`.
fn block_space(file: &FileContext<'_>, ctx: &mut RuleContext<'_>, open: &str, close: &str) {
    let (first, last) = (
        open.chars().last().unwrap_or(' '),
        close.chars().next().unwrap_or(' '),
    );
    if !block_tight(file.text, open, close) {
        return;
    }
    for token in comments(file) {
        let text = token.text();
        let Some(inner) = text.strip_prefix(open).and_then(|t| t.strip_suffix(close)) else {
            continue;
        };
        let start = token.text_range().start();
        let at = |offset: usize| start + core_syntax::TextSize::of(&text[..offset]);
        if !inner.is_empty() && inner.trim_matches([first, last]).is_empty() {
            continue;
        }
        let tight_open = !inner.starts_with([' ', '\t', '\n', '\r', first]);
        let tight_close = !inner.ends_with([' ', '\t', '\n', '\r', last]);
        if tight_open {
            let pos = at(open.len());
            ctx.report_fix(
                TextRange::new(start, pos),
                format!("a comment should start with a space after `{open}`"),
                ("Insert a space", vec![Edit::insert(pos, " ")]),
            );
        }
        if tight_close {
            let pos = at(text.len() - close.len());
            ctx.report_fix(
                TextRange::new(pos, start + core_syntax::TextSize::of(text)),
                format!("a comment should end with a space before `{close}`"),
                ("Insert a space", vec![Edit::insert(pos, " ")]),
            );
        }
    }
}

/// Does `token` follow code on its own line, which makes it part of that code's trailing trivia?
fn after_code_on_line(token: &SyntaxToken, grammar: &Grammar) -> bool {
    let mut t = token.prev_token();
    while let Some(p) = t {
        if grammar.has_tag(p.kind(), "whitespace") {
            t = p.prev_token();
        } else {
            return is_code(&p, grammar);
        }
    }
    false
}

/// Does the comment `token` have another comment, directive or disabled text before it
/// (`forward` false) or after it (true) in the same run of trivia? A run is a token's trailing
/// trivia (up to the end of its line) or the leading trivia that follows.
fn has_neighbour(token: &SyntaxToken, grammar: &Grammar, forward: bool) -> bool {
    let trailing = after_code_on_line(token, grammar);
    let mut crossed = false;
    let mut t = if forward {
        token.next_token()
    } else {
        token.prev_token()
    };
    while let Some(n) = t {
        if grammar.has_tag(n.kind(), "whitespace") {
        } else if grammar.has_tag(n.kind(), "newline") {
            if forward && trailing {
                return false;
            }
            crossed = true;
        } else if is_code(&n, grammar) {
            return false;
        } else if forward || !crossed {
            return true;
        } else {
            // Before the comment, across a line break: the same run unless that trivia is the
            // trailing trivia of the code before it.
            let first = structured_trivia(&n, grammar)
                .and_then(|s| s.first_token())
                .unwrap_or(n);
            return !after_code_on_line(&first, grammar);
        }
        t = if forward {
            n.next_token()
        } else {
            n.prev_token()
        };
    }
    false
}

rule! {
    pub NoSingleLineBlockComment {
        id: "no-single-line-block-comment",
        category: Style,
        default: Off,
        fix: Safe,
        description: "Reports a block comment that fits on one line and ends its line (`/* text */`): it \
              is written as a line comment. Documentation comments (`/**`), empty comments, \
              comments with code after them on the same line and languages without a line \
              comment marker are not reported. The fix turns it into a line comment, except for `/*!`, `/*+`, a comment ending in a backslash or holding `?>`, and in CSS, SCSS and Less.",
        why: "A line comment is the plain form for a short note. A block comment on one line is \
              usually left over from a longer comment, and the next edit adds a second line \
              inside it.\n\
              To fix, use `// text`; the fix does it.",
        example: "/* a note */   // write: // a note",
    }

    fn check_file(&self, file: &FileContext<'_>, ctx: &mut RuleContext<'_>) {
        let comment = &file.grammar.comments;
        let (Some(line), Some((open, close))) = (comment.line.as_deref(), &comment.block) else {
            return;
        };
        let doc = open.chars().last().unwrap_or(' ');
        let keep_block = !row_words(file.grammar, "no-single-line-block-comment", "keep_block").is_empty();
        let tool_words = row_words(file.grammar, "no-single-line-block-comment", "directive");
        for token in comments(file) {
            let text = token.text();
            let single = text.len() >= open.len() + close.len()
                && text.starts_with(open.as_str())
                && text.ends_with(close.as_str())
                && !text.contains(['\n', '\r'])
                && !text[open.len()..].starts_with(doc);
            let inner = text.get(open.len()..text.len().saturating_sub(close.len())).unwrap_or("");
            let rest = &file.text[usize::from(token.text_range().end())..];
            let ends_line = rest
                .split(['\n', '\r'])
                .next()
                .is_some_and(|r| r.trim_matches([' ', '\t']).is_empty());
            if single && ends_line && !inner.trim().is_empty() {
                let range = token.text_range();
                let message = "a block comment on one line is a line comment";
                // Not a plain note: a kept comment (`/*! license */`, a hint `/*+ ... */`), one
                // that a line comment would continue on the next line (`\`) or end the code
                // (`?>`), and a language whose block comments reach its output.
                if keep_block
                    || inner.starts_with(['!', '+'])
                    || inner.trim_end().ends_with('\\')
                    || inner.contains("?>")
                    || tool_words.iter().any(|w| starts_with_nocase(inner.trim_start(), w))
                {
                    ctx.report(range, message);
                } else {
                    let edit = Edit::replace(range, format!("{line} {}", inner.trim()));
                    ctx.report_fix(range, message, ("Write a line comment", vec![edit]));
                }
            }
        }
    }
}

/// The words of the key `key` of the grammar row `rule <id>` (none without the row or the key).
fn row_words<'a>(g: &'a Grammar, rule: &str, key: &str) -> &'a [String] {
    g.rule_row(rule)
        .and_then(|r| r.options.iter().find(|(name, _)| name == key))
        .map_or(&[], |(_, words)| words)
}

fn starts_with_nocase(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|t| t.eq_ignore_ascii_case(prefix))
}

rule! {
    pub BlockCommentAfterOpen {
        id: "block-comment-after-open",
        category: Style,
        default: Off,
        description: "Reports a block comment that follows an opening token on its line and ends the \
              line (`if (a) { /* note */`). The tokens are the option `after` (default `{`). A \
              line comment there, and a block comment with code after it on the line, are not \
              reported.",
        why: "The style keeps a block comment from ending the line of an opening brace. A \
              comment on a line of its own above the first statement says clearly which \
              statement it describes.\n\
              To fix, move the comment to its own line.",
        example: "if (a) { /* note */   // write the note on its own line",
        options: [OptionDecl {
            name: "after",
            default: Opt::List(&["{"]),
            check: Check::Any,
            description: "The tokens a block comment must not follow on their line.",
        }],
    }

    fn check_file(&self, file: &FileContext<'_>, ctx: &mut RuleContext<'_>) {
        let Some((open, _)) = &file.grammar.comments.block else {
            return;
        };
        let after = ctx.options.list("after");
        for token in comments(file) {
            if !token.text().starts_with(open.as_str()) {
                continue;
            }
            let Some(prev) = token
                .prev_token()
                .filter(|t| !file.grammar.has_tag(t.kind(), "comment"))
                .and_then(|t| {
                    if file.grammar.is_trivia(t.kind()) {
                        t.prev_token()
                    } else {
                        Some(t)
                    }
                })
            else {
                continue;
            };
            let between = &file.text[usize::from(prev.text_range().end())
                ..usize::from(token.text_range().start())];
            let rest = &file.text[usize::from(token.text_range().end())..];
            let ends_line = rest
                .split(['\n', '\r'])
                .next()
                .is_some_and(|r| r.trim_matches([' ', '\t']).is_empty());
            if after.contains(&prev.text())
                && is_code(&prev, file.grammar)
                && !between.contains(['\n', '\r'])
                && ends_line
            {
                ctx.report(token.text_range(), "a block comment after an opening token");
            }
        }
    }
}

rule! {
    pub NoEmptyComment {
        id: "no-empty-comment",
        category: Style,
        default: Off,
        description: "Reports a comment with no text. An empty block comment (`/**/`) is reported \
              wherever it is. An empty line comment is reported only when it begins or ends a \
              run of comment lines, because a bare `//` between two comment lines separates \
              paragraphs; the option `separators` reports those too.",
        why: "An empty comment says nothing: it is a leftover of a deleted comment or of an \
              unfinished one, and a reader stops to look for the meaning that is not there.\n\
              To fix, write the text or delete the comment.",
        example: "// ----\n//\nint x;   // the empty comment above is reported",
        options: [OptionDecl {
            name: "separators",
            default: Opt::Bool(false),
            check: Check::Any,
            description: "Also report an empty line comment between two comments.",
        }],
    }

    fn check_file(&self, file: &FileContext<'_>, ctx: &mut RuleContext<'_>) {
        let comment = &file.grammar.comments;
        for token in comments(file) {
            let text = token.text();
            let (empty, block) = match (comment.line.as_deref(), &comment.block) {
                (Some(line), _) if text.starts_with(line) => {
                    (text[line.len()..].trim().is_empty(), false)
                }
                (_, Some((open, close)))
                    if text.len() >= open.len() + close.len()
                        && text.starts_with(open.as_str())
                        && text.ends_with(close.as_str()) =>
                {
                    (
                        text[open.len()..text.len() - close.len()].trim().is_empty(),
                        true,
                    )
                }
                _ => continue,
            };
            if !empty {
                continue;
            }
            if block
                || ctx.options.bool("separators")
                || !(has_neighbour(&token, file.grammar, false)
                    && has_neighbour(&token, file.grammar, true))
            {
                ctx.report(token.text_range(), "the comment has no text");
            }
        }
    }
}
