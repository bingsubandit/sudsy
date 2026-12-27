//! Suppression comments, in each grammar's comment syntax, each with an optional rule list (none:
//! every rule): `sudsy-disable-next-line`, `sudsy-disable-line`, `sudsy-disable` ... `sudsy-enable`
//! (a block) and `sudsy-disable-file`. The marker words come from the grammar's `suppress` lines;
//! a grammar without them (and plain JSON, which has no comments) has config-only suppression.
//! A row that ends in `from <catalog>` names the markers of another tool (`# noqa`,
//! `// eslint-disable-next-line`): the names after it are that tool's, resolved to Sudsy rules
//! through the parity catalogs ([`crate::suppress_ids`]); a marker is matched as a whole word,
//! the longest one first, so `eslint-disable` does not take `eslint-disable-next-line`.
//!
//! concept: suppression-comments
//! what: Suppression comments in each grammar comment syntax, with optional rule lists, and foreign directives.
//! tools: eslint-disable, rubocop:disable, noqa, pragma warning disable
//! reads: grammar:suppress

use crate::diagnostic::Diagnostic;
use crate::rule::FileContext;
use crate::suppress_ids::resolve;
use core_syntax::{Grammar, Suppression, TextRange, TextSize};

/// The role name in `suppress disable-next-line "..."`.
const ROLE: &str = "disable-next-line";

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// `disable-next-line`: silences the line after the comment.
    NextLine,
    /// `disable-line`: silences the line the comment ends on.
    Line,
    /// `disable`: from the comment's line on, until an `enable` naming the rule.
    Disable,
    Enable,
    /// `disable-file`: the whole file.
    File,
    /// The language's own syntax silences the rule inside the range.
    Span(TextRange),
}

/// What a role does.
#[derive(Clone, Copy)]
enum Act {
    Plain(Kind),
    /// On a line of its own the comment acts as the first kind, after code on its line as the
    /// second.
    OwnLine(Kind, Kind),
    /// The words after the marker are no rule names (`CHECKSTYLE:OFF`): every rule.
    Every(Kind),
    /// On a line of its own the comment silences the next node of the tree (a shell command, a
    /// Dockerfile instruction); with the flag, a comment before any code silences the file.
    NextNode {
        header_file: bool,
    },
    /// The marker names an annotation or attribute (`@SuppressWarnings("..")`,
    /// `[SuppressMessage("..")]`); the strings of its arguments are the rule names and the
    /// annotated declaration is the scope.
    Annotated,
    /// The comment silences its line; one after the first line of an import statement
    /// (a node tagged `import`) that goes on over more lines silences the whole statement
    /// (ruff's `# noqa` on `from m import (  # noqa`). The rule names follow a colon; text
    /// after the marker without one names none, so every rule is silenced.
    LineOrImport,
}

/// What a directive role does; `None` for the roles that are not directives (`ignore*`, ...).
fn act_of(role: &str) -> Option<Act> {
    Some(match role {
        ROLE => Act::Plain(Kind::NextLine),
        "disable-line" => Act::Plain(Kind::Line),
        "disable" => Act::Plain(Kind::Disable),
        "enable" => Act::Plain(Kind::Enable),
        "disable-file" => Act::Plain(Kind::File),
        "disable-line-or-next" => Act::OwnLine(Kind::NextLine, Kind::Line),
        "disable-line-or-block" => Act::OwnLine(Kind::Disable, Kind::Line),
        "disable-all" => Act::Every(Kind::Disable),
        "enable-all" => Act::Every(Kind::Enable),
        "disable-next-node" => Act::NextNode { header_file: false },
        "disable-next-node-or-file" => Act::NextNode { header_file: true },
        "disable-annotated" => Act::Annotated,
        "disable-line-or-import" => Act::LineOrImport,
        _ => return None,
    })
}

/// The most stems (shared starts of markers) a grammar's directive markers are searched by.
const STEMS: usize = 8;

/// The words to search a file's text for before looking at its comments: the markers of the
/// directive roles, those that start alike (`eslint-disable-line`, `eslint-enable`) as their
/// common start when it is at least six bytes long or the shorter one whole. A grammar has to
/// fit [`STEMS`] (a test over the checked-in grammars).
fn stems(g: &Grammar) -> ([&str; STEMS], usize) {
    let mut out = [""; STEMS];
    let mut n = 0;
    for s in g.suppressions() {
        if act_of(s.role).is_none() {
            continue;
        }
        let marker = s.marker;
        let shared = |stem: &str| {
            let len = stem
                .bytes()
                .zip(marker.bytes())
                .take_while(|(x, y)| x == y)
                .count();
            let len = (0..=len)
                .rev()
                .find(|&l| stem.is_char_boundary(l))
                .unwrap_or(0);
            (len >= 6 || len == stem.len().min(marker.len())).then_some(len)
        };
        match out[..n].iter().position(|stem| shared(stem).is_some()) {
            Some(i) => out[i] = &out[i][..shared(out[i]).unwrap_or(0)],
            None if n < STEMS => {
                out[n] = marker;
                n += 1;
            }
            None => {}
        }
    }
    (out, n)
}

struct Directive {
    kind: Kind,
    /// Zero-based line the comment ends on.
    line: usize,
    /// Sudsy's own markers: the rules named; empty (with no `named`): every rule.
    rules: Vec<String>,
    /// Another tool's markers: the Sudsy rules its names map to; empty (with no `rules`): every rule.
    named: Vec<&'static str>,
}

impl Directive {
    fn names(&self, rule: &str) -> bool {
        (self.rules.is_empty() && self.named.is_empty())
            || self.rules.iter().any(|r| r == rule)
            || self.named.contains(&rule)
    }
}

/// `SUDSY_NO_EMBEDDED_COMMENTS=1`: the comments of embedded code silence nothing. A parity run of
/// a tool whose reference ignores a script's comments (ESLint with `noInlineConfig`) sets it, as
/// `SUDSY_ENABLE_ALL_LANGUAGES` is set for the enabled languages.
fn no_embedded_comments() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os("SUDSY_NO_EMBEDDED_COMMENTS").is_some_and(|v| v == "1"))
}

pub struct Suppressions(Vec<Directive>);

impl Suppressions {
    pub fn scan(file: &FileContext<'_>) -> Suppressions {
        let mut out = Self::comments(file);
        out.extend(
            file.hooks
                .suppressed_ranges(file)
                .into_iter()
                .map(|(rule, range)| Directive {
                    kind: Kind::Span(range),
                    line: 0,
                    rules: vec![rule],
                    named: Vec::new(),
                }),
        );
        Suppressions(out)
    }

    /// The directives of the file's own comments, and of the comments of the code embedded in it
    /// (a Vue `<script>`): those are read with the host's markers, since the rules that report
    /// there are the host's, and the embedded language's comment syntax.
    fn comments(file: &FileContext<'_>) -> Vec<Directive> {
        let mut out = Self::comments_in(file, file.grammar, file.root, file.text, 0, true);
        for tree in file.embedded.iter().filter(|_| !no_embedded_comments()) {
            let from = usize::from(tree.range.start());
            let to = usize::from(tree.range.end());
            // A region with no marker stem costs nothing: its grammar is not even loaded.
            let Some(text) = file.text.get(from..to).filter(|t| {
                let (stems, n) = stems(file.grammar);
                stems[..n]
                    .iter()
                    .any(|s| memchr::memmem::find(t.as_bytes(), s.as_bytes()).is_some())
            }) else {
                continue;
            };
            if let Some(eg) = core_syntax::grammars::by_name(&tree.language) {
                out.extend(Self::comments_in(file, eg, &tree.root, text, from, false));
            }
        }
        out
    }

    /// The directives of the comments of one tree: `sg` is its grammar (comment syntax), `text`
    /// its source, which starts at `base` in the file. Only the host tree has directive nodes,
    /// annotations and next-node roles.
    fn comments_in(
        file: &FileContext<'_>,
        sg: &Grammar,
        root: &core_syntax::SyntaxNode,
        text: &str,
        base: usize,
        host: bool,
    ) -> Vec<Directive> {
        let g = file.grammar;
        // Most files have no directive: a text search for the markers' stems is much cheaper
        // than walking the tree, and the comments that hold a stem are looked up by position.
        let (stems, n) = stems(g);
        let mut at: Vec<usize> = Vec::new();
        for stem in &stems[..n] {
            at.extend(memchr::memmem::find_iter(text.as_bytes(), stem.as_bytes()));
        }
        if at.is_empty() {
            return Vec::new();
        }
        at.sort_unstable();
        let mut out = Vec::new();
        let mut done_to = 0;
        for i in at {
            let Some(token) = u32::try_from(i)
                .ok()
                .and_then(|i| root.token_at_offset(i.into()).right_biased())
            else {
                continue;
            };
            let start = usize::from(token.text_range().start());
            let is_comment = sg.has_tag(token.kind(), "comment");
            // a comment is looked at once, however many stems it holds
            if is_comment && start < done_to {
                continue;
            }
            // a comment, or a preprocessor directive (`#pragma warning disable`) that is a node
            let directive = if is_comment || !host {
                None
            } else {
                token
                    .parent_ancestors()
                    .find(|n| g.has_tag(n.kind(), "directive"))
            };
            let (range, ctext) = if is_comment {
                (token.text_range(), std::borrow::Cow::Borrowed(token.text()))
            } else if let Some(n) = directive {
                (
                    n.text_range(),
                    std::borrow::Cow::Owned(n.text().to_string()),
                )
            } else {
                if host {
                    Self::annotation(file, &token, i, &mut out);
                }
                continue;
            };
            done_to = usize::from(range.end());
            let body = sg.comment_body(&ctext);
            let Some((row, act, rest)) = Self::marker(g, sg, body) else {
                continue;
            };
            let alone = || {
                let before = &text[..start];
                before[before.rfind('\n').map_or(0, |i| i + 1)..]
                    .trim()
                    .is_empty()
            };
            let kind = match act {
                Act::Plain(k) | Act::Every(k) => k,
                Act::NextNode { .. } if !host => continue,
                Act::LineOrImport => Kind::Line,
                Act::NextNode { header_file } => {
                    if !is_comment || !alone() {
                        continue;
                    }
                    if header_file && Self::in_header(file, &token) {
                        Kind::File
                    } else if let Some(next) = Self::next_node(g, &token) {
                        Kind::Span(next)
                    } else {
                        continue;
                    }
                }
                Act::Annotated => continue,
                Act::OwnLine(own_line, trailing) => {
                    if alone() {
                        own_line
                    } else {
                        trailing
                    }
                }
            };
            let (rules, named) = match (act, row.from.is_empty()) {
                (Act::Every(_), _) => (Vec::new(), Vec::new()),
                // names only after a colon: `# noqa isort:skip` is no list of rules
                (Act::LineOrImport, _) if !rest.trim_start().starts_with(':') => {
                    (Vec::new(), Vec::new())
                }
                (_, true) => (
                    rest.split(|c: char| c == ',' || c.is_whitespace())
                        .filter(|r| !r.is_empty())
                        .map(str::to_string)
                        .collect(),
                    Vec::new(),
                ),
                (_, false) => match resolve(row.from, rest) {
                    Some(named) => (Vec::new(), named),
                    None => continue,
                },
            };
            let end = range.end() + TextSize::try_from(base).unwrap_or_default();
            // A comment that ends with its line break ends on the next line's start.
            let ends_line = ctext.ends_with(['\n', '\r']);
            let line = file.lines.line(end) - usize::from(ends_line);
            if host && matches!(act, Act::LineOrImport) {
                let import = token
                    .parent_ancestors()
                    .find(|n| g.has_tag(n.kind(), "import"))
                    .filter(|n| {
                        file.lines
                            .line(crate::tree::significant_range(n, g).start())
                            == line
                    });
                if let Some(n) = import {
                    out.push(Directive {
                        kind: Kind::Span(n.text_range()),
                        line,
                        rules: rules.clone(),
                        named: named.clone(),
                    });
                }
            }
            out.push(Directive {
                kind,
                line,
                rules,
                named,
            });
        }
        out
    }

    /// Is only trivia (comments, blanks) before the comment `token`: a header comment.
    fn in_header(file: &FileContext<'_>, token: &core_syntax::SyntaxToken) -> bool {
        let g = file.grammar;
        let mut t = file.root.first_token();
        while let Some(cur) = t {
            if cur == *token {
                return true;
            }
            if !g.has_tag(cur.kind(), "trivia") {
                return false;
            }
            t = cur.next_token();
        }
        false
    }

    /// The range of the statement after the comment `token`: the largest node (below the root)
    /// that starts with the first token after the comment that is not trivia. A parser may
    /// attach the comment to that node, so the node's text range can start at the comment.
    fn next_node(g: &Grammar, token: &core_syntax::SyntaxToken) -> Option<TextRange> {
        let not_trivia = |t: &core_syntax::SyntaxToken| !g.has_tag(t.kind(), "trivia");
        let first =
            std::iter::successors(token.next_token(), |t| t.next_token()).find(not_trivia)?;
        let mut node = first.parent()?;
        if node.parent().is_none() {
            return Some(first.text_range());
        }
        while let Some(p) = node.parent().filter(|p| p.parent().is_some()) {
            let lead = std::iter::successors(p.first_token(), |t| t.next_token()).find(not_trivia);
            if lead.as_ref() != Some(&first) {
                break;
            }
            node = p;
        }
        Some(node.text_range())
    }

    /// An annotation or attribute row whose marker starts at `at` inside an annotation node: the
    /// rule names are the strings of its arguments, the scope is the annotated declaration.
    fn annotation(
        file: &FileContext<'_>,
        token: &core_syntax::SyntaxToken,
        at: usize,
        out: &mut Vec<Directive>,
    ) {
        let g = file.grammar;
        let before = file.text[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            return;
        }
        for row in g.suppressions() {
            if !matches!(act_of(row.role), Some(Act::Annotated))
                || !file.text[at..].starts_with(row.marker)
            {
                continue;
            }
            let Some(names) = annotation_strings(&file.text[at + row.marker.len()..]) else {
                continue;
            };
            let Some(node) = token
                .parent_ancestors()
                .find(|n| g.has_tag(n.kind(), "annotation"))
            else {
                continue;
            };
            // the declaration: past the modifier list and the annotation lists around it
            let mut scope = node.parent();
            while let Some(p) = scope
                .clone()
                .filter(|p| g.has_tag(p.kind(), "annotation") || g.has_tag(p.kind(), "modifiers"))
            {
                scope = p.parent();
            }
            let Some(named) = resolve(row.from, &names) else {
                continue;
            };
            out.push(Directive {
                kind: Kind::Span(scope.unwrap_or(node).text_range()),
                line: 0,
                rules: Vec::new(),
                named,
            });
        }
    }

    /// The row whose marker starts the comment, or a part of it that another tool's comment
    /// separates by the line comment's prefix (`# pylint: disable=x  # noqa`), as a whole word:
    /// the longest marker wins. The text after the marker comes with it.
    fn marker<'a>(
        g: &'a Grammar,
        sg: &Grammar,
        body: &'a str,
    ) -> Option<(&'a Suppression, Act, &'a str)> {
        let mut best: Option<(&Suppression, Act, &str)> = None;
        let mut try_part = |first: bool, part: &'a str| {
            let part = part.trim().trim_start_matches('*').trim_start();
            for row in g.suppressions() {
                let Some(act) = act_of(row.role) else {
                    continue;
                };
                if matches!(act, Act::Annotated) {
                    continue;
                }
                // Only another tool's marker may follow other text in the comment.
                if !first && row.from.is_empty() {
                    continue;
                }
                let Some(rest) = part.strip_prefix(row.marker) else {
                    continue;
                };
                let word_ends = match rest.chars().next() {
                    None => true,
                    Some(c) if row.from.is_empty() => c.is_whitespace(),
                    Some(c) => !(c.is_alphanumeric() || c == '-' || c == '_'),
                };
                if word_ends && best.is_none_or(|b| b.0.marker.len() < row.marker.len()) {
                    best = Some((row, act, rest));
                }
            }
        };
        match sg.comments.line.as_deref().filter(|p| !p.is_empty()) {
            Some(prefix) => {
                for (i, part) in body.split(prefix).enumerate() {
                    try_part(i == 0, part);
                }
            }
            None => try_part(true, body),
        }
        best
    }

    pub fn suppresses(&self, file: &FileContext<'_>, d: &Diagnostic) -> bool {
        self.suppresses_at(file, &d.rule, d.range.start())
    }

    /// Does a directive silence `rule` on the line `at` is on?
    pub fn suppresses_at(&self, file: &FileContext<'_>, rule: &str, at: TextSize) -> bool {
        let line = file.lines.line(at);
        let mut blocked = false;
        for s in self.0.iter().filter(|s| s.names(rule)) {
            match s.kind {
                Kind::NextLine if s.line + 1 == line => return true,
                Kind::Line if s.line == line => return true,
                Kind::File => return true,
                Kind::Span(r) if r.contains(at) => return true,
                // Directives are in document order: the last one at or above the line wins.
                Kind::Disable if s.line <= line => blocked = true,
                Kind::Enable if s.line <= line => blocked = false,
                _ => {}
            }
        }
        blocked
    }
}

/// The strings of the argument list that follows an annotation's name (`("a", "b")`, `({"a"})`,
/// `('a', '', Justification = 'x')`), joined by blanks; the list ends at the closing parenthesis
/// or at the first named argument other than `value`. `None` for a name that goes on (a longer
/// word), a list that is missing or holds no string.
fn annotation_strings(after: &str) -> Option<String> {
    // C#'s `Attribute` suffix is part of the name
    let after = after.strip_prefix("Attribute").unwrap_or(after);
    if after.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let args = after.trim_start().strip_prefix('(')?;
    let mut chars = args.char_indices().peekable();
    let (mut depth, mut out) = (1, String::new());
    let mut word_from = None;
    while let Some((i, c)) = chars.next() {
        match c {
            '"' | '\'' => {
                let end = args[i + 1..].find(c)? + i + 1;
                out.push_str(&args[i + 1..end]);
                out.push(' ');
                while chars.next_if(|(j, _)| *j <= end).is_some() {}
            }
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            c if c.is_alphanumeric() || c == '_' => {
                word_from.get_or_insert(i);
                continue;
            }
            c if c.is_whitespace() => continue,
            '=' => {
                let named = word_from.is_some_and(|w| args[w..i].trim() != "value");
                if named && !args[i + 1..].starts_with('=') {
                    break;
                }
            }
            _ => {}
        }
        word_from = None;
    }
    (!out.trim().is_empty()).then_some(out)
}

/// The comment that suppresses `rule` on the next line, in the grammar's comment syntax; `None`
/// when the grammar has no marker or no comments.
pub fn directive_comment(grammar: &Grammar, rule: &str) -> Option<String> {
    let marker = &grammar
        .suppressions()
        .iter()
        .find(|s| s.role == ROLE && s.from.is_empty())?
        .marker;
    if let Some(prefix) = &grammar.comments.line {
        return Some(format!("{prefix} {marker} {rule}"));
    }
    let (open, close) = grammar.comments.block.as_ref()?;
    Some(format!("{open} {marker} {rule} {close}"))
}

crate::rule! {
    pub UnknownRuleInDirective {
        id: "unknown-rule-in-directive",
        category: Suspicious,
        default: Off,
        description: "Reports a comment that disables rules of another tool (`# rubocop:disable \
              Foo/Bar`) by a `Group/Name` whose group the tool does not have, for example the \
              group of an extension that is not installed. A name inside a known group is not \
              checked (the groups are listed in the grammar's `suppress directive-group` rows).",
        why: "A directive with a group the tool does not have does not suppress what the author \
              expects, so the finding stays or the directive is ignored. It is usually a typo in \
              the group name or an extension that is missing in the project.\n\
              To fix, correct the name, or install the extension.",
        example: "# rubocop:disable Rails/Foo   // Rails is not a department of RuboCop itself",
    }

    fn check_file(&self, file: &FileContext<'_>, ctx: &mut crate::rule::RuleContext<'_>) {
        let g = file.grammar;
        let rows = |role: &'static str| g.suppressions().iter().filter(move |s| s.role == role);
        let groups: Vec<&str> = rows("directive-group").map(|s| s.marker).collect();
        for marker in rows("directive").map(|s| s.marker) {
            if !file.text.contains(marker) {
                continue;
            }
            // The comments that hold the marker are found from its places in the text, not by a
            // walk over every token; one comment is read once.
            let mut done = TextSize::new(0);
            for token in file
                .text
                .match_indices(marker)
                .filter_map(|(at, _)| file.root.token_at_offset(TextSize::new(at as u32)).right_biased())
                .filter(|t| {
                    let fresh = t.text_range().end() > done;
                    done = done.max(t.text_range().end());
                    fresh && g.has_tag(t.kind(), "comment") && t.text().contains(marker)
                })
            {
                let text = token.text();
                let rest = &text[text.find(marker).unwrap_or(0) + marker.len()..];
                let line = rest.lines().next().unwrap_or("");
                // the word after the marker is the action (`disable`), then come the names
                let names = line.split_once(char::is_whitespace).map_or("", |(_, r)| r);
                let names = names.split_once("--").map_or(names, |(n, _)| n);
                let unknown = names
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter_map(|n| n.split_once('/'))
                    .find(|(group, _)| !groups.contains(group));
                if let Some((group, name)) = unknown {
                    ctx.report(
                        token.text_range(),
                        format!("unknown rule `{group}/{name}` in a directive"),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every checked-in grammar's directive markers fit the stems array, so none is left unsearched.
    #[test]
    fn every_grammar_fits_the_stems() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../grammars");
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "grammar") {
                continue;
            }
            let g = Grammar::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
            let rows = g
                .suppressions()
                .iter()
                .filter(|s| act_of(s.role).is_some())
                .count();
            let (stems, n) = stems(&g);
            assert!(n < STEMS || rows <= STEMS, "{}: {n} stems", path.display());
            // every marker starts with one of the stems
            for s in g.suppressions().iter().filter(|s| act_of(s.role).is_some()) {
                assert!(
                    stems[..n].iter().any(|t| s.marker.starts_with(t)),
                    "{}: `{}` is not searched",
                    path.display(),
                    s.marker
                );
            }
        }
    }
}
