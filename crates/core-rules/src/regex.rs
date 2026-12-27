//! Regexes of rules, compiled when first used and for ASCII text first.
//!
//! concept: none (helper: rule regex cache)

use crate::plain::Plain;
use regex_automata::meta;
use regex_automata::util::syntax;
use regex_syntax::ParserBuilder;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// The words of a pattern that is only literal text, alone or split by `|` (`proto3`, `a|b`);
/// nothing for a pattern with other syntax, or with an empty alternative.
fn literal_words(source: &str) -> Vec<String> {
    const SYNTAX: &str = "\\.+*?()[]{}^$#&-~";
    if source.is_empty() || source.contains(|c: char| SYNTAX.contains(c)) {
        return Vec::new();
    }
    let mut words = source.split('|').map(str::to_string);
    let all: Vec<String> = words.by_ref().collect();
    if all.iter().any(String::is_empty) {
        Vec::new()
    } else {
        all
    }
}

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
    /// The pattern is literal text and blanks: ASCII text is matched with no automaton.
    plain: OnceLock<Option<Plain>>,
    is_plain: bool,
    /// `None` inside: the pattern needs Unicode.
    ascii: OnceLock<Option<meta::Regex>>,
    /// `None` inside: the full form exceeds the regex size limit.
    full: OnceLock<Option<meta::Regex>>,
    local: OnceLock<bool>,
    /// Built with the capture engines only ([`Re::lazy_lean`]).
    lean: bool,
    /// The pattern is literal words, alone or split by `|`: the text holds one of them (no
    /// automaton is built). Empty when the pattern has other syntax.
    literals: Vec<String>,
}

impl Re {
    /// Compiles the ASCII form now (or the full one, when the pattern needs Unicode), which
    /// checks the syntax. A counted repetition of more than a literal (`\w{n,m}`) is the way to
    /// multiply a Unicode class past the regex size limit, so such a pattern is built in full
    /// too, and an error here says it is too large. Any other pattern whose full form turns out
    /// too large on first use matches non-ASCII text with its ASCII form instead of failing.
    pub fn new(source: &str) -> Result<Re, String> {
        let re = Self::unbuilt(source);
        if re.is_plain {
            return Ok(re);
        }
        if re.literals.is_empty() && (re.ascii().is_none() || counts_more_than_a_literal(source)) {
            let full = build(source, true, false)?;
            re.full.get_or_init(|| Some(full));
        }
        Ok(re)
    }

    /// Checks the syntax only; the automata are built on the first [`Re::is_match`]. For regexes
    /// that may never be used.
    pub fn lazy(source: &str) -> Result<Re, String> {
        let re = Self::unbuilt(source);
        if re.is_plain {
            return Ok(re);
        }
        // A pattern valid without Unicode is valid with it; this skips the Unicode class tables.
        let plain = ParserBuilder::new()
            .unicode(false)
            .utf8(false)
            .build()
            .parse(source);
        if plain.is_err() {
            build(source, true, false)?;
        }
        Ok(re)
    }

    /// [`Re::lazy`] for a regex that runs a few times, to read its groups (a fix): its automata
    /// are built without the lazy DFA, which costs more to build than such a run saves.
    pub fn lazy_lean(source: &str) -> Result<Re, String> {
        let mut re = Self::lazy(source)?;
        re.lean = true;
        Ok(re)
    }

    /// Neither checked nor built: the automata are built on the first [`Re::is_match`], and a
    /// pattern that does not parse matches nothing. For the regexes of files a test reads.
    pub fn unchecked(source: &str) -> Re {
        Self::unbuilt(source)
    }

    fn unbuilt(source: &str) -> Re {
        Re {
            literals: literal_words(source),
            source: source.into(),
            plain: OnceLock::new(),
            is_plain: Plain::is_plain(source),
            ascii: OnceLock::new(),
            full: OnceLock::new(),
            local: OnceLock::new(),
            lean: false,
        }
    }

    fn plain(&self) -> Option<&Plain> {
        if !self.is_plain {
            return None;
        }
        self.plain
            .get_or_init(|| Plain::parse(&self.source))
            .as_ref()
    }

    fn ascii(&self) -> Option<&meta::Regex> {
        self.ascii
            .get_or_init(|| build(&self.source, false, self.lean).ok())
            .as_ref()
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.is_match_in(text, false)
    }

    /// Does a match in a part of a text imply a match in the whole text? False for a pattern with
    /// an anchor or a word boundary (`^`, `$`, `\b`), which look at what is around the match.
    /// Read from the text of the pattern (a `^` or `$` inside a class counts too), as parsing
    /// again would cost more than the answer saves.
    pub fn is_local(&self) -> bool {
        *self.local.get_or_init(|| {
            let b = self.source.as_bytes();
            let mut i = 0;
            while i < b.len() {
                match b[i] {
                    b'\\' => {
                        if matches!(b.get(i + 1), Some(b'b' | b'B' | b'A' | b'z' | b'<' | b'>')) {
                            return false;
                        }
                        i += 1;
                    }
                    b'$' => return false,
                    b'^' if i == 0 || b[i - 1] != b'[' => return false,
                    _ => {}
                }
                i += 1;
            }
            true
        })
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
                .get_or_init(|| build(&self.source, true, self.lean).ok())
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
        if !self.literals.is_empty() {
            return self
                .literals
                .iter()
                .any(|w| text.contains(w.as_str()))
                .then(Vec::new);
        }
        if (in_ascii_file || text.len() <= ASCII_LIMIT && text.is_ascii())
            && let Some(re) = self.ascii()
        {
            return spans(re, text);
        }
        match self
            .full
            .get_or_init(|| build(&self.source, true, self.lean).ok())
        {
            Some(full) => spans(full, text),
            None => spans(self.ascii()?, text),
        }
    }

    /// The end of the first match, with the text handling of [`Re::is_match_in`]; no captures are built.
    pub fn match_end_in(&self, text: &str, in_ascii_file: bool) -> Option<usize> {
        if !self.literals.is_empty() {
            return self
                .literals
                .iter()
                .filter_map(|w| text.find(w.as_str()).map(|i| i + w.len()))
                .min();
        }
        if (in_ascii_file || text.len() <= ASCII_LIMIT && text.is_ascii())
            && let Some(re) = self.ascii()
        {
            return re.find(text).map(|m| m.end());
        }
        match self
            .full
            .get_or_init(|| build(&self.source, true, self.lean).ok())
        {
            Some(full) => full.find(text),
            None => self.ascii()?.find(text),
        }
        .map(|m| m.end())
    }

    /// Appends to `out` every byte offset in `text` (when `ascii` says it is ASCII) where a match starts (overlapping
    /// matches included, in order). False (and `out` as it was) when there are more than `limit`
    /// of them or the pattern is not [plain](crate::plain): finding every start with an automaton
    /// costs more than the nodes it would spare. Also false for a literal word list, which
    /// `is_match_in` already tests as substrings.
    pub fn starts(
        &self,
        text: &str,
        limit: usize,
        ascii: &mut dyn FnMut() -> bool,
        out: &mut Vec<u32>,
    ) -> bool {
        if !self.literals.is_empty() || !self.is_plain || !ascii() {
            return false;
        }
        self.plain()
            .is_some_and(|plain| plain.starts(text, limit, out))
    }

    /// The form that matches `text`: the ASCII one for ASCII text, else the full one.
    fn form(&self, text: &str) -> &meta::Regex {
        if text.is_ascii()
            && let Some(re) = self.ascii()
        {
            return re;
        }
        self.full
            .get_or_init(|| build(&self.source, true, self.lean).ok())
            .as_ref()
            .or_else(|| self.ascii())
            .expect("a pattern that was checked builds in one form")
    }

    /// The matches of the pattern in `text`, for a pattern of the code that finds every match.
    pub fn find_iter<'r, 'h>(&'r self, text: &'h str) -> meta::FindMatches<'r, 'h> {
        self.form(text).find_iter(text)
    }

    /// The matches of the pattern in `text` with their groups.
    pub fn captures_iter<'r, 'h>(&'r self, text: &'h str) -> meta::CapturesMatches<'r, 'h> {
        self.form(text).captures_iter(text)
    }

    /// [`Re::is_match`] on text that is a part of a file known to be ASCII (`in_ascii_file`), so
    /// that it need not be scanned.
    pub fn is_match_in(&self, text: &str, in_ascii_file: bool) -> bool {
        if !self.literals.is_empty() {
            return self.literals.iter().any(|w| text.contains(w.as_str()));
        }
        // Long text goes to the full regex: scanning it for ASCII would cost more than an
        // anchored match.
        if in_ascii_file || text.len() <= ASCII_LIMIT && text.is_ascii() {
            if let Some(plain) = self.plain() {
                return plain.is_match(text);
            }
            if let Some(re) = self.ascii() {
                return re.is_match(text);
            }
        }
        // The syntax was checked; only the size limit can fail here.
        match self
            .full
            .get_or_init(|| build(&self.source, true, self.lean).ok())
        {
            Some(full) => full.is_match(text),
            None => self.ascii().is_some_and(|re| re.is_match(text)),
        }
    }
}

/// A regex with the Unicode syntax and captures, for patterns of the code (not of users) that
/// need `find_iter`/`captures`; built like [`Re`]'s full form.
pub type Meta = meta::Regex;

/// Builds a [`Meta`]. Every regex of the workspace is built here (`clippy.toml` forbids
/// `regex::Regex::new`).
pub fn meta_regex(source: &str) -> Result<Meta, String> {
    build(source, true, false)
}

/// Builds with `regex-automata` directly, the full DFA off: another crate of the build
/// (`fancy-regex`) turns that engine on for every regex, which costs construction time, and with
/// it a pattern such as `(?:^|\s)\([^()]*\)\[[^\]]*\]` fails to match without Unicode.
fn build(source: &str, unicode: bool, lean: bool) -> Result<meta::Regex, String> {
    let config = meta::Config::new().dfa(false);
    // Only the capture engines: the lazy DFA and the one-pass table cost more to build than a
    // regex that runs a few times needs (a fix reads its groups on a handful of texts).
    let config = if lean {
        config.hybrid(false).onepass(false)
    } else {
        config
    };
    meta::Regex::builder()
        .configure(config)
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

    /// The iterators read ASCII text with the ASCII form and other text with the Unicode one: `\w`
    /// matches `é` only in the second.
    #[test]
    fn iterators_pick_the_form_by_the_text() {
        let re = Re::new(r"(\w+)=").unwrap();
        let ascii: Vec<_> = re.find_iter("ab=1 cd=2").map(|m| m.range()).collect();
        assert_eq!(ascii, [0..3, 5..8]);
        let word = |t| {
            re.captures_iter(t)
                .next()
                .and_then(|c| c.get_group(1))
                .map(|g| g.range())
        };
        assert_eq!(word("é=1"), Some(0..2));
        assert_eq!(word("x=1"), Some(0..1));
    }

    /// A pattern with no regex syntax is a substring test: no automaton is built.
    #[test]
    fn a_literal_pattern_is_a_substring_test() {
        let re = Re::new("proto3 =").unwrap();
        assert!(re.is_match("syntax proto3 = x"));
        assert!(!re.is_match("syntax proto2 = x"));
        assert_eq!(re.match_end_in("a proto3 = b", false), Some(10));
        assert!(re.groups_in("proto3 =", true).is_some());
        assert!(!Re::new("a.c").unwrap().is_match("abbc"));
        let any = Re::new("1|b").unwrap();
        assert!(any.is_match("x1") && any.is_match("ab") && !any.is_match("xyz"));
        assert_eq!(any.match_end_in("ab1", false), Some(2));
    }

    /// `starts` lists every start, overlapping ones too, for a plain pattern and an automaton one,
    /// and gives up past the limit.
    #[test]
    fn starts_lists_overlapping_matches() {
        assert!(
            !Re::new("a{2}")
                .unwrap()
                .starts("aa", 9, &mut || true, &mut Vec::new())
        );
        {
            let pattern = "a\\s+a";
            let re = Re::new(pattern).unwrap();
            let mut out = Vec::new();
            assert!(
                re.starts("a a ab a  a", 9, &mut || true, &mut out),
                "{pattern}"
            );
            assert_eq!(out, [0, 2, 7], "{pattern}");
            let mut out = vec![7];
            assert!(
                !re.starts("a a ab a  a", 2, &mut || true, &mut out),
                "{pattern}"
            );
            assert_eq!(out, [7], "{pattern}");
        }
    }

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

    /// A pattern with an anchor or a word boundary may match a part of a text and not the whole.
    #[test]
    fn a_pattern_is_local_without_anchors_and_boundaries() {
        for local in [
            r"%cd%",
            r"[^\x00-\x7F]",
            r"(?i)-ExecutionPolicy\s+Bypass",
            r"a\^b",
        ] {
            assert!(Re::unchecked(local).is_local(), "{local}");
        }
        for anchored in [r"^a", r"a$", r"\bnull\b", r"x\B", r"\Aa", r"a\z", r"(?m)^a"] {
            assert!(!Re::unchecked(anchored).is_local(), "{anchored}");
        }
    }

    #[test]
    fn a_cache_matches_whole_text_with_or_without_case() {
        let cache = super::RegexCache::default();
        assert!(cache.is_whole_match("ubuntu-.*", "UBUNTU-latest", true));
        assert!(!cache.is_whole_match("ubuntu", "ubuntu-latest", true));
        assert!(!super::RegexCache::default().is_whole_match("ubuntu", "UBUNTU", false));
        assert!(!cache.is_match(r"\b\B", "x"));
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
