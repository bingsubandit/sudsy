//! The `rule:` of a pattern rule file: atoms that all must hold for a node (`pattern`, `kind`,
//! `regex`, and the relations `inside`, `not-inside`, `has`, `not-has`) and the combinators
//! `all`, `any` and `not`.
//!
//! concept: pattern-rules
//! what: ast-grep style pattern rules: atoms, relations and combinators on the shared tree.
//! tools: ast-grep rules
//! reads: rulefiles:pattern

use crate::matcher::{Capture, Captures, Pattern, SnippetParser};
use crate::metavar::{Meta, captured, template};
use crate::top_level;
use core_rules::doc_comments::{holder, leading_doc_text};
use core_rules::paths::key_path;
use core_rules::tree::TraversalCache;
use core_rules::{Check, Opt, OptionDecl, Re, RegexCache, RuleHooks, RuleOptions};
use core_syntax::{Grammar, SyntaxElement, SyntaxKind, SyntaxNode, TextRange, WalkEvent};
use serde::Deserialize;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::Path;

/// One name or a list of them.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Names {
    One(String),
    Many(Vec<String>),
}

impl Names {
    pub fn list(&self) -> Vec<String> {
        match self {
            Names::One(n) => vec![n.clone()],
            Names::Many(l) => l.clone(),
        }
    }
}

/// The `words` atom as written: `regex` matches the text from its start to the end of a word (the
/// run of letters, digits and `_` at the end of the match), `list` holds the words it may be, `after`
/// (optional) must match the text that follows the match; `ignore-case` compares ASCII letters without
/// case. No capture group is built, which keeps the regexes small.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Words {
    pub regex: String,
    pub after: Option<String>,
    pub list: Vec<String>,
    #[serde(default, rename = "ignore-case")]
    pub ignore_case: bool,
}

/// The rule as written in the file.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub pattern: Option<String>,
    pub kind: Option<String>,
    pub regex: Option<String>,
    /// With `regex`: it reads the node's text with every nested node of these kinds replaced by `_`
    /// (a quote inside a command substitution belongs to another quoting context).
    #[serde(rename = "regex-skip")]
    pub regex_skip: Option<Names>,
    /// The file path (with `/`) matches this regex; its named groups are captured.
    pub path: Option<String>,
    /// The file is (`true`) or is not (`false`) one of the language's `owned_files` (framework templates).
    #[serde(rename = "owned-file")]
    pub owned_file: Option<bool>,
    /// The language of the code (a dialect's own name: `less`, also in a `<style lang>` of a host file).
    pub language: Option<String>,
    /// The key path of the node (`a.b[0].c`: [`core_rules::paths`]) matches this regex.
    #[serde(rename = "key-path")]
    pub key_path: Option<String>,
    /// The node is the top-level mapping of a document whose plain scalar entries with these keys
    /// have values that match these regexes (a named group is captured at the value).
    #[serde(rename = "top-level")]
    pub top_level: Option<BTreeMap<String, String>>,
    /// The node is the top-level mapping of a document, and the values of its entries `keys`,
    /// joined by `/`, are an item of the `list` option.
    #[serde(rename = "top-level-in-option")]
    pub top_level_in_option: Option<top_level::InOption>,
    /// The word that `regex` ends with is one of `list`: a set lookup instead of a regex alternation
    /// of the words.
    pub words: Option<Words>,
    /// The node is the Nth (from 1) of the children of its parent that have its kind.
    pub nth: Option<usize>,
    pub inside: Option<Box<Spec>>,
    #[serde(rename = "not-inside")]
    pub not_inside: Option<Box<Spec>>,
    pub has: Option<Box<Spec>>,
    #[serde(rename = "not-has")]
    pub not_has: Option<Box<Spec>>,
    /// The direct parent / a direct child holds the rule (`inside`/`has` look at every level).
    pub parent: Option<Box<Spec>>,
    pub child: Option<Box<Spec>>,
    /// A direct child token has one of these kinds (`child` and `has` look at nodes only).
    #[serde(rename = "child-token")]
    pub child_token: Option<Names>,
    /// The bool option of this name is true.
    pub option: Option<String>,
    /// The text of the node (a token: its text) is an item of this `list` option.
    #[serde(rename = "in-option")]
    pub in_option: Option<String>,
    /// The kind name of the node's parent is not an item of this `list` option.
    #[serde(rename = "parent-kind-not-in-option")]
    pub parent_kind_not_in_option: Option<String>,
    /// The kind name of the node is an item of this `list` option.
    #[serde(rename = "kind-in-option")]
    pub kind_in_option: Option<String>,
    /// A `#catch` whose body raises the caught error again: a `#throw` with no `value`, or a `value`
    /// or `cause` that is the catch's `binding` (nested `try`, functions and classes are not read).
    pub rethrows: Option<bool>,
    /// The text of the node matches the `regex` option of this name.
    #[serde(rename = "regex-option")]
    pub regex_option: Option<String>,
    /// The doc comment (`/** */`) before the node matches this regex.
    pub doc: Option<String>,
    pub all: Option<Vec<Spec>>,
    pub any: Option<Vec<Spec>>,
    pub not: Option<Box<Spec>>,
    /// The node has one of these roles (tags of `core_syntax::roles`); a rule written on roles runs
    /// on every grammar that has them.
    pub role: Option<Names>,
    /// Only at the top of a built-in rule: the language has a node with each of these role tags,
    /// or the rule is left out of it (the rule is about a form only some languages have).
    #[serde(rename = "needs-role")]
    pub needs_role: Option<Names>,
    /// The `operator` field of the node is an operator of one of these kinds
    /// (`Grammar::operator_kind`: `equality`, `comparison`, ...).
    pub operator: Option<Names>,
    /// Each named role field of the node holds this rule (an element: a token matches by
    /// `regex`, `role`, `any`, `all`, `not`).
    pub fields: Option<BTreeMap<String, Spec>>,
    /// Some child in each named role field holds this rule (`fields` reads the first).
    pub items: Option<BTreeMap<String, Spec>>,
    /// The named role field holds exactly one child.
    pub single: Option<String>,
    /// The two named fields have the same tokens.
    pub same: Option<Vec<String>>,
    /// The node holds no node and no comment before its closing bracket.
    pub empty: Option<bool>,
    /// The node holds no node and no token but its brackets; a comment does not count.
    pub bare: Option<bool>,
    /// The node holds a comment, or a comment follows its last token on a later line than the
    /// node starts on, on that line or indented deeper than the node's line (the body of a clause
    /// with no brace: `pass  # why`).
    pub commented: Option<bool>,
    /// The node is the last top-level statement of a cell of a program run piece by piece (a
    /// notebook): its value is the cell's output. Never true outside cells.
    #[serde(rename = "cell-output")]
    pub cell_output: Option<bool>,
    /// The node, looked through parentheses and single-child wrappers, holds this rule.
    pub inner: Option<Box<Spec>>,
    /// The element is a token (never a node) and holds this rule: a test that costs nothing on
    /// the nodes around it.
    #[serde(rename = "only-token")]
    pub only_token: Option<Box<Spec>>,
}

/// Has `node` a direct child token of one of `kinds`? Kept out of line: `Expr::matches` is on the path of every pattern rule.
#[inline(never)]
fn child_token(node: &SyntaxNode, kinds: &[SyntaxKind]) -> Option<Captures> {
    node.children_with_tokens()
        .any(|c| c.as_token().is_some_and(|t| kinds.contains(&t.kind())))
        .then(Captures::new)
}

/// The text of `node` within `range` (its code, without trivia at the ends) with each nested node of
/// one of `kinds` replaced by `_`.
#[inline(never)]
fn text_without(node: &SyntaxNode, kinds: &[SyntaxKind], range: TextRange) -> String {
    let mut out = String::new();
    let mut walk = node.preorder_with_tokens();
    while let Some(event) = walk.next() {
        match event {
            WalkEvent::Enter(rowan::NodeOrToken::Node(n))
                if n != *node && kinds.contains(&n.kind()) =>
            {
                out.push('_');
                walk.skip_subtree();
            }
            WalkEvent::Enter(rowan::NodeOrToken::Token(t)) => {
                if let Some(r) = t.text_range().intersect(range) {
                    let from = usize::from(r.start() - t.text_range().start());
                    out.push_str(&t.text()[from..from + usize::from(r.len())]);
                }
            }
            _ => {}
        }
    }
    out
}

/// What an expression is evaluated against.
pub struct Ctx<'a> {
    pub grammar: &'a Grammar,
    pub path: &'a Path,
    pub language: &'a str,
    pub text: &'a str,
    pub hooks: &'a dyn RuleHooks,
    pub options: &'a RuleOptions,
    /// Matching steps left for this evaluation (see [`STEP_BUDGET`]); 0 means it ran out and
    /// the result is not to be trusted.
    pub budget: Cell<u32>,
    /// Shared with the other rules run on the same node.
    pub ranges: &'a TraversalCache,
    /// What the atoms before this one in an `all` captured: the names a `regex` with `${NAME}`
    /// reads, also inside `inside`, `has` and `child`.
    /// Only for a rule with a `regex` that has `${NAME}`.
    pub env: Option<RefCell<Captures>>,
    /// The cells of the file ([`core_rules::FileContext::cells`]).
    pub cells: &'a [TextRange],
}

impl Ctx<'_> {
    /// Spends one step; false when none are left.
    fn spend(&self) -> bool {
        let left = self.budget.get().saturating_sub(1);
        self.budget.set(left);
        left > 0
    }
}

/// Steps one rule may spend on one node (its `inside`/`has` walks included): about 10 ms.
pub const STEP_BUDGET: u32 = 1_000_000;

#[derive(Debug)]
pub enum Expr {
    Pattern(Pattern),
    Kind(SyntaxKind),
    /// With the names of its capture groups.
    Regex(Re, Vec<String>),
    /// A `regex` with `${NAME}` (captures of the atoms before it, escaped), built for each match.
    RegexTemplate(String, RegexCache),
    /// A `regex` over the node text without the nested nodes of these kinds.
    RegexSkip(Re, Vec<SyntaxKind>),
    Doc(Re),
    Path(Re, Vec<String>),
    /// The file is (`true`) or is not (`false`) an owned file of the language.
    OwnedFile(bool),
    Language(String),
    /// The key path of the node.
    KeyPath(Re),
    /// The entries of the top-level mapping, with the capture groups of each regex.
    TopLevel(Vec<(String, Re, Vec<String>)>),
    TopLevelInOption(top_level::InOption),
    /// The regex that ends at a word, the regex of the rest, the set (lower case when the flag is set).
    Words(Re, Option<Re>, Vec<String>, bool),
    Nth(usize),
    Inside(Box<Expr>),
    Has(Box<Expr>),
    Parent(Box<Expr>),
    Child(Box<Expr>),
    ChildToken(Vec<SyntaxKind>),
    Option(String),
    InOption(String),
    ParentKindNotInOption(String),
    KindInOption(String),
    Rethrows,
    RegexOption(String, RegexCache),
    All(Vec<Expr>),
    Any(Vec<Expr>),
    Not(Box<Expr>),
    Role(Vec<String>, Vec<SyntaxKind>),
    Operator(Vec<String>),
    Fields(Vec<(String, Expr)>),
    Items(Vec<(String, Expr)>),
    Single(String),
    Same(String, String),
    Empty,
    Bare,
    Commented,
    CellOutput,
    Inner(Box<Expr>),
    Token(Box<Expr>),
}

/// The node under parentheses and wrappers that hold nothing else (a Kotlin `Condition`) and
/// under `#tail-wrapper` nodes (a postfix `!`).
pub(crate) fn unwrap(node: &SyntaxNode, g: &Grammar) -> SyntaxNode {
    let mut n = node.clone();
    loop {
        // Only a node with exactly one child node can be a wrapper: count them on the green
        // tree, without a red node per child.
        let green = n.green();
        let nodes = green
            .children()
            .filter(|c| matches!(c, rowan::NodeOrToken::Node(_)))
            .take(2)
            .count();
        if nodes != 1 {
            return n;
        }
        let mut kids = n.children();
        let (Some(only), None) = (kids.next(), kids.next()) else {
            return n;
        };
        let kind = SyntaxKind(n.kind().0);
        // A call with no arguments holds one node and only brackets, and is no wrapper.
        let plain = g.has_tag(kind, "tail-wrapper")
            || (!g.has_tag(kind, "call")
                && n.children_with_tokens()
                    .filter_map(|e| e.into_token())
                    .all(|t| g.is_trivia(t.kind()) || matches!(t.text(), "(" | ")")));
        if !plain {
            return n;
        }
        n = only;
    }
}

/// `unwrap`, then the one code token of a bracket node that holds no node (Java `(true)`,
/// C++ `(0)`): literals of some grammars are tokens, not nodes.
fn unwrap_element(node: &SyntaxNode, g: &Grammar) -> SyntaxElement {
    let n = unwrap(node, g);
    if n.children().next().is_none() {
        let mut code = n
            .children_with_tokens()
            .filter_map(|e| e.into_token())
            .filter(|t| !g.is_trivia(t.kind()));
        if let (Some(open), Some(t), Some(close), None) =
            (code.next(), code.next(), code.next(), code.next())
            && open.text() == "("
            && close.text() == ")"
        {
            return SyntaxElement::Token(t);
        }
    }
    SyntaxElement::Node(n)
}

/// No node and no token between the first and the last (the brackets): a block with no statement,
/// comments aside.
fn is_bare(node: &SyntaxNode, g: &Grammar) -> bool {
    // on the green tree: no red node for the children of a block that holds statements
    let green = node.green();
    if green.children().any(|c| match c {
        rowan::NodeOrToken::Node(n) => !g.has_tag(SyntaxKind(n.kind().0), "trivia"),
        rowan::NodeOrToken::Token(_) => false,
    }) {
        return false;
    }
    node.children_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !g.is_trivia(t.kind()) && !t.text().is_empty())
        .count()
        <= 2
}

/// Bare, and no comment before the last token (a closing bracket).
fn is_empty(node: &SyntaxNode, g: &Grammar) -> bool {
    if !is_bare(node, g) {
        return false;
    }
    // (a directive such as `#if` in the block hides code this parse does not see)
    if node.children().any(|n| g.has_tag(n.kind(), "directive")) {
        return false;
    }
    let end = node
        .children_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !g.is_trivia(t.kind()))
        .last()
        .map(|t| t.text_range().start());
    !node
        .children_with_tokens()
        .filter_map(|e| e.into_token())
        .any(|t| {
            g.has_tag(t.kind(), "comment") && end.is_none_or(|end| t.text_range().start() < end)
        })
}

/// Is `node` a top-level statement with no statement after it in its cell?
fn is_cell_output(node: &SyntaxNode, cx: &Ctx<'_>) -> bool {
    let cells = cx.cells;
    let cell = |n: &SyntaxNode| core_rules::cell_of(cells, n, cx.grammar);
    !cells.is_empty()
        && node.parent().is_some_and(|p| p.parent().is_none())
        && node.next_sibling().is_none_or(|n| cell(&n) != cell(node))
}

/// A comment on a later line than the node starts on (one that trails `rescue` is no comment of
/// its body), inside the node or after its last token before the next one; in the second case
/// also on the line of that token or indented deeper than the node's line.
fn is_commented(node: &SyntaxNode, cx: &Ctx<'_>) -> bool {
    let g = cx.grammar;
    let is_comment = |t: &core_syntax::SyntaxToken| g.has_tag(t.kind(), "comment");
    // (the comments before the node's first token are its leading trivia, not its comments)
    let code = core_syntax::code_span(node, g).unwrap_or_else(|| node.text_range());
    let start = usize::from(code.start());
    // (on a later line than the node starts on)
    let later = |at: usize| at > start && cx.text[start..at].contains('\n');
    if node
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .any(|t| is_comment(&t) && later(usize::from(t.text_range().start())))
    {
        return true;
    }
    let line_start = cx.text[..start].rfind('\n').map_or(0, |i| i + 1);
    let indent = cx.text[line_start..start].len();
    // A node that ends at a closing bracket keeps its comments inside it.
    let last = node.last_token();
    if last
        .as_ref()
        .is_some_and(|t| matches!(t.text(), "}" | ")" | "]"))
    {
        return false;
    }
    let mut next = last.and_then(|t| t.next_token());
    let mut same_line = true;
    while let Some(t) = next {
        if !g.is_trivia(t.kind()) {
            break;
        }
        if is_comment(&t) {
            let at = usize::from(t.text_range().start());
            let col = at - cx.text[..at].rfind('\n').map_or(0, |i| i + 1);
            if later(at) && (same_line || col > indent) {
                return true;
            }
        }
        same_line &= !t.text().contains('\n');
        next = t.next_token();
    }
    false
}

/// The tokens of an element that are not trivia, read lazily.
fn words<'a>(
    e: &SyntaxElement,
    g: &'a Grammar,
) -> impl Iterator<Item = core_syntax::SyntaxToken> + use<'a> {
    let (token, nodes) = match e {
        SyntaxElement::Token(t) => (Some(t.clone()), None),
        SyntaxElement::Node(n) => (None, Some(n.descendants_with_tokens())),
    };
    token
        .into_iter()
        .chain(nodes.into_iter().flatten().filter_map(|e| e.into_token()))
        .filter(|t| !g.is_trivia(t.kind()) && !t.text().is_empty())
}

/// Do both elements hold the same tokens (and at least one)? Stops at the first difference.
fn same_words(a: &SyntaxElement, b: &SyntaxElement, g: &Grammar) -> bool {
    let (mut a, mut b) = (words(a, g), words(b, g));
    let mut any = false;
    loop {
        match (a.next(), b.next()) {
            (None, None) => return any,
            (Some(x), Some(y)) if x.text() == y.text() => any = true,
            _ => return false,
        }
    }
}

impl Expr {
    /// A regex that the text of any node the expression matches must contain, so that a file
    /// whose text lacks a match of it has no node the expression matches.
    pub fn required(&self) -> Option<&Re> {
        match self {
            Expr::Regex(re, _) if re.is_local() => Some(re),
            Expr::All(list) => list.iter().find_map(Expr::required),
            _ => None,
        }
    }

    /// The list of a `words` atom that every matching node must satisfy (sorted, lower case when
    /// the flag is set): the text of a node the expression matches holds one of them, at the
    /// start of a run of letters, digits and `_`.
    pub fn required_words(&self) -> Option<(&[String], bool)> {
        match self {
            Expr::Words(_, _, list, fold) => Some((list, *fold)),
            Expr::All(list) => list.iter().find_map(Expr::required_words),
            _ => None,
        }
    }

    /// `has e`. On the root the walk is asked again for every node the rule reaches (an
    /// `inside` document): once per file. A `${NAME}` regex reads what the node's other atoms
    /// captured, so those walks are not shared.
    #[inline(never)]
    fn has(&self, e: &Expr, node: &SyntaxNode, cx: &Ctx<'_>) -> bool {
        let walk = || {
            node.descendants()
                .skip(1)
                .any(|d| cx.spend() && e.matches(&d, cx).is_some())
        };
        if cx.env.is_none() && node.parent().is_none() {
            cx.ranges.answer(self as *const Expr as usize, node, || {
                let hit = walk();
                (cx.budget.get() > 0).then_some(hit)
            })
        } else {
            walk()
        }
    }

    pub fn compile(
        spec: &Spec,
        parser: &dyn SnippetParser,
        options: &[OptionDecl],
        builtin: bool,
    ) -> Result<Expr, String> {
        let mut all = Vec::new();
        let sub = |s: &Spec| Expr::compile(s, parser, options, builtin);
        // A built-in file is tested, so its regexes need no syntax check: they are built when
        // first matched, and many rules never reach one.
        let regex = |text: &str| {
            if builtin {
                Ok(Re::unchecked(text))
            } else {
                Re::new(text)
            }
        };
        if let Some(w) = &spec.words {
            let re = regex(&w.regex).map_err(|e| format!("words regex `{}`: {e}", w.regex))?;
            let fold = |s: &String| {
                if w.ignore_case {
                    s.to_ascii_lowercase()
                } else {
                    s.clone()
                }
            };
            let after = w
                .after
                .as_deref()
                .map(|a| regex(a).map_err(|e| format!("words after `{a}`: {e}")))
                .transpose()?;
            let mut list: Vec<String> = w.list.iter().map(fold).collect();
            list.sort_unstable();
            all.push(Expr::Words(re, after, list, w.ignore_case));
        }
        if let Some(text) = &spec.pattern {
            all.push(Expr::Pattern(Pattern::compile(text, parser)?));
        }
        if let Some(name) = &spec.kind {
            let kind = parser
                .grammar()
                .kind_by_name(name)
                .filter(|k| !k.is_token())
                .ok_or_else(|| format!("`{name}` is not a node kind of the language"))?;
            all.push(Expr::Kind(kind));
        }
        if spec.regex.as_deref() == Some("") {
            // Every text matches: no regex to build (`fields: { x: { regex: '' } }` asks only that
            // the slot is there).
            all.push(Expr::All(Vec::new()));
        } else if let Some(text) = spec.regex.as_ref().filter(|t| t.contains("${")) {
            Re::new(&template(text, |_| "x".into())).map_err(|e| format!("regex `{text}`: {e}"))?;
            all.push(Expr::RegexTemplate(text.clone(), RegexCache::default()));
        } else if let (Some(text), Some(names)) = (&spec.regex, &spec.regex_skip) {
            let re = regex(text).map_err(|e| format!("regex `{text}`: {e}"))?;
            let names = names.list();
            let kinds = names.iter().map(|name| {
                parser
                    .grammar()
                    .kind_by_name(name)
                    .filter(|k| !k.is_token())
                    .ok_or_else(|| format!("`{name}` is not a node kind of the language"))
            });
            all.push(Expr::RegexSkip(re, kinds.collect::<Result<_, _>>()?));
        } else if let Some(text) = &spec.regex {
            let re = regex(text).map_err(|e| format!("regex `{text}`: {e}"))?;
            let groups = re.groups();
            all.push(Expr::Regex(re, groups));
        }
        if let Some(text) = &spec.doc {
            all.push(Expr::Doc(
                regex(text).map_err(|e| format!("doc regex `{text}`: {e}"))?,
            ));
        }
        if let Some(text) = &spec.path {
            let re = regex(text).map_err(|e| format!("path regex `{text}`: {e}"))?;
            let groups = re.groups();
            all.push(Expr::Path(re, groups));
        }
        if let Some(name) = &spec.language {
            all.push(Expr::Language(name.clone()));
        }
        if let Some(owned) = spec.owned_file {
            all.push(Expr::OwnedFile(owned));
        }
        if let Some(map) = &spec.top_level {
            let entries = map
                .iter()
                .map(|(key, text)| {
                    let re = regex(text)
                        .map_err(|e| format!("top-level `{key}` regex `{text}`: {e}"))?;
                    let groups = re.groups();
                    Ok((key.clone(), re, groups))
                })
                .collect::<Result<_, String>>()?;
            all.push(Expr::TopLevel(entries));
        }
        if let Some(spec) = &spec.top_level_in_option {
            all.push(Expr::TopLevelInOption(top_level::InOption {
                keys: spec.keys.clone(),
                option: spec.option.clone(),
            }));
        }
        if let Some(n) = spec.nth {
            if n == 0 {
                return Err("nth counts from 1".into());
            }
            all.push(Expr::Nth(n));
        }
        // the direct parent is one step: tried before the searches over ancestors and descendants
        if let Some(s) = &spec.parent {
            all.push(Expr::Parent(Box::new(sub(s)?)));
        }
        if let Some(s) = &spec.inside {
            all.push(Expr::Inside(Box::new(sub(s)?)));
        }
        if let Some(s) = &spec.not_inside {
            all.push(Expr::Not(Box::new(Expr::Inside(Box::new(sub(s)?)))));
        }
        if let Some(s) = &spec.has {
            all.push(Expr::Has(Box::new(sub(s)?)));
        }
        if let Some(s) = &spec.not_has {
            all.push(Expr::Not(Box::new(Expr::Has(Box::new(sub(s)?)))));
        }
        if let Some(s) = &spec.child {
            all.push(Expr::Child(Box::new(sub(s)?)));
        }
        if let Some(names) = &spec.child_token {
            let names = names.list();
            let kinds = names.iter().map(|name| {
                parser
                    .grammar()
                    .kind_by_name(name)
                    .filter(|k| k.is_token())
                    .ok_or_else(|| format!("`{name}` is not a token kind of the language"))
            });
            all.push(Expr::ChildToken(kinds.collect::<Result<_, _>>()?));
        }
        if let Some(name) = &spec.option {
            let bool_option = |o: &&OptionDecl| o.name == name && matches!(o.default, Opt::Bool(_));
            if !options.iter().any(|o| bool_option(&o)) {
                return Err(format!("option `{name}` is not a declared `bool` option"));
            }
            all.push(Expr::Option(name.clone()));
        }
        if let Some(name) = &spec.in_option {
            if !options
                .iter()
                .any(|o| o.name == name && matches!(o.default, Opt::List(_)))
            {
                return Err(format!("option `{name}` is not a declared `list` option"));
            }
            all.push(Expr::InOption(name.clone()));
        }
        if spec.rethrows == Some(true) {
            all.push(Expr::Rethrows);
        }
        if let Some(name) = &spec.regex_option {
            if !options
                .iter()
                .any(|o| o.name == name && o.check == Check::Regex)
            {
                return Err(format!("option `{name}` is not a declared `regex` option"));
            }
            all.push(Expr::RegexOption(name.clone(), RegexCache::default()));
        }
        if let Some(list) = &spec.all {
            all.push(Expr::All(list.iter().map(sub).collect::<Result<_, _>>()?));
        }
        if let Some(list) = &spec.any {
            all.push(Expr::Any(list.iter().map(sub).collect::<Result<_, _>>()?));
        }
        if let Some(s) = &spec.not {
            all.push(Expr::Not(Box::new(sub(s)?)));
        }
        if let Some(names) = &spec.role {
            let names = names.list();
            let mut kinds = Vec::new();
            for n in &names {
                if !core_syntax::roles::is_tag(n) {
                    return Err(format!("`{n}` is not a role"));
                }
                kinds.extend_from_slice(parser.grammar().nodes_with_tag(n));
            }
            kinds.sort();
            kinds.dedup();
            all.push(Expr::Role(names, kinds));
        }
        if let Some(names) = &spec.operator {
            all.push(Expr::Operator(names.list()));
        }
        if let Some(fields) = &spec.fields {
            let list = fields
                .iter()
                .map(|(k, s)| Ok((k.clone(), sub(s)?)))
                .collect::<Result<_, String>>()?;
            all.push(Expr::Fields(list));
        }
        if let Some(fields) = &spec.items {
            let list = fields
                .iter()
                .map(|(k, s)| Ok((k.clone(), sub(s)?)))
                .collect::<Result<_, String>>()?;
            all.push(Expr::Items(list));
        }
        if let Some(field) = &spec.single {
            all.push(Expr::Single(field.clone()));
        }
        if let Some(pair) = &spec.same {
            let [a, b] = pair.as_slice() else {
                return Err("`same` names two fields".into());
            };
            all.push(Expr::Same(a.clone(), b.clone()));
        }
        // After the cheap atoms: read for the nodes that matched them only (the key path builds a
        // string per ancestor).
        if let Some(text) = &spec.key_path {
            all.push(Expr::KeyPath(
                regex(text).map_err(|e| format!("key-path regex `{text}`: {e}"))?,
            ));
        }
        if let Some(name) = &spec.parent_kind_not_in_option {
            if !options
                .iter()
                .any(|o| o.name == name && matches!(o.default, Opt::List(_)))
            {
                return Err(format!("option `{name}` is not a declared `list` option"));
            }
            all.push(Expr::ParentKindNotInOption(name.clone()));
        }
        if let Some(name) = &spec.kind_in_option {
            if !options
                .iter()
                .any(|o| o.name == name && matches!(o.default, Opt::List(_)))
            {
                return Err(format!("option `{name}` is not a declared `list` option"));
            }
            all.push(Expr::KindInOption(name.clone()));
        }
        if spec.empty == Some(true) {
            all.push(Expr::Empty);
        }
        if spec.bare == Some(true) {
            all.push(Expr::Bare);
        }
        if spec.commented == Some(true) {
            all.push(Expr::Commented);
        }
        if spec.cell_output == Some(true) {
            all.push(Expr::CellOutput);
        }
        if let Some(s) = &spec.inner {
            all.push(Expr::Inner(Box::new(sub(s)?)));
        }
        if let Some(s) = &spec.only_token {
            all.push(Expr::Token(Box::new(sub(s)?)));
        }
        match all.len() {
            0 => Err(
                "a rule needs at least one of pattern, kind, regex, words, path, owned-file, language, nth, inside, not-inside, \
                      has, not-has, parent, child, key-path, top-level, top-level-in-option, option, in-option, parent-kind-not-in-option, kind-in-option, all, any, not, role, operator, fields, \
                      items, single, same, empty, bare, commented, cell-output, inner, only-token, regex-option, rethrows"
                    .into(),
            ),
            1 => Ok(all.remove(0)),
            _ => {
                // A conjunction: the kind and role tests, which most nodes fail, go first (the
                // other tests keep their order: a reorder by guessed cost slowed other rules).
                if !all.iter().any(Expr::templated) {
                    all.sort_by_key(|e| !matches!(e, Expr::Kind(_) | Expr::Role(..)));
                }
                Ok(Expr::All(all))
            }
        }
    }

    /// The captures when the expression holds for `node`.
    pub fn matches(&self, node: &SyntaxNode, cx: &Ctx<'_>) -> Option<Captures> {
        match self {
            Expr::Pattern(p) => p.matches(node, cx.grammar, &cx.budget),
            Expr::Kind(k) => (node.kind() == *k).then(Captures::new),
            Expr::Regex(re, groups) => {
                let range = cx.ranges.significant_range(node, cx.grammar);
                let text = &cx.text[range];
                let ascii = cx.ranges.ascii_in(cx.text, range);
                if groups.is_empty() {
                    return re.is_match_in(text, ascii).then(Captures::new);
                }
                let spans = re.groups_in(text, ascii)?;
                Some(Capture::groups(groups, spans, range.start()).collect())
            }
            Expr::RegexSkip(re, kinds) => {
                let range = cx.ranges.significant_range(node, cx.grammar);
                re.is_match(&text_without(node, kinds, range))
                    .then(Captures::new)
            }
            Expr::RegexTemplate(source, cache) => {
                let range = cx.ranges.significant_range(node, cx.grammar);
                let env = cx.env.as_ref()?.borrow();
                let resolved = template(source, |m| regex::escape(&captured(m, &env, cx.text)));
                let ascii = cx.ranges.ascii_in(cx.text, range);
                cache
                    .is_match_in(&resolved, &cx.text[range], ascii)
                    .then(Captures::new)
            }
            Expr::Doc(re) => {
                let doc = leading_doc_text(&holder(cx.grammar, node), cx.grammar, &[])?;
                re.is_match(&doc).then(Captures::new)
            }
            Expr::Path(re, groups) => {
                let path = cx.path.to_string_lossy().replace('\\', "/");
                if groups.is_empty() {
                    return re.is_match(&path).then(Captures::new);
                }
                let spans = re.groups_in(&path, false)?;
                let named = groups.iter().zip(spans).filter_map(|(name, span)| {
                    let (from, to) = span.filter(|_| !name.is_empty())?;
                    Some((name.clone(), Capture::path_group(&path[from..to])))
                });
                Some(named.collect())
            }
            Expr::Language(name) => (cx.language == name).then(Captures::new),
            Expr::OwnedFile(want) => {
                (core_rules::hooks::is_owned_file(cx.hooks, cx.path) == *want).then(Captures::new)
            }
            Expr::KeyPath(re) => re
                .is_match(&key_path(node, cx.grammar, cx.hooks, cx.text))
                .then(Captures::new),
            Expr::TopLevel(entries) => top_level::matches(entries, node, cx),
            Expr::TopLevelInOption(spec) => top_level::in_option(spec, node, cx),
            Expr::Words(re, after, set, fold) => {
                let range = cx.ranges.significant_range(node, cx.grammar);
                let text = &cx.text[range];
                let ascii = cx.ranges.ascii(cx.text);
                let end = re.match_end_in(text, ascii)?;
                // The word is checked first: the list rejects most nodes, and `after` is a
                // second regex run.
                let word = trailing_word(&text[..end]);
                let mut folded = [0u8; 32];
                let owned;
                let word = if !*fold {
                    word
                } else if let Some(buf) = folded.get_mut(..word.len()) {
                    buf.copy_from_slice(word.as_bytes());
                    buf.make_ascii_lowercase();
                    std::str::from_utf8(buf).ok()?
                } else {
                    owned = word.to_ascii_lowercase();
                    &owned
                };
                set.binary_search_by(|w| w.as_str().cmp(word)).ok()?;
                if let Some(after) = after
                    && !after.is_match_in(&text[end..], ascii)
                {
                    return None;
                }
                Some(Captures::new())
            }
            Expr::Nth(n) => {
                let mut same = node
                    .parent()?
                    .children()
                    .filter(|c| c.kind() == node.kind());
                (same.nth(n - 1).as_ref() == Some(node)).then(Captures::new)
            }
            Expr::Inside(e) => node
                .ancestors()
                .skip(1)
                .find_map(|a| if cx.spend() { e.matches(&a, cx) } else { None }),
            Expr::Has(e) => self.has(e, node, cx).then(Captures::new),
            Expr::Parent(e) => e.matches(&node.parent()?, cx),
            Expr::Child(e) => node
                .children()
                .any(|c| cx.spend() && e.matches(&c, cx).is_some())
                .then(Captures::new),
            Expr::ChildToken(kinds) => child_token(node, kinds),
            Expr::Option(name) => cx.options.bool(name).then(Captures::new),
            Expr::InOption(name) => {
                let range = cx.ranges.significant_range(node, cx.grammar);
                cx.options
                    .list_has(name, &cx.text[range], cx.grammar.is_case_insensitive())
                    .then(Captures::new)
            }
            Expr::ParentKindNotInOption(name) => node
                .parent()
                .is_none_or(|p| !cx.options.list_has(name, cx.grammar.name(p.kind()), false))
                .then(Captures::new),
            Expr::KindInOption(name) => cx
                .options
                .list_has(name, cx.grammar.name(node.kind()), false)
                .then(Captures::new),
            Expr::Rethrows => {
                let g = cx.grammar;
                let text = |e: SyntaxElement| match e {
                    SyntaxElement::Token(t) => t.text().to_string(),
                    SyntaxElement::Node(n) => {
                        cx.text[cx.ranges.significant_range(&n, g)].to_string()
                    }
                };
                let bound = g.slot(node, "binding").map(text);
                let mut stack: Vec<SyntaxNode> = node.children().collect();
                while let Some(n) = stack.pop() {
                    if g.has_tag(n.kind(), "throw") {
                        let rethrown = match g.slot(&n, "value") {
                            None => true,
                            Some(v) => bound.as_ref().is_some_and(|b| {
                                text(v) == *b || g.slot(&n, "cause").is_some_and(|c| text(c) == *b)
                            }),
                        };
                        if rethrown {
                            return Some(Captures::new());
                        }
                    }
                    if !["try", "function", "type-declaration"]
                        .iter()
                        .any(|r| g.has_tag(n.kind(), r))
                    {
                        stack.extend(n.children());
                    }
                }
                None
            }
            Expr::RegexOption(name, cache) => {
                let range = cx.ranges.significant_range(node, cx.grammar);
                let ascii = cx.ranges.ascii_in(cx.text, range);
                cache
                    .is_match_in(cx.options.string(name), &cx.text[range], ascii)
                    .then(Captures::new)
            }
            Expr::All(list) => {
                let mut captures = Captures::new();
                for e in list {
                    for (name, capture) in e.matches(node, cx)? {
                        if let Some(env) = &cx.env {
                            env.borrow_mut()
                                .entry(name.clone())
                                .or_insert_with(|| capture.clone());
                        }
                        captures.entry(name).or_insert(capture);
                    }
                }
                Some(captures)
            }
            Expr::Any(list) => list.iter().find_map(|e| e.matches(node, cx)),
            Expr::Not(e) => e.matches(node, cx).is_none().then(Captures::new),
            Expr::Role(_, kinds) => kinds.contains(&node.kind()).then(Captures::new),
            Expr::Operator(kinds) => {
                let token = match cx.grammar.slot(node, "operator")? {
                    SyntaxElement::Token(t) => t,
                    SyntaxElement::Node(n) => n.first_token()?,
                };
                let kind = cx.grammar.operator_kind(token.text())?;
                kinds.iter().any(|k| k == kind).then(Captures::new)
            }
            Expr::Fields(list) => {
                for (label, e) in list {
                    let slot = cx.grammar.slot(node, label)?;
                    e.matches_element(&slot, cx)?;
                }
                Some(Captures::new())
            }
            Expr::Items(list) => {
                for (label, e) in list {
                    cx.grammar
                        .slots(node, label)
                        .find(|item| e.matches_element(item, cx).is_some())?;
                }
                Some(Captures::new())
            }
            Expr::Single(field) => (cx.grammar.slots(node, field).count() == 1).then(Captures::new),
            Expr::Same(a, b) => {
                let a = cx.grammar.slot(node, a)?;
                let b = cx.grammar.slot(node, b)?;
                // Two sides that start with different characters (but for a comment) are not the
                // same tokens: no need to walk them.
                let first = |e: &SyntaxElement| cx.text[e.text_range()].trim_start().bytes().next();
                if let (Some(x), Some(y)) = (first(&a), first(&b))
                    && x != y
                    && !matches!(x, b'#' | b'/')
                    && !matches!(y, b'#' | b'/')
                {
                    return None;
                }
                same_words(&a, &b, cx.grammar).then(Captures::new)
            }
            Expr::Empty => is_empty(node, cx.grammar).then(Captures::new),
            Expr::Bare => is_bare(node, cx.grammar).then(Captures::new),
            Expr::Commented => is_commented(node, cx).then(Captures::new),
            Expr::CellOutput => is_cell_output(node, cx).then(Captures::new),
            Expr::Inner(e) => e.matches_element(&unwrap_element(node, cx.grammar), cx),
            Expr::Token(_) => None,
        }
    }

    /// Like [`Expr::matches`] for a child that may be a token: a token satisfies `regex` (its
    /// text), `role` (a token tagged with it) and the combinators, nothing else.
    pub fn matches_element(&self, e: &SyntaxElement, cx: &Ctx<'_>) -> Option<Captures> {
        let SyntaxElement::Token(t) = e else {
            return self.matches(e.as_node()?, cx);
        };
        match self {
            Expr::Regex(re, _) => re.is_match(t.text()).then(Captures::new),
            Expr::InOption(name) => cx
                .options
                .list_has(name, t.text(), cx.grammar.is_case_insensitive())
                .then(Captures::new),
            Expr::Role(names, _) => names
                .iter()
                .any(|n| cx.grammar.has_tag(t.kind(), n))
                .then(Captures::new),
            Expr::All(list) => list.iter().try_fold(Captures::new(), |mut c, x| {
                c.extend(x.matches_element(e, cx)?);
                Some(c)
            }),
            Expr::Any(list) => list.iter().find_map(|x| x.matches_element(e, cx)),
            Expr::Not(x) => x.matches_element(e, cx).is_none().then(Captures::new),
            Expr::Inner(x) | Expr::Token(x) => x.matches_element(e, cx),
            _ => None,
        }
    }

    /// Is there a `regex` with `${NAME}` anywhere in this?
    pub fn templated(&self) -> bool {
        match self {
            Expr::RegexTemplate(..) => true,
            Expr::Inside(e)
            | Expr::Has(e)
            | Expr::Not(e)
            | Expr::Parent(e)
            | Expr::Child(e)
            | Expr::Inner(e)
            | Expr::Token(e) => e.templated(),
            Expr::All(list) | Expr::Any(list) => list.iter().any(Expr::templated),
            Expr::Fields(list) | Expr::Items(list) => list.iter().any(|(_, e)| e.templated()),
            _ => false,
        }
    }

    /// Can evaluating this cost more than linear in the node's size: a `$$$` run (all splits are
    /// tried) or an `inside`/`has` walk?
    pub fn superlinear(&self) -> bool {
        match self {
            Expr::Pattern(p) => p.metas().iter().any(|m| m.multi),
            Expr::Inside(_) | Expr::Has(_) => true,
            Expr::All(list) | Expr::Any(list) => list.iter().any(Expr::superlinear),
            Expr::Not(e) | Expr::Parent(e) | Expr::Child(e) | Expr::Inner(e) | Expr::Token(e) => {
                e.superlinear()
            }
            Expr::Fields(list) | Expr::Items(list) => list.iter().any(|(_, e)| e.superlinear()),
            Expr::Kind(_)
            | Expr::Regex(..)
            | Expr::RegexTemplate(..)
            | Expr::RegexSkip(..)
            | Expr::Doc(_)
            | Expr::Path(..)
            | Expr::OwnedFile(_)
            | Expr::Language(_)
            | Expr::KeyPath(_)
            | Expr::TopLevel(_)
            | Expr::TopLevelInOption(_)
            | Expr::Words(..)
            | Expr::Nth(_)
            | Expr::ChildToken(_)
            | Expr::Option(_)
            | Expr::InOption(_)
            | Expr::ParentKindNotInOption(_)
            | Expr::KindInOption(_)
            | Expr::RegexOption(..)
            | Expr::Rethrows
            | Expr::Role(..)
            | Expr::Operator(_)
            | Expr::Same(..)
            | Expr::Single(_)
            | Expr::Empty
            | Expr::Bare
            | Expr::Commented
            | Expr::CellOutput => false,
        }
    }

    /// The node kinds a match can start at, when the expression pins them down (the engine then
    /// calls the rule for those kinds only).
    pub fn kinds(&self) -> Option<Vec<SyntaxKind>> {
        match self {
            Expr::Pattern(p) => Some(vec![p.kind()]),
            Expr::Kind(k) => Some(vec![*k]),
            Expr::Role(_, kinds) => Some(kinds.clone()),
            Expr::All(list) => list.iter().find_map(Expr::kinds),
            Expr::Any(list) => {
                let mut kinds = Vec::new();
                for e in list {
                    kinds.extend(e.kinds()?);
                }
                Some(kinds)
            }
            _ => None,
        }
    }

    /// Every metavariable a match can capture: those of the patterns outside `has`, `child` and
    /// `not`, whose captures are dropped, and the groups of a `regex` (`$1`).
    pub fn metas(&self, out: &mut Vec<Meta>) {
        match self {
            Expr::Pattern(p) => out.extend(p.metas().iter().cloned()),
            Expr::TopLevel(entries) => {
                for (_, _, groups) in entries {
                    out.extend(groups.iter().filter(|n| !n.is_empty()).map(|name| Meta {
                        multi: false,
                        name: name.clone(),
                        transform: None,
                    }))
                }
            }
            Expr::Regex(_, groups) | Expr::Path(_, groups) => {
                out.extend(groups.iter().filter(|n| !n.is_empty()).map(|name| Meta {
                    multi: false,
                    name: name.clone(),
                    transform: None,
                }))
            }
            Expr::All(list) | Expr::Any(list) => list.iter().for_each(|e| e.metas(out)),
            Expr::Inside(e) | Expr::Parent(e) => e.metas(out),
            Expr::Kind(_)
            | Expr::RegexTemplate(..)
            | Expr::RegexSkip(..)
            | Expr::Doc(_)
            | Expr::OwnedFile(_)
            | Expr::Language(_)
            | Expr::KeyPath(_)
            | Expr::TopLevelInOption(_)
            | Expr::Words(..)
            | Expr::Nth(_)
            | Expr::Option(_)
            | Expr::InOption(_)
            | Expr::ParentKindNotInOption(_)
            | Expr::KindInOption(_)
            | Expr::RegexOption(..)
            | Expr::Rethrows
            | Expr::Has(_)
            | Expr::Child(_)
            | Expr::ChildToken(_)
            | Expr::Not(_)
            | Expr::Role(..)
            | Expr::Operator(_)
            | Expr::Fields(_)
            | Expr::Items(_)
            | Expr::Single(_)
            | Expr::Same(..)
            | Expr::Empty
            | Expr::Bare
            | Expr::Commented
            | Expr::CellOutput
            | Expr::Inner(_)
            | Expr::Token(_) => {}
        }
    }
}

/// Does `text` hold a run of letters, digits and `_` that starts with one of `words` (sorted;
/// lower case when `fold`)? A `words` match ends in such a word, so a text that holds none has no
/// match, and a regex need not be built for it.
pub fn holds_listed_word(text: &str, words: &[String], fold: bool) -> bool {
    let longest = words.iter().map(String::len).max().unwrap_or(0);
    if longest > 32 {
        return true; // not decided here
    }
    let mut first = [false; 256];
    for c in words.iter().filter_map(|w| w.as_bytes().first()) {
        first[usize::from(*c)] = true;
        first[usize::from(c.to_ascii_uppercase())] |= fold;
    }
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if !word(b[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && word(b[i]) {
            i += 1;
        }
        if !first[usize::from(b[start])] {
            continue;
        }
        let mut buf = [0u8; 32];
        let n = (i - start).min(longest);
        buf[..n].copy_from_slice(&b[start..start + n]);
        if fold {
            buf[..n].make_ascii_lowercase();
        }
        let run = std::str::from_utf8(&buf[..n]).unwrap_or("");
        if (1..=n).any(|l| {
            words
                .binary_search_by(|w| w.as_str().cmp(&run[..l]))
                .is_ok()
        }) {
            return true;
        }
    }
    false
}

/// The run of letters, digits and `_` at the end of `head`.
fn trailing_word(head: &str) -> &str {
    let start = head
        .bytes()
        .rposition(|b| !(b.is_ascii_alphanumeric() || b == b'_'))
        .map_or(0, |i| i + 1);
    &head[start..]
}

#[cfg(test)]
mod tests {
    use super::{Spec, holds_listed_word, trailing_word};

    #[test]
    fn the_word_is_the_end_of_the_match() {
        assert_eq!(trailing_word("[string]$Foo_1"), "Foo_1");
        assert_eq!(trailing_word("foreach ($_"), "_");
        assert_eq!(trailing_word("$"), "");
    }

    #[test]
    fn a_text_holds_a_listed_word_at_the_start_of_a_run() {
        let words: Vec<String> = ["_", "error", "this"].map(String::from).into();
        assert!(holds_listed_word("$x = $ERROR", &words, true));
        assert!(holds_listed_word("foreach ($_ in $y)", &words, true));
        assert!(holds_listed_word("$Errors", &words, true));
        assert!(!holds_listed_word("$x = $my_error + a_b", &words, true));
        assert!(!holds_listed_word("$ERROR", &words, false));
        assert!(!holds_listed_word("$x = 1é", &words, true));
    }

    #[test]
    fn a_words_atom_reads_regex_after_list_and_case() {
        let spec: Spec = serde_saphyr::from_str(
            "words: { regex: '^\\$\\w+', after: '^ =', list: [Error, Host], ignore-case: true }",
        )
        .unwrap();
        let w = spec.words.unwrap();
        assert_eq!(
            (w.regex.as_str(), w.after.as_deref()),
            ("^\\$\\w+", Some("^ ="))
        );
        assert_eq!(w.list, ["Error", "Host"]);
        assert!(w.ignore_case);
        assert!(serde_saphyr::from_str::<Spec>("words: { regex: x, list: [], other: 1 }").is_err());
    }
}
