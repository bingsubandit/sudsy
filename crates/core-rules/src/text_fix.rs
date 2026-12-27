//! A fix written as data: a regex over the text of a report and a template for what replaces it
//! (`fix-regex`, `fix`, `fix-on`, `fix-title` params of a `check` family rule). The regex runs on
//! the reported text only when a finding is made; a text it does not match gets no fix.
//!
//! concept: none (helper: regex fix of a reported range)

use crate::diagnostic::{Diagnostic, Edit};
use crate::{Params, Re, RuleContext, RuleMeta};
use core_syntax::{TextRange, TextSize};
use std::sync::OnceLock;

/// The groups a `fix-map` reads and its `text`, `replacement` pairs.
type FixMap = (Vec<String>, Vec<(String, String)>);

pub struct TextFix {
    regex: String,
    template: String,
    on: Option<String>,
    /// `fix-map`: the groups whose text is looked up in the pairs and replaced by the value (a
    /// text with no pair gives no fix), before the template reads them.
    map: Option<FixMap>,
    /// `fix-json-array`: the group whose text, a command line, is replaced by its JSON array
    /// form, and the words of the shell that runs a line that is not a plain word list.
    json: Option<(String, Vec<String>)>,
    /// `fix-escape-on`, `fix-escape`: the group whose text gets a backslash before each of the
    /// characters (`\"` for a text that moves into a double-quoted string).
    escape: Option<(String, Vec<char>)>,
    pub title: String,
    /// `fix-all`: the edit is made at every match of the regex in the text (needs `fix-on`).
    all: bool,
    /// `fix-trim-before`, `fix-trim-after`: the edit also takes the spaces and tabs before and
    /// after its range (a template that writes the blanks itself does not double them).
    trim: (bool, bool),
    /// Built on the first fix: the regex and its group names.
    built: OnceLock<Option<(Re, Vec<String>)>>,
}

impl TextFix {
    /// Reads the params `fix-regex` and `fix` (both or none), `fix-on` (a group name) and
    /// `fix-title`.
    pub fn read(p: &mut Params) -> Result<Option<TextFix>, String> {
        let (re, template) = match (p.optional("fix-regex"), p.optional("fix")) {
            (None, None) => return Ok(None),
            (Some(re), Some(template)) => (re, template),
            _ => return Err("`fix-regex` and `fix` go together".into()),
        };
        let (on, title) = (p.optional("fix-on"), p.optional("fix-title"));
        let mut fix = Self::new(&re, template, on, title)?;
        let flag = |p: &mut Params, name: &str| p.optional(name).is_some_and(|v| v == "true");
        fix.trim = (flag(p, "fix-trim-before"), flag(p, "fix-trim-after"));
        if let (Some(group), Some(chars)) = (p.optional("fix-escape-on"), p.optional("fix-escape"))
        {
            let group = group.trim().trim_start_matches('$').to_string();
            if cfg!(debug_assertions) && !group_names(&re).contains(&group) {
                return Err(format!(
                    "fix-escape-on: `{group}` is not a group of `fix-regex`"
                ));
            }
            fix.escape = Some((group, chars.chars().collect()));
        }
        fix.with_map(p.optional("fix-map-on"), p.optional("fix-map"))
            .map(Some)
    }

    /// Adds the `fix-json-array` of a rule: the group `group` of the regex is written as a JSON
    /// array (`node server.js` as `["node", "server.js"]`); a line with a shell feature in it
    /// becomes the array `shell` (`/bin/sh,-c`) and the line, which runs the same way.
    pub fn with_json(
        mut self,
        group: Option<String>,
        shell: Option<String>,
    ) -> Result<Self, String> {
        let Some(group) = group else {
            return Ok(self);
        };
        let group = group.trim().trim_start_matches('$').to_string();
        if cfg!(debug_assertions) && !group_names(&self.regex).contains(&group) {
            return Err(format!(
                "fix-json-array: `{group}` is not a group of `fix-regex`"
            ));
        }
        let shell = shell.unwrap_or_else(|| "/bin/sh,-c".into());
        let shell = shell.split(',').map(|w| w.trim().to_string()).collect();
        self.json = Some((group, shell));
        Ok(self)
    }

    /// Adds the `fix-map` of a rule: `groups` names the groups (comma separated) and `pairs` is
    /// `text:replacement` pairs separated by `|` (`==:is|!=:is not`; `\|` is a bar of the text).
    /// Both or none.
    pub fn with_map(
        mut self,
        groups: Option<String>,
        pairs: Option<String>,
    ) -> Result<Self, String> {
        let (groups, pairs) = match (groups, pairs) {
            (None, None) => return Ok(self),
            (Some(g), Some(p)) => (g, p),
            _ => return Err("`fix-map` and `fix-map-on` go together".into()),
        };
        let groups: Vec<String> = groups
            .split(',')
            .map(|g| g.trim().trim_start_matches('$').to_string())
            .collect();
        if cfg!(debug_assertions) {
            let declared = group_names(&self.regex);
            if let Some(g) = groups.iter().find(|g| !declared.contains(g)) {
                return Err(format!("fix-map-on: `{g}` is not a group of `fix-regex`"));
            }
        }
        let pairs = pairs
            .replace("\\|", "\u{0}")
            .split('|')
            .map(|p| {
                p.split_once(':')
                    .map(|(a, b)| (a.to_string(), b.replace('\u{0}', "|")))
                    .ok_or_else(|| format!("fix-map: `{p}` is not `text:replacement`"))
            })
            .collect::<Result<_, _>>()?;
        self.map = Some((groups, pairs));
        Ok(self)
    }

    /// [`TextFix::read`] for a rule of `meta`, which must declare the `fix-kind` of the fix.
    pub fn read_for(p: &mut Params, meta: &RuleMeta) -> Result<Option<TextFix>, String> {
        let fix = Self::read(p)?;
        if fix.is_some() && meta.fix.is_none() {
            return Err("`fix` needs a `fix-kind`".into());
        }
        Ok(fix)
    }

    /// Reports at `range`, with the fix of `fix` when it has one and its regex matches the text
    /// of `range`.
    pub fn report<'a>(
        fix: Option<&TextFix>,
        ctx: &'a mut RuleContext<'_>,
        range: TextRange,
        message: impl Into<String>,
    ) -> &'a mut Diagnostic {
        let fix = fix.and_then(|f| {
            let mut edits = f.edits_in(ctx.file.text, range, &|_| String::new())?;
            f.trim_blanks(&mut edits, ctx.file.text);
            Some((f.title.clone(), edits))
        });
        ctx.report_fix(range, message, fix)
    }

    /// A fix that costs nothing until a finding asks for it: the regex is built on the first edit.
    /// A debug build (tests, the gate) checks the regex and the group names now; a release build
    /// does not parse a regex that most runs never use.
    pub fn new(
        regex: &str,
        template: String,
        on: Option<String>,
        title: Option<String>,
    ) -> Result<TextFix, String> {
        let on = on.map(|n| n.trim().trim_start_matches('$').to_string());
        if cfg!(debug_assertions) {
            Re::lazy(regex)?;
            let declared = group_names(regex);
            for name in template_names(&template).chain(on.as_deref()) {
                if !declared.iter().any(|g| g == name) {
                    return Err(format!("fix: `{name}` is not a group of `fix-regex`"));
                }
            }
        }
        Ok(TextFix {
            regex: regex.into(),
            template,
            on,
            map: None,
            escape: None,
            all: false,
            json: None,
            title: title.unwrap_or_else(|| "Fix".into()),
            trim: (false, false),
            built: OnceLock::new(),
        })
    }

    /// Makes the edit at every match of the regex, not only the first (`fix-all`).
    pub fn with_all(mut self, all: bool) -> Self {
        self.all = all && self.on.is_some();
        self
    }

    /// Widens each edit over the blanks around it as `fix-trim-before` and `fix-trim-after` ask.
    fn trim_blanks(&self, edits: &mut [Edit], text: &str) {
        for e in edits {
            let (mut a, mut b) = (usize::from(e.range.start()), usize::from(e.range.end()));
            if self.trim.0 {
                a = text[..a].trim_end_matches([' ', '\t']).len();
            }
            if self.trim.1 {
                b = text.len() - text[b..].trim_start_matches([' ', '\t']).len();
            }
            e.range = TextRange::new((a as u32).into(), (b as u32).into());
        }
    }

    /// The edit for the report at `range` whose text is `text`.
    pub fn edits(&self, text: &str, range: TextRange) -> Option<Vec<Edit>> {
        self.edits_with(text, range, &|_| String::new())
    }

    /// [`TextFix::edits_with`] for the report at `range` of the file `file`: a replacement that
    /// would join a word of its own to a word next to the range gets a space (`except(E,):`
    /// written as `except E:`).
    pub fn edits_in(
        &self,
        file: &str,
        range: TextRange,
        option: &dyn Fn(&str) -> String,
    ) -> Option<Vec<Edit>> {
        let mut edits = self.edits_with(&file[range], range, option)?;
        for e in &mut edits {
            let (start, end) = (usize::from(e.range.start()), usize::from(e.range.end()));
            let word = |c: char| c.is_alphanumeric() || c == '_';
            let (old_first, old_last) = (
                file[start..end].chars().next(),
                file[start..end].chars().next_back(),
            );
            if file[..start].ends_with(word)
                && e.text.starts_with(word)
                && old_first.is_none_or(|c| !word(c))
            {
                e.text.insert(0, ' ');
            }
            if file[end..].starts_with(word)
                && e.text.ends_with(word)
                && old_last.is_none_or(|c| !word(c))
            {
                e.text.push(' ');
            }
        }
        Some(edits)
    }

    /// [`TextFix::edits`] where a `fix-map` replacement `@name` is the string option `name`
    /// (`option`), so a language spells it (`True`) without a rule of its own.
    pub fn edits_with(
        &self,
        text: &str,
        range: TextRange,
        option: &dyn Fn(&str) -> String,
    ) -> Option<Vec<Edit>> {
        if self.all {
            let mut edits: Vec<Edit> = Vec::new();
            let mut from = 0;
            while from <= text.len() {
                let at = TextRange::new(range.start() + TextSize::from(from as u32), range.end());
                let Some(one) = self.one(&text[from..], at, option) else {
                    break;
                };
                let Some(edit) = one.into_iter().next() else {
                    break;
                };
                let end = usize::from(edit.range.end() - range.start()).max(from + 1);
                edits.push(edit);
                from = end;
            }
            return (!edits.is_empty()).then_some(edits);
        }
        self.one(text, range, option)
    }

    /// The edit for the first match.
    fn one(
        &self,
        text: &str,
        range: TextRange,
        option: &dyn Fn(&str) -> String,
    ) -> Option<Vec<Edit>> {
        let (re, groups) = self
            .built
            .get_or_init(|| {
                Re::lazy_lean(&self.regex).ok().map(|re| {
                    let g = re.groups();
                    (re, g)
                })
            })
            .as_ref()?;
        let spans = re.groups_in(text, false)?;
        let group = |name: &str| {
            let i = groups.iter().position(|g| g == name)?;
            spans.get(i).copied().flatten()
        };
        let mut out = String::new();
        let mut rest = self.template.as_str();
        while let Some(at) = rest.find('$') {
            out.push_str(&rest[..at]);
            rest = &rest[at + 1..];
            let (written, len) = name_at(rest);
            let (name, case) = written.split_once(':').unwrap_or((written, ""));
            if name.is_empty() {
                out.push('$');
                continue;
            }
            // A group of an alternative that did not take part reads as empty.
            let (a, b) = group(name).unwrap_or((0, 0));
            let part = &text[a..b];
            match &self.map {
                _ if self.json.as_ref().is_some_and(|(g, _)| g == name) => {
                    out.push_str(&json_array(part, &self.json.as_ref()?.1));
                }
                Some((on, pairs)) if on.iter().any(|g| g == name) && !part.is_empty() => {
                    let to = &pairs.iter().find(|(k, _)| k == part)?.1;
                    match to.strip_prefix('@') {
                        Some(name) => out.push_str(&option(name)),
                        None => out.push_str(to),
                    }
                }
                _ if self.escape.as_ref().is_some_and(|(g, _)| g == name) => {
                    for c in part.chars() {
                        if self.escape.as_ref().is_some_and(|(_, e)| e.contains(&c)) {
                            out.push('\\');
                        }
                        out.push(c);
                    }
                }
                _ => match case {
                    "upper" => out.push_str(&part.to_uppercase()),
                    "lower" => out.push_str(&part.to_lowercase()),
                    _ => out.push_str(part),
                },
            }
            rest = &rest[len..];
        }
        out.push_str(rest);
        let target = match &self.on {
            Some(name) => {
                let (a, b) = group(name)?;
                TextRange::new(
                    range.start() + TextSize::from(a as u32),
                    range.start() + TextSize::from(b as u32),
                )
            }
            None => range,
        };
        Some(vec![Edit::replace(target, out)])
    }
}

fn json_string(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A command line as a JSON array: its words when it has no shell feature, else the `shell`
/// words and the line.
fn json_array(line: &str, shell: &[String]) -> String {
    const FEATURES: &[char] = &[
        '$', '|', '&', ';', '<', '>', '(', ')', '`', '\\', '*', '?', '~', '"', '\'', '#', '!', '{',
        '}', '[', ']', '\n',
    ];
    let line = line.trim();
    let mut words = line.split_whitespace();
    let plain = !line.contains(FEATURES) && words.next().is_some_and(|w| !w.contains('='));
    let parts: Vec<String> = if plain {
        line.split_whitespace().map(json_string).collect()
    } else {
        let line = json_string(line);
        shell.iter().map(|w| json_string(w)).chain([line]).collect()
    };
    format!("[{}]", parts.join(", "))
}

/// The names of the named groups of a regex source, in the order they open.
fn group_names(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = source;
    while let Some(at) = rest.find("(?") {
        rest = &rest[at + 2..];
        let inner = rest.strip_prefix('P').unwrap_or(rest);
        if let Some(inner) = inner.strip_prefix('<')
            && let Some(end) = inner.find('>')
            && !inner.starts_with(['=', '!'])
        {
            out.push(inner[..end].to_string());
        }
    }
    out
}

/// A fix that inserts a fixed text where the rule says (params `fix-insert` and `fix-title`, with a
/// `fix-kind`); nothing is built until a finding asks for it.
pub struct InsertFix {
    text: String,
    title: String,
}

impl InsertFix {
    pub fn read_for(p: &mut Params, meta: &RuleMeta) -> Result<Option<InsertFix>, String> {
        let (text, title) = (p.optional("fix-insert"), p.optional("fix-title"));
        let Some(text) = text else {
            return Ok(None);
        };
        if meta.fix.is_none() {
            return Err("`fix-insert` needs a `fix-kind`".into());
        }
        Ok(Some(InsertFix {
            text,
            title: title.unwrap_or_else(|| "Fix".into()),
        }))
    }

    /// [`InsertFix::report`] for the first report of a group (`reported` false): one insertion
    /// serves all of them, so the later reports carry no fix. Sets `reported`.
    pub fn report_once<'a>(
        fix: Option<&InsertFix>,
        reported: &mut bool,
        at: TextSize,
        ctx: &'a mut RuleContext<'_>,
        range: TextRange,
        message: impl Into<String>,
    ) -> &'a mut Diagnostic {
        let fix = fix.filter(|_| !*reported);
        *reported = true;
        Self::report(fix, Some(at), ctx, range, message)
    }

    /// Reports at `range`, with the insertion at `at` when there is one.
    pub fn report<'a>(
        fix: Option<&InsertFix>,
        at: Option<TextSize>,
        ctx: &'a mut RuleContext<'_>,
        range: TextRange,
        message: impl Into<String>,
    ) -> &'a mut Diagnostic {
        let fix = fix
            .zip(at)
            .map(|(f, at)| (f.title.clone(), vec![Edit::insert(at, f.text.clone())]));
        ctx.report_fix(range, message, fix)
    }
}

/// The group name at the start of `s` (`NAME`, `{NAME}` or `{NAME:upper}` / `{NAME:lower}`) and the bytes it takes.
fn name_at(s: &str) -> (&str, usize) {
    if let Some(inner) = s.strip_prefix('{') {
        return match inner.find('}') {
            Some(end) => (&inner[..end], end + 2),
            None => ("", 0),
        };
    }
    let end = s
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(s.len());
    (&s[..end], end)
}

fn template_names(t: &str) -> impl Iterator<Item = &str> {
    t.split('$').skip(1).filter_map(|rest| {
        let (name, _) = name_at(rest);
        let name = name.split_once(':').map_or(name, |(n, _)| n);
        (!name.is_empty()).then_some(name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn fix(pairs: &[(&str, &str)]) -> Result<Option<TextFix>, String> {
        let map: BTreeMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        TextFix::read(&mut Params::new(map))
    }

    fn apply(f: &TextFix, text: &str) -> Option<String> {
        let range = TextRange::new(TextSize::from(0), TextSize::of(text));
        let edit = f.edits(text, range)?.remove(0);
        let (a, b) = (
            usize::from(edit.range.start()),
            usize::from(edit.range.end()),
        );
        Some(format!("{}{}{}", &text[..a], edit.text, &text[b..]))
    }

    #[test]
    fn a_group_can_change_case() {
        let f = fix(&[
            ("fix-regex", r"^(?<A>\w)(?<B>\w)$"),
            ("fix", "${A:upper}${B:lower}"),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(apply(&f, "aB").as_deref(), Some("Ab"));
    }

    #[test]
    fn a_group_can_escape_characters() {
        let f = fix(&[
            ("fix-regex", r"^'(?<B>.*)'$"),
            ("fix", "\"$B\""),
            ("fix-escape-on", "B"),
            ("fix-escape", "\""),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(apply(&f, "'a\"b'").as_deref(), Some("\"a\\\"b\""));
    }

    #[test]
    fn replaces_the_text_or_a_group() {
        let f = fix(&[
            ("fix-regex", r"^(?<A>[rb]*)f(?<R>[^{}]*)$"),
            ("fix", "$A$R"),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(apply(&f, "rf'x'").as_deref(), Some("r'x'"));
        assert_eq!(apply(&f, "f'{x}'"), None);
        let f = fix(&[
            ("fix-regex", r"^(?<K>a)b$"),
            ("fix", "[$K]"),
            ("fix-on", "K"),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(apply(&f, "ab").as_deref(), Some("[a]b"));
    }

    #[test]
    fn maps_a_group_and_reads_a_missing_one_as_empty() {
        let f = fix(&[
            (
                "fix-regex",
                r"^(?:(?<A>\w+)\s*(?<OP>==|!=)\s*N|N\s*(?<O2>==|!=)\s*(?<B>\w+))$",
            ),
            ("fix", "$A$B $OP$O2 N"),
            ("fix-map-on", "OP,O2"),
            ("fix-map", "==:is|!=:is not"),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(apply(&f, "x != N").as_deref(), Some("x is not N"));
        assert_eq!(apply(&f, "N == y").as_deref(), Some("y is N"));
        assert!(fix(&[("fix-regex", "(?<A>a)"), ("fix", "$A"), ("fix-map", "a:b")]).is_err());
    }

    #[test]
    fn a_map_value_with_at_reads_an_option() {
        let f = fix(&[
            ("fix-regex", r"^a (?<OP>==|!=) a$"),
            ("fix", "$OP"),
            ("fix-map-on", "OP"),
            ("fix-map", "==:@yes|!=:no"),
        ])
        .unwrap()
        .unwrap();
        let range = TextRange::new(TextSize::from(0), TextSize::of("a == a"));
        let opt = |n: &str| format!("<{n}>");
        let edit = f.edits_with("a == a", range, &opt).unwrap().remove(0);
        assert_eq!(edit.text, "<yes>");
        let edit = f.edits_with("a != a", range, &opt).unwrap().remove(0);
        assert_eq!(edit.text, "no");
    }

    #[test]
    fn writes_a_command_line_as_a_json_array() {
        let shell = ["/bin/sh".to_string(), "-c".to_string()];
        let plain = json_array("node server.js --p=1", &shell);
        assert_eq!(plain, r#"["node", "server.js", "--p=1"]"#);
        assert_eq!(json_array("a | b", &shell), r#"["/bin/sh", "-c", "a | b"]"#);
        assert_eq!(
            json_array("A=1 run", &shell),
            r#"["/bin/sh", "-c", "A=1 run"]"#
        );
    }

    #[test]
    fn rejects_an_unknown_group_and_a_lone_param() {
        assert!(fix(&[("fix-regex", "a"), ("fix", "$X")]).is_err());
        assert!(fix(&[("fix", "a")]).is_err());
        assert!(fix(&[]).unwrap().is_none());
    }
}
