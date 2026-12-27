//! The shared test helper: every formatter test, in every language crate, goes through
//! [`check`], which enforces the four automatic checks of docs/ai/development/testing.md that
//! concern formatting: lossless round-trip, unchanged meaning, idempotency, and (here) that no
//! comment was lost or reordered.
//!
//! concept: none (test harness)

use crate::safety::equal_with_line_comments;
use core_syntax::{Grammar, SyntaxElement, SyntaxNode, print};

/// What a language provides to be tested.
pub trait Subject {
    fn grammar(&self) -> &Grammar;
    /// `Err` with a message when the text has parse errors.
    fn parse(&self, text: &str) -> Result<SyntaxNode, String>;
    fn format(&self, text: &str) -> Result<String, String>;
    /// The input as the formatter reads it once an option that reorders code has run (C#
    /// `sort_usings`); the meaning and comment checks compare the output with this.
    fn rewritten(&self, input: &str) -> String {
        input.to_string()
    }
    /// Whether code the parse leaves out (C# disabled `#if` text) must come out unchanged. False
    /// when an option formats that code from other parses.
    fn keeps_verbatim_trivia(&self) -> bool {
        true
    }
    /// Whether a one-line block comment may come out as a line comment
    /// (`single_block_comment_as_line`).
    fn block_as_line(&self) -> bool {
        false
    }
    /// Whether the printer may cut runs of blank lines inside a comment
    /// (`NodeFormatter::cuts_blank_lines_in_comments`).
    fn cuts_blank_lines(&self) -> bool {
        false
    }
    /// Whether the printer re-spaces and wraps `//` comments (`NodeFormatter::reflows_comments`): the
    /// checks then compare their words, wherever the lines break.
    fn reflows_comments(&self) -> bool {
        false
    }
}

/// The comments of a tree, sorted (a formatter may move a comment). Structured trivia (doc comments, directives) count as one,
/// compared line by line without indentation because the printer re-indents them.
fn comments(subject: &dyn Subject, tree: &SyntaxNode) -> Vec<String> {
    let verbatim = subject.keeps_verbatim_trivia();
    let g = subject.grammar();
    let mut out = Vec::new();
    let mut walk = tree.preorder_with_tokens();
    while let Some(event) = walk.next() {
        let rowan::WalkEvent::Enter(e) = event else {
            continue;
        };
        let structured = matches!(e, SyntaxElement::Node(_));
        if g.has_tag(e.kind(), "comment") || (verbatim && g.has_tag(e.kind(), "verbatim-trivia")) {
            let text = match &e {
                SyntaxElement::Token(t) => t.text().to_string(),
                SyntaxElement::Node(n) => n.text().to_string(),
            };
            // The printer writes LF only, even inside block comments.
            let text = text.replace("\r\n", "\n");
            if subject.block_as_line()
                && !structured
                && let Some(line) = crate::safety::line_form(g, &text)
            {
                out.push(line);
                continue;
            }
            if subject.reflows_comments()
                && !structured
                && let Some(rest) = text.strip_prefix("//")
            {
                out.extend(rest.split_whitespace().map(|w| format!("//{w}")));
                continue;
            }
            // (a comment of a language that re-indents its block comments moves as a whole)
            let indentable =
                g.has_tag(e.kind(), "indentable") || g.has_tag(e.kind(), "indentable-doc");
            out.push(if structured || indentable {
                crate::safety::trimmed_lines(&text, subject.cuts_blank_lines())
            } else {
                // (the printer ends no line with a blank, also inside a block comment)
                text.lines()
                    .map(str::trim_end)
                    .collect::<Vec<_>>()
                    .join("\n")
            });
            if structured {
                walk.skip_subtree();
            }
        }
    }
    out.sort();
    out
}

/// Formats `input` and checks the result; returns it for snapshotting.
pub fn check(subject: &dyn Subject, input: &str) -> Result<String, String> {
    let g = subject.grammar();
    let before = subject.parse(input).map_err(|e| format!("input: {e}"))?;
    if print(&before) != input {
        return Err("the input tree does not print back to the input".into());
    }
    let output = subject.format(input).map_err(|e| format!("format: {e}"))?;
    let after = subject
        .parse(&output)
        .map_err(|e| format!("the output does not parse: {e}\n{output}"))?;
    if print(&after) != output {
        return Err("the output tree does not print back to the output".into());
    }
    let reference = match subject.rewritten(input) {
        text if text == input => before,
        text => subject
            .parse(&text)
            .map_err(|e| format!("rewritten input: {e}"))?,
    };
    equal_with_line_comments(
        g,
        &reference,
        &after,
        subject.reflows_comments(),
        subject.block_as_line(),
        subject.cuts_blank_lines(),
    )
    .map_err(|e| format!("meaning changed: {e}"))?;
    if comments(subject, &reference) != comments(subject, &after) {
        return Err(format!(
            "comments changed: {:?} became {:?}",
            comments(subject, &reference),
            comments(subject, &after)
        ));
    }
    let again = subject
        .format(&output)
        .map_err(|e| format!("second format: {e}"))?;
    if again != output {
        return Err(format!(
            "not idempotent:\n--- first\n{output}\n--- second\n{again}"
        ));
    }
    Ok(output)
}

/// [`check`], panicking with the reason.
#[track_caller]
pub fn assert_formats(subject: &dyn Subject, input: &str) -> String {
    match check(subject, input) {
        Ok(out) => out,
        Err(e) => panic!("{e}\n--- input\n{input}"),
    }
}
