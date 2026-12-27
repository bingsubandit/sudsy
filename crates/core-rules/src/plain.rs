//! Patterns that are only literal text and runs of blanks, matched with no automaton.
//!
//! A regex such as `(?i)-ExecutionPolicy\s+Bypass` costs an automaton build (about a million
//! instructions and a thousand allocations) before its first match, as much as the scan of a
//! large file. This reads that shape off the text of the pattern: an optional `(?i)`, a leading
//! `^` or `\b`, literal characters (also escaped punctuation and `\n`, `\t`, `\r`), `\s+` runs and a trailing `\b`.
//! Anything else is not plain and goes to the regex engine. Used for ASCII text only, where the
//! answers are the regex's.
//!
//! concept: none (helper: plain pattern matcher)

#[derive(Debug, Clone, Copy, PartialEq)]
enum Item {
    /// An ASCII byte (lowercase when the pattern folds case).
    Lit(u8),
    /// One or more blanks (`\s+`).
    Blanks,
}

/// Longer patterns are not plain.
const MAX_ITEMS: usize = 24;

#[derive(Debug)]
pub(crate) struct Plain {
    /// Inline, so a pattern costs no allocation; `len` are in use.
    items: [Item; MAX_ITEMS],
    len: u8,
    fold: bool,
    /// `^`: the match starts the text.
    anchored: bool,
    /// `\b` before the first item / after the last.
    word_start: bool,
    word_end: bool,
    overflow: bool,
    /// The rarest literal before the first run of blanks, as (its offset from the start of a
    /// match, the byte): what [`Plain::find`] scans for.
    probe: (u8, u8),
}

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// How common a byte is in text (lower is rarer), so a scan for a pattern stops at few places.
fn commonness(b: u8) -> u8 {
    match b.to_ascii_lowercase() {
        c @ b'a'..=b'z' => b"zqjxkvbwypgfmucdlhrsnioate"
            .iter()
            .position(|&l| l == c)
            .map_or(0, |i| i as u8 + 4),
        b'0'..=b'9' => 14,
        b'_' => 28,
        _ => 3,
    }
}

fn blank(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

impl Plain {
    fn last(&self) -> Option<Item> {
        self.items[..usize::from(self.len)].last().copied()
    }

    fn add(&mut self, item: Item) {
        match self.items.get_mut(usize::from(self.len)) {
            Some(slot) => {
                *slot = item;
                self.len += 1;
            }
            None => self.overflow = true,
        }
    }

    /// The plain form of `source`, `None` when it is any other pattern.
    pub(crate) fn parse(source: &str) -> Option<Plain> {
        Self::scan(source)
    }

    /// Is `source` plain?
    pub(crate) fn is_plain(source: &str) -> bool {
        Self::scan(source).is_some()
    }

    fn scan(source: &str) -> Option<Plain> {
        let (fold, rest) = match source.strip_prefix("(?i)") {
            Some(rest) => (true, rest),
            None => (false, source),
        };
        let b = rest.as_bytes();
        let mut p = Plain {
            items: [Item::Blanks; MAX_ITEMS],
            len: 0,
            fold,
            anchored: false,
            word_start: false,
            word_end: false,
            overflow: false,
            probe: (0, 0),
        };
        let mut i = 0;
        if b.first() == Some(&b'^') {
            p.anchored = true;
            i = 1;
        } else if b.starts_with(b"\\b") {
            p.word_start = true;
            i = 2;
        }
        while i < b.len() {
            let c = b[i];
            match c {
                b'\\' => match *b.get(i + 1)? {
                    b's' if b.get(i + 2) == Some(&b'+') => {
                        if p.last() == Some(Item::Blanks) {
                            return None;
                        }
                        p.add(Item::Blanks);
                        i += 3;
                        continue;
                    }
                    b'b' if i + 2 == b.len() && p.last().is_some_and(|l| l != Item::Blanks) => {
                        p.word_end = true;
                        i += 2;
                        continue;
                    }
                    e @ (b'n' | b't' | b'r') => {
                        // after `\s+` a blank literal needs the regex's backtracking
                        if p.last() == Some(Item::Blanks) {
                            return None;
                        }
                        p.add(Item::Lit(match e {
                            b'n' => b'\n',
                            b't' => b'\t',
                            _ => b'\r',
                        }));
                        i += 2;
                        continue;
                    }
                    e if e.is_ascii_punctuation() => {
                        p.add(Item::Lit(e));
                        i += 2;
                        continue;
                    }
                    _ => return None,
                },
                b'.' | b'[' | b']' | b'(' | b')' | b'{' | b'}' | b'*' | b'+' | b'?' | b'|'
                | b'^' | b'$' => return None,
                c if !c.is_ascii() || c.is_ascii_control() || blank(c) => return None,
                c => p.add(Item::Lit(if fold { c.to_ascii_lowercase() } else { c })),
            }
            i += 1;
        }
        let mut best = u8::MAX;
        for (i, item) in p.items[..usize::from(p.len)].iter().enumerate() {
            let Item::Lit(c) = *item else { break };
            if commonness(c) < best {
                best = commonness(c);
                p.probe = (i as u8, c);
            }
        }
        (!p.overflow && p.items[0] != Item::Blanks && p.len > 0).then_some(p)
    }

    /// The end of a match that starts at `at` in `t`.
    fn match_at(&self, t: &[u8], at: usize) -> bool {
        if self.word_start && (at > 0 && word(t[at - 1])) == t.get(at).copied().is_some_and(word) {
            return false;
        }
        let mut p = at;
        for item in &self.items[..usize::from(self.len)] {
            match *item {
                Item::Lit(want) => {
                    let Some(&got) = t.get(p) else { return false };
                    let got = if self.fold {
                        got.to_ascii_lowercase()
                    } else {
                        got
                    };
                    if got != want {
                        return false;
                    }
                    p += 1;
                }
                Item::Blanks => {
                    let n = t[p.min(t.len())..]
                        .iter()
                        .take_while(|&&c| blank(c))
                        .count();
                    if n == 0 {
                        return false;
                    }
                    p += n;
                }
            }
        }
        // `\b` after a literal that ends in a word character wants a non-word character next.
        !self.word_end || word(t[p - 1]) != t.get(p).copied().is_some_and(word)
    }

    /// The first start of a match at or after `from`.
    fn find(&self, t: &[u8], from: usize) -> Option<usize> {
        if self.anchored {
            return (from == 0 && self.match_at(t, 0)).then_some(0);
        }
        let (offset, probe) = self.probe;
        let offset = usize::from(offset);
        let mut at = from + offset;
        while at < t.len() {
            let next = if self.fold && probe.is_ascii_alphabetic() {
                memchr::memchr2(probe, probe.to_ascii_uppercase(), &t[at..])
            } else {
                memchr::memchr(probe, &t[at..])
            }?;
            at += next;
            if self.match_at(t, at - offset) {
                return Some(at - offset);
            }
            at += 1;
        }
        None
    }

    pub(crate) fn is_match(&self, text: &str) -> bool {
        self.find(text.as_bytes(), 0).is_some()
    }

    /// Appends every start of a match (overlapping ones too) to `out`, up to `limit`; false (and
    /// `out` as it was) past it.
    pub(crate) fn starts(&self, text: &str, limit: usize, out: &mut Vec<u32>) -> bool {
        let t = text.as_bytes();
        let base = out.len();
        let mut at = 0;
        while let Some(s) = self.find(t, at) {
            if out.len() - base == limit {
                out.truncate(base);
                return false;
            }
            out.push(s as u32);
            at = s + 1;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::Plain;

    #[test]
    fn plain_patterns_match_like_the_regex() {
        let cases: &[(&str, &[&str])] = &[
            (
                r"(?i)-ExecutionPolicy\s+Bypass",
                &[
                    "powershell -executionpolicy  Bypass",
                    "-ExecutionPolicy\n\tbypass",
                    "-ExecutionPolicyBypass",
                    "x",
                ],
            ),
            (r"(?i)%cd%", &["set a=%CD%", "%c%d%", "%cd"]),
            (
                r"(?i)^shift\b",
                &["shift", "SHIFT /1", "shifts", " shift", "xshift"],
            ),
            (
                r"\bfoo\.bar",
                &["foo.bar", "xfoo.bar", "foo.bar.baz", "foo_bar"],
            ),
            (r"aa", &["aaa", "a", "baab"]),
            (r"\b-x", &["-x", "a-x", " -x"]),
            (r"(?i)k", &["K", "x"]),
            // the rare byte is not the first one
            (
                r"(?i)shift",
                &["a SHIFT b", "sshift", "shi", "sh shift", "shif", "ifts"],
            ),
            (r"a\nb", &["a\nb", "a b", "anb"]),
            (r"(?i)\n", &["\n", "n", "a\r\nb"]),
            (r"zz\s+q", &["zz q", "zzq", "z zz  q", "qzz q"]),
        ];
        for (pattern, texts) in cases {
            let plain = Plain::parse(pattern).expect(pattern);
            let re = regex_automata::meta::Regex::new(pattern).unwrap();
            for text in *texts {
                assert_eq!(
                    plain.is_match(text),
                    re.is_match(text),
                    "{pattern} on {text:?}"
                );
                let starts: Vec<u32> = (0..=text.len())
                    .filter(|&i| {
                        re.is_match(
                            regex_automata::Input::new(text)
                                .range(i..)
                                .anchored(regex_automata::Anchored::Yes),
                        )
                    })
                    .map(|i| i as u32)
                    .collect();
                if !pattern.contains('^') && !pattern.starts_with(r"\b") {
                    let mut got = Vec::new();
                    assert!(plain.starts(text, 99, &mut got));
                    assert_eq!(got, starts, "{pattern} on {text:?}");
                }
            }
        }
    }

    #[test]
    fn other_patterns_are_not_plain() {
        for p in [
            r"a.b",
            r"a|b",
            r"\w+",
            r"a\s",
            r"a b",
            r"é",
            r"[ab]",
            r"a$",
            r"(?m)^a",
            r"\s+a",
            r"a\s+\s+b",
            r"a\bb",
            r"\d",
            r"a\s+\n",
        ] {
            assert!(Plain::parse(p).is_none(), "{p}");
        }
    }
}
