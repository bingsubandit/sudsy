//! Regexes of rules, compiled when first used and for ASCII text first.
//!
//! concept: none (helper: rule regex cache)

use regex_automata::meta;
use regex_automata::util::syntax;
use regex_syntax::ParserBuilder;
use regex_syntax::hir::literal::{ExtractKind, Extractor};
use regex_syntax::hir::{Capture, Hir, HirKind, Repetition};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// The regex that matches nothing: the default of a `regex` option that is off.
const NEVER: &str = r"\b\B";

/// The longest text checked for ASCII (and so matched by the ASCII form).
const ASCII_LIMIT: usize = 1024;

/// A regex that costs little until it matches something. Unicode classes (`\s`, `\w`, `.`,
/// `[^x]`) build large automata, and on ASCII text they match what their ASCII forms match, so
/// ASCII text goes to a regex compiled without Unicode (a fifth of the cost); other text, and
/// a pattern that needs Unicode (`\p{L}`), to the full regex. The answers are the same.
#[derive(Debug)]
pub struct Re {
    source: String,
    /// `None` inside: the pattern needs Unicode.
    ascii: OnceLock<Option<meta::Regex>>,
    /// `None` inside: the full form exceeds the regex size limit.
    full: OnceLock<Option<meta::Regex>>,
}

impl Re {
    /// Compiles the ASCII form now (or the full one, when the pattern needs Unicode), which
    /// checks the syntax. A counted repetition of more than a literal (`\w{n,m}`) is the way to
    /// multiply a Unicode class past the regex size limit, so such a pattern is built in full
    /// too, and an error here says it is too large. Any other pattern whose full form turns out
    /// too large on first use matches non-ASCII text with its ASCII form instead of failing.
    pub fn new(source: &str) -> Result<Re, String> {
        let re = Self::unbuilt(source);
        if re.ascii().is_none() || counts_more_than_a_literal(source) {
            let full = build(source, true)?;
            re.full.get_or_init(|| Some(full));
        }
        Ok(re)
    }

    /// Checks the syntax only; the automata are built on the first [`Re::is_match`]. For regexes
    /// that may never be used.
    pub fn lazy(source: &str) -> Result<Re, String> {
        let re = Self::unbuilt(source);
        // A pattern valid without Unicode is valid with it; this skips the Unicode class tables.
        let plain = ParserBuilder::new()
            .unicode(false)
            .utf8(false)
            .build()
            .parse(source);
        if plain.is_err() {
            build(source, true)?;
        }
        Ok(re)
    }

    /// Neither checked nor built: the automata are built on the first [`Re::is_match`], and a
    /// pattern that does not parse matches nothing. For the regexes of files a test reads.
    pub fn unchecked(source: &str) -> Re {
        Self::unbuilt(source)
    }

    fn unbuilt(source: &str) -> Re {
        Re {
            source: source.into(),
            ascii: OnceLock::new(),
            full: OnceLock::new(),
        }
    }

    fn ascii(&self) -> Option<&meta::Regex> {
        self.ascii
            .get_or_init(|| build(&self.source, false).ok())
            .as_ref()
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.is_match_in(text, false)
    }

    /// The name of each capture group 1.. (empty for an unnamed one), or nothing when no group
    /// is named: `(?<NAME>...)` is how a rule captures.
    pub fn groups(&self) -> Vec<String> {
        if !self.source.contains("(?<") && !self.source.contains("(?P<") {
            return Vec::new(); // no named group: most regexes have none
        }
        let names: Vec<Option<String>> = match self.ascii() {
            Some(re) => re
                .group_info()
                .pattern_names(regex_automata::PatternID::ZERO)
                .map(|n| n.map(String::from))
                .collect(),
            None => self
                .full
                .get_or_init(|| build(&self.source, true).ok())
                .iter()
                .flat_map(|re| {
                    re.group_info()
                        .pattern_names(regex_automata::PatternID::ZERO)
                        .map(|n| n.map(String::from))
                })
                .collect(),
        };
        let names: Vec<String> = names
            .into_iter()
            .skip(1)
            .map(Option::unwrap_or_default)
            .collect();
        // Only named groups are captures; the rest of the regexes are matched as before.
        if names.iter().all(String::is_empty) {
            Vec::new()
        } else {
            names
        }
    }

    /// The byte span of each group 1.. (`None`: the group did not take part) of the first match.
    /// Same text handling as [`Re::is_match_in`].
    pub fn groups_in(
        &self,
        text: &str,
        in_ascii_file: bool,
    ) -> Option<Vec<Option<(usize, usize)>>> {
        if (in_ascii_file || text.len() <= ASCII_LIMIT && text.is_ascii())
            && let Some(re) = self.ascii()
        {
            return spans(re, text);
        }
        match self.full.get_or_init(|| build(&self.source, true).ok()) {
            Some(full) => spans(full, text),
            None => spans(self.ascii()?, text),
        }
    }

    /// [`Re::is_match`] on text that is a part of a file known to be ASCII (`in_ascii_file`), so
    /// that it need not be scanned.
    pub fn is_match_in(&self, text: &str, in_ascii_file: bool) -> bool {
        // Long text goes to the full regex: scanning it for ASCII would cost more than an
        // anchored match.
        if (in_ascii_file || text.len() <= ASCII_LIMIT && text.is_ascii())
            && let Some(re) = self.ascii()
        {
            return re.is_match(text);
        }
        // The syntax was checked; only the size limit can fail here.
        match self.full.get_or_init(|| build(&self.source, true).ok()) {
            Some(full) => full.is_match(text),
            None => self.ascii().is_some_and(|re| re.is_match(text)),
        }
    }
}

/// A necessary condition of a regex that is matched on parts of a file: the regex with its
/// look-arounds (`^`, `$`, `\b`) taken out, which matches wherever the original does. A text it
/// does not match holds no match of the original in any part, and a part that overlaps none of
/// its matches (leftmost, one after the other) holds none either. It runs for ASCII text only
/// (the form without Unicode): any other text, a pattern that needs Unicode and one that can
/// match the empty text pass. It lets a rule skip a file, or a node, without matching it.
#[derive(Debug)]
pub struct Required {
    source: String,
    /// The relaxed regex, and whether its matches start with a literal (then finding all of them
    /// is a fast scan). Only a pattern that starts with a literal or is one class is kept.
    re: OnceLock<Option<(meta::Regex, bool)>>,
}

impl Required {
    pub fn new(source: &str) -> Required {
        Required {
            source: source.into(),
            re: OnceLock::new(),
        }
    }

    /// The relaxed regex, when it can be used on `text`.
    fn on(&self, text: &str) -> Option<&(meta::Regex, bool)> {
        let re = self.re.get_or_init(|| {
            let hir = ParserBuilder::new()
                .unicode(false)
                .utf8(false)
                .build()
                .parse(&self.source)
                .ok()?;
            let hir = without_looks(hir);
            if hir.properties().minimum_len() == Some(0) {
                return None;
            }
            let literal = Extractor::new()
                .kind(ExtractKind::Prefix)
                .extract(&hir)
                .min_literal_len()
                .is_some_and(|n| n >= 2);
            // Any other pattern (a repeat of a class first) is slow to search for in a big text.
            if !literal && !matches!(hir.kind(), HirKind::Class(_)) {
                return None;
            }
            let re = meta::Builder::new()
                .configure(meta::Config::new().dfa(false))
                .build_from_hir(&hir)
                .ok()?;
            Some((re, literal))
        });
        re.as_ref().filter(|_| text.is_ascii())
    }

    /// Can the regex match somewhere in `text` (a whole file)?
    pub fn holds_in(&self, text: &str) -> bool {
        self.on(text).is_none_or(|(re, _)| re.is_match(text))
    }

    /// The `(start, end)` of each match of the relaxed regex in `text`, in order; `None` when it
    /// cannot tell.
    pub fn spans(&self, text: &str) -> Option<Vec<(u32, u32)>> {
        let (re, literal) = self.on(text)?;
        if !literal {
            return None;
        }
        Some(
            re.find_iter(text)
                .map(|m| (m.start() as u32, m.end() as u32))
                .collect(),
        )
    }
}

/// `hir` with every look-around replaced by the empty match.
fn without_looks(hir: Hir) -> Hir {
    let all = |v: Vec<Hir>| v.into_iter().map(without_looks).collect::<Vec<_>>();
    match hir.into_kind() {
        HirKind::Empty | HirKind::Look(_) => Hir::empty(),
        HirKind::Literal(l) => Hir::literal(l.0),
        HirKind::Class(c) => Hir::class(c),
        HirKind::Repetition(r) => Hir::repetition(Repetition {
            sub: Box::new(without_looks(*r.sub)),
            ..r
        }),
        HirKind::Capture(c) => Hir::capture(Capture {
            sub: Box::new(without_looks(*c.sub)),
            ..c
        }),
        HirKind::Concat(v) => Hir::concat(all(v)),
        HirKind::Alternation(v) => Hir::alternation(all(v)),
    }
}

/// A regex with the Unicode syntax and captures, for patterns of the code (not of users) that
/// need `find_iter`/`captures`; built like [`Re`]'s full form.
pub type Meta = meta::Regex;

/// Builds a [`Meta`]. Every regex of the workspace is built here (`clippy.toml` forbids
/// `regex::Regex::new`).
pub fn meta_regex(source: &str) -> Result<Meta, String> {
    build(source, true)
}

/// Builds with `regex-automata` directly, the full DFA off: another crate of the build
/// (`fancy-regex`) turns that engine on for every regex, which costs construction time, and with
/// it a pattern such as `(?:^|\s)\([^()]*\)\[[^\]]*\]` fails to match without Unicode.
fn build(source: &str, unicode: bool) -> Result<meta::Regex, String> {
    meta::Regex::builder()
        .configure(meta::Config::new().dfa(false).auto_prefilter(false))
        .syntax(syntax::Config::new().unicode(unicode).utf8(unicode))
        .build(source)
        .map_err(|e| e.to_string())
}

/// The byte span of each group 1.. of the first match of `re` in `text`.
fn spans(re: &meta::Regex, text: &str) -> Option<Vec<Option<(usize, usize)>>> {
    let mut caps = re.create_captures();
    re.captures(text, &mut caps);
    if !caps.is_match() {
        return None;
    }
    Some(
        (1..caps.group_len())
            .map(|i| caps.get_group(i).map(|s| (s.start, s.end)))
            .collect(),
    )
}

/// Whether the pattern counts a repetition (`{n`) of a class, group or `.` (a literal repeats
/// cheaply). Read from the text, as parsing again would cost more than it saves.
fn counts_more_than_a_literal(source: &str) -> bool {
    let b = source.as_bytes();
    (1..b.len()).any(|i| {
        let escapes = b[..i - 1].iter().rev().take_while(|&&c| c == b'\\').count();
        b[i] == b'{'
            && b.get(i + 1).is_some_and(u8::is_ascii_digit)
            && match b[i - 1] {
                b']' | b')' | b'}' | b'.' => escapes % 2 == 0,
                b'w' | b'W' | b's' | b'S' | b'd' | b'D' => escapes % 2 == 1,
                _ => false,
            }
    })
}

#[cfg(test)]
mod tests {
    use super::Re;

    /// Both paths give what `regex::Regex` gives, on ASCII and other text, for patterns that
    /// compile without Unicode and ones that need it.
    #[test]
    #[allow(clippy::disallowed_methods)] // the oracle
    fn agrees_with_the_unicode_regex() {
        let patterns = [
            r"^\s*\w+\s*=",
            r"\S+\b",
            r"^[^=]*\bconst\b",
            r"(?i)^k.s$",
            r"^.{3}$",
            r"\p{L}+",
            r"[é。]",
            // Wrong without Unicode when the full DFA is on (see `Re::ascii`).
            r"(?:^|\s)\([^()]*\)\[[^\]]*\]",
        ];
        let texts = [
            "a = 1",
            "  \u{a0}x=",
            "const x",
            "K\u{212a}s",
            "é。é",
            "日本語",
            "",
            "ab\n",
            "(a)[b] x",
        ];
        for pattern in patterns {
            let re = Re::new(pattern).unwrap();
            let lazy = Re::lazy(pattern).unwrap();
            let full = regex::Regex::new(pattern).unwrap();
            for text in texts {
                let want = full.is_match(text);
                assert_eq!(re.is_match(text), want, "{pattern} on {text:?}");
                assert_eq!(lazy.is_match(text), want, "lazy {pattern} on {text:?}");
            }
        }
        assert!(Re::new("(").is_err() && Re::lazy("(").is_err());
    }

    #[test]
    fn a_cache_matches_whole_text_with_or_without_case() {
        let cache = super::RegexCache::default();
        assert!(cache.is_whole_match("ubuntu-.*", "UBUNTU-latest", true));
        assert!(!cache.is_whole_match("ubuntu", "ubuntu-latest", true));
        assert!(!super::RegexCache::default().is_whole_match("ubuntu", "UBUNTU", false));
        assert!(!cache.is_match(r"\b\B", "x"));
    }

    /// `Required` never says no to a text that holds a match of the pattern at any place.
    #[test]
    fn required_is_a_necessary_condition() {
        let r = super::Required::new(r"(?i)^shift\b");
        assert!(r.holds_in("echo a\n  SHIFT\n"));
        assert!(!r.holds_in("echo a\n"));
        assert!(super::Required::new(r"[^\x00-\x7F]").holds_in("caf\u{e9}"));
        assert!(!super::Required::new(r"[^\x00-\x7F]").holds_in("cafe"));
        assert!(super::Required::new(r"\p{L}").holds_in("1"));
        // Matches are found for a pattern that starts with a literal; a part overlaps one or not.
        let r = super::Required::new(r"(?i)%cd%");
        assert_eq!(r.spans("a %CD% b %cd%"), Some(vec![(2, 6), (9, 13)]));
        assert_eq!(super::Required::new(r"\w+\s*=").spans("a = 1"), None);
        assert_eq!(super::Required::new(r"^").spans("a"), None);
    }

    /// A pattern whose Unicode form is over the size limit is an error from `new`, not a panic
    /// on non-ASCII text.
    #[test]
    fn a_pattern_too_large_for_unicode_is_an_error() {
        assert!(Re::new(r"\w{1000}\w{1000}\w{1000}").is_err());
        assert!(Re::new(r"\w{3}").is_ok());
    }
}

/// Regexes compiled once for each source text they take.
#[derive(Default)]
pub struct RegexCache(Mutex<HashMap<String, Option<Arc<Re>>>>);

impl std::fmt::Debug for RegexCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RegexCache")
    }
}

impl RegexCache {
    pub fn is_match(&self, source: &str, text: &str) -> bool {
        self.is_match_in(source, text, false)
    }

    /// [`RegexCache::is_match`] on text that is a part of a file known to be ASCII
    /// (`in_ascii_file`): the ASCII form of the regex serves any length of it.
    pub fn is_match_in(&self, source: &str, text: &str, in_ascii_file: bool) -> bool {
        if source == NEVER {
            return false; // the default of an option that is off: nothing to build
        }
        self.get(source, || source.to_string())
            .is_some_and(|re| re.is_match_in(text, in_ascii_file))
    }

    /// Does `pattern` match all of `text` (ignoring case when `ignore_case`)? One cache serves one
    /// kind of question: the regex of a pattern is built once, on the first question.
    pub fn is_whole_match(&self, pattern: &str, text: &str, ignore_case: bool) -> bool {
        self.get(pattern, || match ignore_case {
            true => format!("^(?i:(?:{pattern}))$"),
            false => format!("^(?:{pattern})$"),
        })
        .is_some_and(|re| re.is_match(text))
    }

    fn get(&self, key: &str, source: impl FnOnce() -> String) -> Option<Arc<Re>> {
        let mut cache = self.0.lock().unwrap();
        match cache.get(key) {
            Some(re) => re.clone(),
            None => {
                let re = Re::new(&source()).ok().map(Arc::new);
                cache.insert(key.to_string(), re.clone());
                re
            }
        }
    }
}
