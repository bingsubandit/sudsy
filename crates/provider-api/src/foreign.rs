//! Files of another dialect or a template language (Flow in JavaScript, zsh in `.sh`, Jinja in
//! HTML or SQL, Python 2): a language lists the `kind` of such a file and the patterns that
//! mark it (`foreign:` in `lang.yaml`). A file that matches and does not parse is left untouched
//! by every command and counted in one summary line per kind.
//!
//! concept: none (infrastructure: foreign dialects)

use regex::Regex;
use std::sync::OnceLock;

/// One kind of foreign file of a language.
pub struct Foreign {
    /// What the summary calls the files (`Flow`).
    pub kind: &'static str,
    /// Why they are skipped (`Flow is not supported`).
    pub reason: &'static str,
    patterns: &'static [&'static str],
    /// The patterns as one expression, compiled when the first file needs it.
    regex: OnceLock<Option<Regex>>,
}

impl Foreign {
    pub fn new(
        kind: &'static str,
        reason: &'static str,
        patterns: &'static [&'static str],
    ) -> Self {
        Foreign {
            kind,
            reason,
            patterns,
            regex: OnceLock::new(),
        }
    }

    /// Whether the text has one of the marks. A pattern that does not compile never matches.
    pub fn matches(&self, text: &str) -> bool {
        self.regex
            .get_or_init(|| Regex::new(&self.patterns.join("|")).ok())
            .as_ref()
            .is_some_and(|r| r.is_match(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_pattern_marks_the_file() {
        let row = Foreign::new("T", "t", &[r"@flow\b", r"(?m)^#!.*zsh"]);
        assert!(row.matches("// @flow\n"));
        assert!(row.matches("a\n#!/bin/zsh\n"));
        assert!(!row.matches("// @flowing\n"));
    }
}
