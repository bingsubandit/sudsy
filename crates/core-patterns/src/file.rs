//! Pattern rule files: ast-grep-style YAML, one or more rules per file (documents separated by
//! `---`).
//!
//! ```yaml
//! id: no-console-writeline
//! language: csharp
//! message: Use the logger instead of Console.WriteLine($$$ARGS).
//! severity: warn                  # off | warn | error; the level when the config is silent
//! category: suspicious            # correctness | suspicious | style | cleanup | performance
//! rule:
//!   pattern: Console.WriteLine($$$ARGS)
//! constraints:                    # optional checks on what a metavariable captured
//!   ARGS: { regex: "^\"" }
//! fix: _logger.LogInformation($$$ARGS)
//! fix-kind: unsafe                # safe | unsafe | suggestion; unsafe when omitted
//! layout:                         # layout directives for the formatter (message becomes optional)
//!   - break-all on $CHAIN         # `<directive> [argument] [on $METAVARIABLE]`
//! report-on: first-token $X       # the diagnostic span: `$X`, `first-token` or `first-token $X`
//! fix-on: $X                      # the range the fix replaces (default: the matched node)
//! fix-trim-before: true           # the fix also takes the spaces and tabs before its range
//! options:                        # typed options, validated like a Rust rule's
//!   - { name: allowed, type: list, default: [], description: Names that are fine }
//! ```
//!
//! concept: pattern-rules
//! what: ast-grep style pattern rules: atoms, relations and combinators on the shared tree.
//! tools: ast-grep rules
//! reads: rulefiles:pattern

use crate::expr::{Ctx, Expr, STEP_BUDGET, Spec};
use crate::matcher::{Capture, Captures, SnippetParser};
use crate::metavar::{Meta, captured, names, template, transform};
use core_config::Level;
use core_format::Directive;
use core_rules::tree::{TraversalCache, significant_range};
use core_rules::{
    Category, Check, Edit, Family, Fix, FixKind, Layer, LayoutRole, Opt, OptionDecl, Params, Re,
    RegexCache, Rule, RuleContext, RuleMeta, RuleOptions,
};
use core_syntax::{Grammar, SyntaxElement, SyntaxKind, SyntaxNode, TextRange};
use serde::Deserialize;
use std::borrow::Cow;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct PatternError(pub String);

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum CategorySpec {
    Correctness,
    Suspicious,
    Style,
    Cleanup,
    Performance,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum FixKindSpec {
    Safe,
    Unsafe,
    Suggestion,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum LayerSpec {
    Binding,
    Types,
    Values,
    Flow,
    Project,
}

fn layers(specs: &[LayerSpec]) -> &'static [Layer] {
    let layers: Vec<Layer> = specs
        .iter()
        .map(|l| match l {
            LayerSpec::Binding => Layer::Binding,
            LayerSpec::Types => Layer::Types,
            LayerSpec::Values => Layer::Values,
            LayerSpec::Flow => Layer::Flow,
            LayerSpec::Project => Layer::Project,
        })
        .collect();
    Box::leak(layers.into_boxed_slice())
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Constraint {
    regex: Option<String>,
    #[serde(rename = "not-regex")]
    not_regex: Option<String>,
    kind: Option<String>,
    /// The captured text is an item of this list option (or equals this string option).
    #[serde(rename = "in-option")]
    in_option: Option<String>,
    /// The captured text matches the regex held by this `regex` option.
    #[serde(rename = "regex-option")]
    regex_option: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum OptionType {
    Bool,
    Int,
    String,
    List,
    Regex,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum DefaultSpec {
    Bool(bool),
    Int(i64),
    Str(String),
    List(Vec<String>),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OptionSpec {
    name: String,
    #[serde(rename = "type")]
    ty: OptionType,
    default: DefaultSpec,
    /// The allowed values of a `string` option, or of each item of a `list` option.
    choices: Option<Vec<String>>,
    description: String,
}

/// `token:`: report each own child (token or node) of the matched node that satisfies this, not the node.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TokenSpec {
    kind: Vec<String>,
    /// Characters: a node whose text has none of them is not read (a test cheaper than `regex`).
    #[serde(default)]
    needs: String,
    regex: Option<String>,
    #[serde(rename = "not-regex")]
    not_regex: Option<String>,
    /// The first own token of this kind is not read (a command's name).
    #[serde(rename = "skip-first")]
    skip_first: Option<String>,
    /// Read every descendant of the matched node, not only its own children.
    #[serde(default)]
    deep: bool,
}

struct TokenMatch {
    kinds: Vec<SyntaxKind>,
    needs: Vec<char>,
    regex: Option<Rx>,
    not_regex: Option<Rx>,
    skip_first: Option<SyntaxKind>,
    deep: bool,
    /// The names of the groups of `regex`, which a hit captures (`$1`, `$NAME`); `$0` is the child.
    groups: Vec<String>,
    /// Does a template or `report-on`/`fix-on` read `$0` or a group? Only then a hit builds them.
    hit_captures: bool,
}

/// A regex of a constraint or of `token:`. One with `${NAME}` in it (a capture of the rule,
/// escaped) is built for each match.
enum Rx {
    Fixed(Re),
    Template(String, RegexCache),
}

impl Rx {
    fn compile(source: &str, known: &dyn Fn(&str) -> bool) -> Result<Rx, String> {
        if !source.contains("${") {
            return Re::new(source)
                .map(Rx::Fixed)
                .map_err(|e| format!("regex `{source}`: {e}"));
        }
        let metas = names(source, true);
        check_template(&metas, known)?;
        Re::new(&template(source, |_| "x".into())).map_err(|e| format!("regex `{source}`: {e}"))?;
        Ok(Rx::Template(source.to_string(), RegexCache::default()))
    }

    fn is_match(&self, subject: &str, ascii: bool, captures: &Captures, text: &str) -> bool {
        match self {
            Rx::Fixed(re) => re.is_match_in(subject, ascii),
            Rx::Template(source, cache) => {
                let resolved = template(source, |m| regex::escape(&captured(m, captures, text)));
                cache.is_match(&resolved, subject)
            }
        }
    }
}

/// Every name of a template is captured (`known`) and every transform exists.
fn check_template(metas: &[Meta], known: &dyn Fn(&str) -> bool) -> Result<(), String> {
    for meta in metas.iter().filter(|m| m.captures()) {
        if !known(&meta.name) {
            return Err(format!(
                "`${}` is used in the message, fix or a regex but no pattern outside has/child/not captures it",
                meta.name
            ));
        }
        if let Some(t) = &meta.transform
            && transform(t, "").is_none()
        {
            return Err(format!("`{t}` is not a transform (`upper-snake`)"));
        }
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileSpec {
    id: String,
    /// Required in a user's file; a built-in file may leave it out (its crate's language).
    #[serde(default)]
    language: String,
    message: Option<String>,
    severity: Option<Level>,
    category: Option<CategorySpec>,
    description: Option<String>,
    why: Option<String>,
    example: Option<String>,
    rule: Option<Spec>,
    token: Option<TokenSpec>,
    /// Built-in rules only: the Rust family that implements the rule, with its `params`, in
    /// place of `rule`.
    family: Option<String>,
    #[serde(default)]
    params: BTreeMap<String, String>,
    #[serde(default)]
    requires: Vec<LayerSpec>,
    #[serde(default)]
    uses: Vec<LayerSpec>,
    #[serde(default)]
    constraints: BTreeMap<String, Constraint>,
    fix: Option<String>,
    /// A regex over the text of a hit whose named groups the `fix` template and `fix-on` name,
    /// instead of metavariables; built only when a fix is made.
    #[serde(rename = "fix-regex")]
    fix_regex: Option<String>,
    /// `fix-map` and `fix-map-on` of `fix-regex` (see `core_rules::text_fix`).
    #[serde(rename = "fix-map")]
    fix_map: Option<String>,
    /// `fix-all`: the `fix-regex` edit is made at every match in the text of the hit.
    #[serde(rename = "fix-all", default)]
    fix_all: bool,
    /// A rule that, when it matches the hit's node, withholds the fix: the finding stays.
    #[serde(rename = "fix-skip")]
    fix_skip: Option<Spec>,
    #[serde(rename = "fix-map-on")]
    fix_map_on: Option<String>,
    /// `fix-json-array` and `fix-json-shell` of `fix-regex` (see `core_rules::text_fix`).
    #[serde(rename = "fix-json-array")]
    fix_json_array: Option<String>,
    #[serde(rename = "fix-json-shell")]
    fix_json_shell: Option<String>,
    #[serde(rename = "fix-title")]
    fix_title: Option<String>,
    #[serde(rename = "fix-kind")]
    fix_kind: Option<FixKindSpec>,
    /// The fix is made only in a file read in one of these dialects or language versions
    /// (`LanguageHooks::language_version`); in any other the hit has no fix.
    #[serde(rename = "fix-versions", default)]
    fix_versions: Vec<String>,
    #[serde(default)]
    layout: Vec<String>,
    #[serde(rename = "report-on")]
    report_on: Option<String>,
    #[serde(rename = "fix-on")]
    fix_on: Option<String>,
    #[serde(rename = "fix-trim-before", default)]
    fix_trim_before: bool,
    /// An empty `fix` deletes the statement that holds the match, with its lines.
    #[serde(rename = "fix-statement", default)]
    fix_statement: bool,
    /// An empty `fix` with this text puts it as a block comment between the braces of the body
    /// (`fix-in`: the field that holds the body, default the match itself).
    #[serde(rename = "fix-comment")]
    fix_comment: Option<String>,
    #[serde(rename = "fix-in")]
    fix_in: Option<String>,
    /// An empty `fix` replaces the conditional by the branch that runs; the list options `truthy`
    /// and `falsy` hold the spellings of a constant test (`core_rules::keep_branch`).
    #[serde(rename = "fix-keep-branch", default)]
    fix_keep_branch: bool,
    /// An empty `fix` replaces a comparison of two literals by its result; the string options
    /// `true_literal` and `false_literal` spell it (`core_rules::literal_compare`).
    #[serde(rename = "fix-compare", default)]
    fix_compare: bool,
    #[serde(default)]
    options: Vec<OptionSpec>,
    /// Built-in shared rules only: the rule exists in a language only when its grammar has a
    /// `rule` row for it, which gives the language's level and option values.
    #[serde(rename = "per-language", default)]
    per_language: bool,
}

struct CompiledConstraint {
    regex: Option<Rx>,
    not_regex: Option<Rx>,
    kind: Option<SyntaxKind>,
    /// The list option (true) or string option (false) the capture must be in or equal.
    in_option: Option<(String, bool)>,
    /// The name of the `regex` option a constraint matches against, compiled once for each value.
    regex_option: Option<(String, RegexCache)>,
}

/// Where a diagnostic points: the matched node or what a metavariable captured, or the first
/// token of either.
struct ReportOn {
    first_token: bool,
    /// An empty span at the start.
    start: bool,
    target: Option<String>,
    /// The node in this slot of the matched node, parentheses looked through.
    field: Option<String>,
}

fn report_on(text: &str) -> Result<ReportOn, String> {
    let text = text.trim();
    if let Some(name) = text.strip_prefix("field ") {
        return Ok(ReportOn {
            first_token: false,
            start: false,
            target: None,
            field: Some(name.trim().to_string()),
        });
    }
    let (first_token, rest) = match text.strip_prefix("first-token") {
        Some(rest) => (true, rest.trim()),
        None => (false, text),
    };
    let (start, rest) = match rest.strip_prefix("start") {
        Some(rest) => (true, rest.trim()),
        None => (false, rest),
    };
    let target = match rest.strip_prefix('$') {
        _ if rest.is_empty() => None,
        Some(name) if !name.is_empty() => Some(name.to_string()),
        _ => {
            return Err(format!(
                "report-on `{text}`: write `$NAME`, `first-token`, `first-token $NAME`, `start`, `start $NAME` or `field NAME`"
            ));
        }
    };
    Ok(ReportOn {
        first_token,
        start,
        target,
        field: None,
    })
}

fn declared_options(specs: &[OptionSpec]) -> Result<&'static [OptionDecl], String> {
    let mut out: Vec<OptionDecl> = Vec::new();
    for o in specs {
        if out.iter().any(|d| d.name == o.name) {
            return Err(format!("option `{}` is declared twice", o.name));
        }
        let list = |items: &[String]| -> &'static [&'static str] {
            let items: Vec<&'static str> = items.iter().map(|s| leak(s.clone())).collect();
            Box::leak(items.into_boxed_slice())
        };
        let default = match (o.ty, &o.default) {
            (OptionType::Bool, DefaultSpec::Bool(b)) => Opt::Bool(*b),
            (OptionType::Int, DefaultSpec::Int(i)) => Opt::Int(*i),
            (OptionType::String | OptionType::Regex, DefaultSpec::Str(s)) => {
                Opt::Str(leak(s.clone()))
            }
            (OptionType::List, DefaultSpec::List(l)) => Opt::List(list(l)),
            _ => {
                return Err(format!(
                    "option `{}`: the default does not fit its type",
                    o.name
                ));
            }
        };
        let check = match (o.ty, &o.choices) {
            (OptionType::Regex, None) => Check::Regex,
            (OptionType::String | OptionType::List, Some(c)) => Check::OneOf(list(c)),
            (OptionType::Bool | OptionType::Int | OptionType::String | OptionType::List, None) => {
                Check::Any
            }
            _ => {
                return Err(format!(
                    "option `{}`: `choices` go with `string` and `list` only, and a `regex` has none",
                    o.name
                ));
            }
        };
        out.push(OptionDecl {
            name: leak(o.name.clone()),
            default,
            check,
            description: leak(o.description.clone()),
        });
    }
    Ok(Box::leak(out.into_boxed_slice()))
}

/// One `layout:` entry: a directive for the matched node, or for the node a metavariable
/// captured.
struct LayoutEntry {
    directive: Directive,
    target: Option<String>,
}

fn layout_entry(text: &str) -> Result<LayoutEntry, String> {
    let (directive, target) = match text.rsplit_once(" on ") {
        Some((d, t)) => {
            let name = t.trim().strip_prefix('$').filter(|n| !n.is_empty());
            let name = name.ok_or_else(|| {
                format!("layout `{text}`: `on` takes a metavariable like `$ITEMS`")
            })?;
            (d, Some(name.to_string()))
        }
        None => (text, None),
    };
    let directive = Directive::parse(directive).map_err(|e| format!("layout `{text}`: {e}"))?;
    Ok(LayoutEntry { directive, target })
}

struct FixTemplate {
    template: String,
    title: String,
    kind: FixKind,
    /// `fix-versions`.
    versions: Vec<String>,
    /// The metavariable whose capture the fix replaces; the matched node without it.
    on: Option<String>,
    /// `fix-on: field A.B`: the node in this slot path of the match is what the fix replaces; the
    /// template reads its text as `$0`.
    on_field: Option<String>,
    trim_before: bool,
    /// Delete the enclosing statement (`fix-statement`).
    statement: bool,
    /// `fix-comment` and `fix-in`.
    comment: Option<(String, Option<String>)>,
    /// `fix-keep-branch`.
    keep_branch: bool,
    /// `fix-compare`.
    compare: bool,
    /// The metavariables the template names: a hit that did not capture one of them (a `regex` group
    /// of an optional part) is reported without the fix.
    names: Vec<String>,
    /// `fix-regex`: the fix is made from the text of the hit.
    text: Option<core_rules::text_fix::TextFix>,
}

/// What compiling the patterns of a rule gives; needs the language's parser.
impl Body {
    /// A regex of the rule that every matching node's text must contain (see [`Expr::required`]):
    /// the expression's, or the `token` regex, which is read in the text below the node.
    fn required(&self) -> Option<&Re> {
        self.expr
            .required()
            .or_else(|| match self.token.as_ref()?.regex.as_ref()? {
                Rx::Fixed(re) if re.is_local() => Some(re),
                _ => None,
            })
    }
}

struct Body {
    kinds: Vec<SyntaxKind>,
    expr: Expr,
    /// Can matching cost more than linear (see [`STEP_BUDGET`])? Only then is it metered.
    metered: bool,
    /// Does a `regex` read `${NAME}`? Only then do the atoms of an `all` record what they captured.
    templated: bool,
    constraints: BTreeMap<String, CompiledConstraint>,
    fix: Option<FixTemplate>,
    fix_skip: Option<Expr>,
    layout: Vec<LayoutEntry>,
    report_on: Option<ReportOn>,
    token: Option<TokenMatch>,
}

/// The text of a rule, read in full when its patterns compile.
enum Source {
    Spec(Box<FileSpec>),
    Doc(&'static str),
}

/// A rule whose patterns are not compiled yet.
struct Pending {
    source: Source,
    parser: Arc<dyn SnippetParser + Send + Sync>,
}

/// A rule read from a pattern file. It is an ordinary [`Rule`]: the engine, the config and the
/// fix loop treat it like a built-in one.
pub struct PatternRule {
    meta: &'static RuleMeta,
    /// `None`: a layout-only rule.
    message: Option<Cow<'static, str>>,
    has_layout: bool,
    /// The compiled patterns: at once for a rule of a project's pattern file, on first use for
    /// a built-in rule (compiling parses snippets, which for C# starts the worker). A failed
    /// compile is not kept: the next file tries again, since the worker may be back.
    body: OnceLock<Body>,
    /// Why the last attempt to compile failed.
    failure: Mutex<Option<String>>,
    pending: Option<Pending>,
    /// Top-level keys the file's text must contain for the rule to match at all (read from the
    /// spec, so the rule is skipped before its patterns compile).
    needs_keys: Vec<String>,
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn compile_constraint(
    name: &str,
    c: &Constraint,
    parser: &dyn SnippetParser,
    options: &[OptionDecl],
    known: &dyn Fn(&str) -> bool,
) -> Result<CompiledConstraint, String> {
    let regex = |text: &Option<String>| {
        text.as_deref()
            .map(|t| Rx::compile(t, known).map_err(|e| format!("constraint {name}: {e}")))
            .transpose()
    };
    let kind =
        c.kind
            .as_deref()
            .map(|k| {
                parser.grammar().kind_by_name(k).ok_or_else(|| {
                    format!("constraint {name}: `{k}` is not a kind of the language")
                })
            })
            .transpose()?;
    let option = |option: &Option<String>, what: &str| {
        option
            .as_deref()
            .map(|n| {
                options
                    .iter()
                    .find(|d| d.name == n)
                    .ok_or_else(|| format!("constraint {name}: {what} `{n}` is not declared"))
            })
            .transpose()
    };
    let in_option = option(&c.in_option, "in-option")?
        .map(|d| match d.default {
            Opt::List(_) => Ok((d.name.to_string(), true)),
            Opt::Str(_) if d.check != Check::Regex => Ok((d.name.to_string(), false)),
            _ => Err(format!(
                "constraint {name}: in-option `{}` must be a `list` or `string` option",
                d.name
            )),
        })
        .transpose()?;
    let regex_option = option(&c.regex_option, "regex-option")?
        .map(|d| {
            if d.check == Check::Regex {
                Ok((d.name.to_string(), RegexCache::default()))
            } else {
                Err(format!(
                    "constraint {name}: regex-option `{}` must be a `regex` option",
                    d.name
                ))
            }
        })
        .transpose()?;
    Ok(CompiledConstraint {
        regex: regex(&c.regex)?,
        not_regex: regex(&c.not_regex)?,
        kind,
        in_option,
        regex_option,
    })
}

fn compile_body(
    spec: &FileSpec,
    parser: &dyn SnippetParser,
    options: &[OptionDecl],
    builtin: bool,
) -> Result<Body, String> {
    let rule = spec.rule.as_ref().ok_or("the rule has no `rule:`")?;
    let expr = Expr::compile(rule, parser, options, builtin)?;
    let mut captured = Vec::new();
    expr.metas(&mut captured);
    let known = |name: &str| captured.iter().any(|m| m.name == name);
    if spec.message.is_none() && (spec.layout.is_empty() || spec.fix.is_some()) {
        return Err(
            "give the rule a `message` (a layout-only rule needs `layout:` and no `fix`)".into(),
        );
    }
    let layout = spec
        .layout
        .iter()
        .map(|t| layout_entry(t))
        .collect::<Result<Vec<_>, _>>()?;
    for name in layout.iter().filter_map(|e| e.target.as_deref()) {
        if !known(name) {
            return Err(format!(
                "layout targets `${name}`, which no pattern outside inside/has/not captures"
            ));
        }
    }
    let report_on = spec.report_on.as_deref().map(report_on).transpose()?;
    let token = spec
        .token
        .as_ref()
        .map(|t| compile_token(t, parser, &known))
        .transpose()?;
    if token.is_some() && (spec.message.is_none() || !spec.layout.is_empty()) {
        return Err("`token` needs a `message` and goes without `layout`".into());
    }
    // What a hit of `token` captures besides the rule: the child (`$0`) and the groups of `regex`.
    let rule_known = known;
    let known = |name: &str| {
        rule_known(name)
            || token
                .as_ref()
                .is_some_and(|t| name == "0" || t.groups.iter().any(|g| g == name))
    };
    if report_on.is_some() && spec.message.is_none() {
        return Err("`report-on` needs a `message`".into());
    }
    if (spec.fix_on.is_some() || spec.fix_trim_before) && spec.fix.is_none() {
        return Err("`fix-on` and `fix-trim-before` need a `fix`".into());
    }
    if !spec.fix_versions.is_empty() && spec.fix.is_none() {
        return Err("`fix-versions` needs a `fix`".into());
    }
    if spec.fix_statement && spec.fix.as_deref() != Some("") {
        return Err("`fix-statement` goes with `fix: ''`".into());
    }
    if (spec.fix_keep_branch || spec.fix_compare) && spec.fix.as_deref() != Some("") {
        return Err("`fix-keep-branch` and `fix-compare` go with `fix: ''`".into());
    }
    if (spec.fix_comment.is_some() || spec.fix_in.is_some())
        && (spec.fix.as_deref() != Some("") || spec.fix_comment.is_none())
    {
        return Err("`fix-comment` and `fix-in` go together with `fix: ''`".into());
    }
    if spec.fix_regex.is_some() && (spec.fix.is_none() || spec.fix_trim_before) {
        return Err("`fix-regex` needs a `fix`, and not `fix-trim-before`".into());
    }
    let fix_field = spec
        .fix_on
        .as_deref()
        .filter(|_| spec.fix_regex.is_none())
        .and_then(|t| t.trim().strip_prefix("field "))
        .map(|f| f.trim().to_string());
    let fix_on = spec
        .fix_on
        .as_deref()
        .filter(|_| spec.fix_regex.is_none() && fix_field.is_none())
        .map(|t| {
            t.trim()
                .strip_prefix('$')
                .filter(|n| !n.is_empty())
                .map(str::to_string)
                .ok_or_else(|| format!("fix-on `{t}`: write a metavariable like `$NAME`"))
        })
        .transpose()?;
    let targets = report_on
        .iter()
        .filter_map(|r| r.target.as_deref())
        .chain(fix_on.as_deref());
    for name in targets {
        if !known(name) {
            return Err(format!(
                "`${name}` is used by report-on or fix-on but no pattern outside inside/has/not captures it"
            ));
        }
    }
    let fix_text = spec.fix.as_ref().filter(|_| spec.fix_regex.is_none());
    let template_uses = [spec.message.as_ref(), fix_text];
    let field_known = |name: &str| known(name) || (fix_field.is_some() && name == "0");
    for text in template_uses.into_iter().flatten() {
        check_template(&names(text, true), &field_known)?;
    }
    let mut constraints = BTreeMap::new();
    for (name, c) in &spec.constraints {
        if !rule_known(name) {
            return Err(format!(
                "constraint on `${name}`, which no pattern captures"
            ));
        }
        let compiled = compile_constraint(name, c, parser, options, &rule_known)?;
        constraints.insert(name.clone(), compiled);
    }
    let mut token = token;
    if let Some(t) = &mut token {
        let of_hit = |n: &str| n == "0" || t.groups.iter().any(|g| g == n);
        let used = [spec.message.as_deref(), fix_text.map(String::as_str)]
            .into_iter()
            .flatten()
            .flat_map(|text| names(text, true))
            .map(|m| m.name)
            .chain(report_on.iter().filter_map(|r| r.target.clone()))
            .chain(fix_on.clone());
        t.hit_captures = used.into_iter().any(|n| of_hit(&n));
    }
    let mut kinds = expr.kinds().ok_or(
        "the rule must say where it starts: give it a `pattern` or a `kind` (at the top, or in every branch of `any`), so that it runs on nodes of those kinds only",
    )?;
    kinds.sort();
    kinds.dedup();
    let text = match (&spec.fix_regex, &spec.fix) {
        (Some(re), Some(template)) => Some(
            core_rules::text_fix::TextFix::new(re, template.clone(), spec.fix_on.clone(), None)?
                .with_all(spec.fix_all)
                .with_map(spec.fix_map_on.clone(), spec.fix_map.clone())?
                .with_json(spec.fix_json_array.clone(), spec.fix_json_shell.clone())?,
        ),
        _ => None,
    };
    let fix = spec.fix.as_ref().map(|template| FixTemplate {
        title: spec
            .fix_title
            .clone()
            .unwrap_or_else(|| "Apply the rule's fix".into()),
        kind: fix_kind(spec.fix_kind),
        versions: spec.fix_versions.clone(),
        template: template.clone(),
        on: fix_on,
        on_field: fix_field,
        trim_before: spec.fix_trim_before,
        statement: spec.fix_statement,
        comment: spec.fix_comment.clone().map(|c| (c, spec.fix_in.clone())),
        keep_branch: spec.fix_keep_branch,
        compare: spec.fix_compare,
        names: names(template, true)
            .into_iter()
            .map(|m| m.name)
            .filter(|_| text.is_none())
            .collect(),
        text,
    });
    Ok(Body {
        kinds,
        metered: expr.superlinear(),
        templated: expr.templated(),
        expr,
        constraints,
        fix,
        fix_skip: spec
            .fix_skip
            .as_ref()
            .map(|s| Expr::compile(s, parser, options, builtin))
            .transpose()?,
        layout,
        report_on,
        token,
    })
}

fn compile_token(
    t: &TokenSpec,
    parser: &dyn SnippetParser,
    known: &dyn Fn(&str) -> bool,
) -> Result<TokenMatch, String> {
    let re = |r: &Option<String>| {
        r.as_deref()
            .map(|r| Rx::compile(r, known).map_err(|e| format!("token {e}")))
            .transpose()
    };
    let regex = re(&t.regex)?;
    let groups = match &regex {
        Some(Rx::Fixed(re)) => re.groups(),
        _ => Vec::new(),
    };
    let kind = |n: &String| {
        parser
            .grammar()
            .kind_by_name(n)
            .ok_or_else(|| format!("`{n}` is not a kind of the language"))
    };
    let kinds = t.kind.iter().map(kind).collect::<Result<_, _>>()?;
    Ok(TokenMatch {
        kinds,
        needs: t.needs.chars().collect(),
        regex,
        not_regex: re(&t.not_regex)?,
        skip_first: t.skip_first.as_ref().map(kind).transpose()?,
        deep: t.deep,
        groups,
        hit_captures: false,
    })
}

fn fix_kind(spec: Option<FixKindSpec>) -> FixKind {
    match spec.unwrap_or(FixKindSpec::Unsafe) {
        FixKindSpec::Safe => FixKind::Safe,
        FixKindSpec::Unsafe => FixKind::Unsafe,
        FixKindSpec::Suggestion => FixKind::Suggestion,
    }
}

/// Everything a rule shows without its patterns: the metadata, with the options declared.
fn meta_of(spec: &FileSpec) -> Result<&'static RuleMeta, String> {
    let summary = spec
        .message
        .clone()
        .unwrap_or_else(|| format!("Layout: {}", spec.layout.join(", ")));
    let description = spec.description.clone().unwrap_or_else(|| summary.clone());
    let example = spec.example.clone().unwrap_or_else(|| {
        let pattern = spec
            .rule
            .as_ref()
            .and_then(|r| r.pattern.as_deref())
            .unwrap_or("(see the rule file)");
        format!("{pattern}\n{summary}")
    });
    Ok(Box::leak(Box::new(RuleMeta {
        id: leak(spec.id.clone()),
        category: match spec.category.unwrap_or(CategorySpec::Style) {
            CategorySpec::Correctness => Category::Correctness,
            CategorySpec::Suspicious => Category::Suspicious,
            CategorySpec::Style => Category::Style,
            CategorySpec::Cleanup => Category::Cleanup,
            CategorySpec::Performance => Category::Performance,
        },
        description: leak(description),
        why: leak(spec.why.clone().unwrap_or_default()),
        source: "",
        example: leak(example),
        default_level: spec.severity.unwrap_or(Level::Warn),
        fix: if spec.family.is_some() {
            spec.fix_kind.map(|k| fix_kind(Some(k)))
        } else {
            spec.fix.as_ref().map(|_| fix_kind(spec.fix_kind))
        },
        requires: layers(&spec.requires),
        uses: layers(&spec.uses),
        options: declared_options(&spec.options)?,
    })))
}

fn read_specs(source: &str) -> Result<Vec<FileSpec>, PatternError> {
    let mut options = serde_saphyr::Options::default();
    options.strict_booleans = true;
    let specs: Vec<FileSpec> =
        serde_saphyr::from_multiple_with_options(source, options).map_err(|e| {
            PatternError(match e.location() {
                Some(l) => format!("{}:{}: {e}", l.line(), l.column()),
                None => e.to_string(),
            })
        })?;
    if specs.is_empty() {
        return Err(PatternError("the file holds no rule".into()));
    }
    for s in &specs {
        let pattern_keys = s.rule.is_some()
            || s.fix.is_some()
            || !s.layout.is_empty()
            || s.report_on.is_some()
            || s.token.is_some()
            || !s.constraints.is_empty();
        let err = |m: &str| Err(PatternError(format!("rule `{}`: {m}", s.id)));
        match (&s.family, pattern_keys) {
            (Some(_), true) => {
                return err(
                    "`family` takes `params`, not `rule`, `fix`, `layout`, `constraints` or `report-on`",
                );
            }
            (None, _) if !s.params.is_empty() => return err("`params` go with `family`"),
            (None, _) if s.rule.is_none() => {
                return err("give the rule a `rule:` (or a `family:`)");
            }
            _ => {}
        }
    }
    Ok(specs)
}

/// Reads the rules of one file. `parser_of` gives the snippet parser of a language, `None` for
/// a language Sudsy does not have. Returns `(language, rule)` in file order.
pub fn load<'p>(
    source: &str,
    parser_of: &dyn Fn(&str) -> Option<&'p dyn SnippetParser>,
) -> Result<Vec<(String, PatternRule)>, PatternError> {
    read_specs(source)?
        .into_iter()
        .map(|spec| {
            let (id, language) = (spec.id.clone(), spec.language.clone());
            if language.is_empty() {
                return Err(PatternError(format!(
                    "rule `{id}`: give the rule a `language:`"
                )));
            }
            if spec.family.is_some() {
                return Err(PatternError(format!(
                    "rule `{id}`: `family` is for built-in rules"
                )));
            }
            let parser = parser_of(&language).ok_or_else(|| {
                PatternError(format!("rule `{id}`: unknown language `{language}`"))
            })?;
            let rule = compile_eager(spec, parser)
                .map_err(|e| PatternError(format!("rule `{id}`: {e}")))?;
            Ok((language, rule))
        })
        .collect()
}

fn compile_eager(spec: FileSpec, parser: &dyn SnippetParser) -> Result<PatternRule, String> {
    let meta = meta_of(&spec)?;
    let body = compile_body(&spec, parser, meta.options, false)?;
    Ok(PatternRule {
        meta,
        message: spec.message.map(Cow::Owned),
        has_layout: !spec.layout.is_empty(),
        body: OnceLock::from(body),
        failure: Mutex::default(),
        needs_keys: Vec::new(),
        pending: None,
    })
}

/// Reads the rules of a built-in rule file, of `language`, without compiling their patterns:
/// the metadata (options included) is there at once, and the patterns compile when the rule
/// first runs, through `parser`. Compiling parses snippets with the language's provider, which
/// for C# starts the worker, so a run that never lints C# never pays for it. A rule with `family`
/// is built by that one of `families` instead (it has no patterns).
pub fn load_lazy(
    source: &'static str,
    language: &str,
    parser: &Arc<dyn SnippetParser + Send + Sync>,
    families: &[Family],
) -> Result<Vec<Box<dyn Rule>>, PatternError> {
    // A default-off rule of plain top-level scalars and a `rule` or `token` body is listed from its
    // scalars, and read in full when its rule first runs: reading every document of every
    // language's files costs more than the rules that never run.
    let mut rules: Vec<Box<dyn Rule>> = Vec::new();
    let docs = documents(source);
    let lights: Vec<Option<Light>> = docs.iter().map(|d| light(d, parser.grammar())).collect();
    let at = |d: &str| d.as_ptr() as usize - source.as_ptr() as usize;
    let mut lights = lights.into_iter().enumerate().peekable();
    while let Some((i, light)) = lights.next() {
        if let Some(light) = light {
            if let Some(name) = &light.family {
                if !families.iter().any(|f| f.name == &**name) {
                    return Err(PatternError(format!(
                        "rule `{}`: unknown family `{name}`",
                        light.id
                    )));
                }
                rules.push(Box::new(LazyFamily {
                    meta: light.meta(),
                    doc: docs[i],
                    language: language.into(),
                    parser: parser.clone(),
                    families: families.to_vec(),
                    built: OnceLock::new(),
                }));
                continue;
            }
            rules.push(Box::new(PatternRule {
                meta: light.meta(),
                message: Some(light.message),
                has_layout: false,
                body: OnceLock::new(),
                failure: Mutex::default(),
                needs_keys: Vec::new(),
                pending: Some(Pending {
                    source: Source::Doc(docs[i]),
                    parser: parser.clone(),
                }),
            }));
            continue;
        }
        // The documents that are read in full go through one parse, as a run.
        let mut last = i;
        while let Some((j, _)) = lights.next_if(|(_, l)| l.is_none()) {
            last = j;
        }
        let run = &source[at(docs[i])..at(docs[last]) + docs[last].len()];
        rules.extend(load_full(run, language, parser, families)?);
    }
    Ok(rules)
}

/// The documents of a multi-document file.
fn documents(source: &'static str) -> Vec<&'static str> {
    let mut out = Vec::new();
    let mut start = 0;
    for (at, _) in source.match_indices("---") {
        let end = source[at..].find('\n').map_or(source.len(), |n| at + n + 1);
        if (at == 0 || source.as_bytes()[at - 1] == b'\n') && source[at..end].trim_end() == "---" {
            out.push(&source[start..at]);
            start = end;
        }
    }
    out.push(&source[start..]);
    out.retain(|d| {
        d.lines()
            .any(|l| !l.trim().is_empty() && !l.starts_with('#'))
    });
    out
}

/// The value of a one-line scalar that reads the same in every YAML way of writing it, borrowed
/// from the text unless a quote is doubled.
fn scalar(text: &'static str) -> Option<Cow<'static, str>> {
    let t = text.trim_end();
    if let Some(inner) = t.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')) {
        if !inner.contains('\'') {
            return Some(Cow::Borrowed(inner));
        }
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\'' && chars.next() != Some('\'') {
                return None;
            }
            out.push(c);
        }
        return Some(Cow::Owned(out));
    }
    if let Some(inner) = t.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        return (!inner.contains(['"', '\\'])).then_some(Cow::Borrowed(inner));
    }
    let first = t.chars().next()?;
    let plain = !"{[&*!|>%@`#'\"-?:,".contains(first)
        && !t.contains(": ")
        && !t.contains(" #")
        && !t.ends_with(':')
        && !matches!(t, "true" | "false" | "null" | "~" | "yes" | "no");
    plain.then_some(Cow::Borrowed(t))
}

/// What the scalars of a default-off rule give: the metadata and the message, borrowed from the
/// rule file.
struct Light {
    id: Cow<'static, str>,
    message: Cow<'static, str>,
    description: Option<Cow<'static, str>>,
    why: Option<Cow<'static, str>>,
    /// The document, when a `description` or `why` is a `>-` block: those are folded from it when
    /// a page asks (`RuleMeta::source`), so a run that only lints never reads them.
    source: &'static str,
    example: Cow<'static, str>,
    category: Category,
    /// The Rust family that builds the rule (a `family` document, which has no `rule`).
    family: Option<Cow<'static, str>>,
    options: &'static [OptionDecl],
}

impl Light {
    fn meta(&self) -> &'static RuleMeta {
        let leak = |c: &Cow<'static, str>| -> &'static str {
            match c {
                Cow::Borrowed(s) => s,
                Cow::Owned(s) => self::leak(s.clone()),
            }
        };
        Box::leak(Box::new(RuleMeta {
            id: leak(&self.id),
            category: self.category,
            description: leak(self.description.as_ref().unwrap_or(&self.message)),
            why: self.why.as_ref().map_or("", leak),
            source: self.source,
            example: leak(&self.example),
            default_level: Level::Off,
            fix: None,
            requires: &[],
            uses: &[],
            options: self.options,
        }))
    }
}

/// The `options:` of a default-off rule read from its lines, when every option is of the plain
/// shape (`name`, `type` list, string, bool or int, a one-line `description` scalar, a `default`
/// of plain words in `[ ]` or a one-line scalar): the words are borrowed from the rule file, so a
/// run that never uses the rule does not read its tables. `None` for anything else (a `choices`,
/// a quoted word, a `regex`): the rule is then read in full.
fn light_options(lines: &[&'static str]) -> Option<&'static [OptionDecl]> {
    let mut out: Vec<OptionDecl> = Vec::new();
    let mut it = lines.iter().copied().peekable();
    while let Some(line) = it.next() {
        let head = line.trim_start();
        if head.is_empty() || head.starts_with('#') {
            continue;
        }
        let name = scalar(head.strip_prefix("- name:")?.trim_start())?;
        let (mut ty, mut description, mut default) = (None, None, None);
        while let Some(line) = it.next_if(|l| !l.trim_start().starts_with("- ")) {
            let t = line.trim_start();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            let (key, value) = t.split_once(':')?;
            let value = value.trim_start();
            match key {
                "type" => ty = Some(value.trim_end()),
                "description" => description = Some(scalar(value)?),
                "default" => {
                    default = Some(match value.strip_prefix('[') {
                        Some(rest) => Opt::List(light_words(rest, &mut it)?),
                        None => match value.trim_end() {
                            "true" => Opt::Bool(true),
                            "false" => Opt::Bool(false),
                            n if n.parse::<i64>().is_ok() => Opt::Int(n.parse().ok()?),
                            _ => Opt::Str(match scalar(value)? {
                                Cow::Borrowed(s) => s,
                                Cow::Owned(s) => leak(s),
                            }),
                        },
                    });
                }
                _ => return None,
            }
        }
        let default = default?;
        let fits = matches!(
            (ty?, default),
            ("list", Opt::List(_))
                | ("string", Opt::Str(_))
                | ("bool", Opt::Bool(_))
                | ("int", Opt::Int(_))
        );
        if !fits || out.iter().any(|d| d.name == &*name) {
            return None;
        }
        out.push(OptionDecl {
            name: match name {
                Cow::Borrowed(s) => s,
                Cow::Owned(s) => leak(s),
            },
            default,
            check: Check::Any,
            description: match description? {
                Cow::Borrowed(s) => s,
                Cow::Owned(s) => leak(s),
            },
        });
    }
    Some(Box::leak(out.into_boxed_slice()))
}

/// The plain words of a `[ ... ]` list that starts with `first` and may go on in the next lines.
fn light_words(
    first: &'static str,
    lines: &mut std::iter::Peekable<impl Iterator<Item = &'static str>>,
) -> Option<&'static [&'static str]> {
    let mut words: Vec<&'static str> = Vec::new();
    let mut part = Some(first);
    while let Some(text) = part {
        let (text, closed) = match text.split_once(']') {
            Some((before, after)) if after.trim().is_empty() => (before, true),
            Some(_) => return None,
            None => (text, false),
        };
        for w in text.split(',').map(str::trim).filter(|w| !w.is_empty()) {
            let plain = w.starts_with(|c: char| c.is_ascii_alphabetic())
                && w.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | '/'))
                && !matches!(
                    w,
                    "true" | "false" | "null" | "yes" | "no" | "on" | "off" | "y" | "n"
                );
            if !plain {
                return None;
            }
            words.push(w);
        }
        if closed {
            return Some(Box::leak(words.into_boxed_slice()));
        }
        part = lines.next();
    }
    None
}

/// The spec of a document of a rule that is off by default, only plain top-level scalars, `report-on`, a `rule` or `token` body and plain `options`, for
/// a language that gives its rules no row; `None` for any other document.
fn light(doc: &'static str, grammar: &core_syntax::Grammar) -> Option<Light> {
    if doc.contains("needs-role") || doc.starts_with("role:") || doc.contains("\nrole:") {
        return None;
    }
    let (mut id, mut message, mut description, mut why, mut example) =
        (None, None, None, None, None);
    let (mut has_rule, mut inside, mut off) = (false, false, false);
    let mut family = None;
    let mut lazy = false;
    let mut category = Category::Style;
    let mut option_lines: Vec<&'static str> = Vec::new();
    let mut in_options = false;
    let mut lines = doc.lines().peekable();
    while let Some(line) = lines.next() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with([' ', '\t']) {
            if inside {
                if in_options {
                    option_lines.push(line);
                }
                continue;
            }
            return None;
        }
        let (key, value) = line.split_once(':')?;
        let value = value.trim_start();
        inside = false;
        in_options = key == "options";
        match key {
            "options" if value.is_empty() => inside = true,
            // Read in full when the rule first runs.
            "report-on" => {}
            "rule" => (has_rule, inside) = (true, true),
            "token" => inside = true,
            "family" => family = Some(scalar(value)?),
            "params" => inside = true,
            "id" => id = Some(scalar(value)?),
            "message" => message = Some(scalar(value)?),
            "description" | "why" if value.trim_end() == ">-" => {
                while lines
                    .next_if(|l| l.trim().is_empty() || l.starts_with(' '))
                    .is_some()
                {}
                lazy = true;
            }
            "description" => description = Some(scalar(value)?),
            "why" => why = Some(scalar(value)?),
            "example" => example = Some(scalar(value)?),
            "severity" => off = &*scalar(value)? == "off",
            "category" => {
                category = match &*scalar(value)? {
                    "correctness" => Category::Correctness,
                    "suspicious" => Category::Suspicious,
                    "style" => Category::Style,
                    "cleanup" => Category::Cleanup,
                    "performance" => Category::Performance,
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
    let id = id?;
    if has_rule == family.is_some() || !off || grammar.rule_row(&id).is_some() {
        return None;
    }
    let options = if option_lines.is_empty() {
        &[]
    } else {
        light_options(&option_lines)?
    };
    Some(Light {
        options,
        id,
        message: message?,
        description,
        why,
        source: if lazy { doc } else { "" },
        example: example?,
        category,
        family,
    })
}

/// A default-off rule of a family, listed from the scalars of its document: the family builds it
/// (and the document is read in full) when the rule first runs.
struct LazyFamily {
    meta: &'static RuleMeta,
    doc: &'static str,
    language: String,
    parser: Arc<dyn SnippetParser + Send + Sync>,
    families: Vec<Family>,
    built: OnceLock<Box<dyn Rule>>,
}

impl LazyFamily {
    fn rule(&self) -> &dyn Rule {
        &**self.built.get_or_init(|| {
            load_full(self.doc, &self.language, &self.parser, &self.families)
                .unwrap_or_else(|e| panic!("built-in pattern file: {e}"))
                .remove(0)
        })
    }
}

impl Rule for LazyFamily {
    fn meta(&self) -> &'static RuleMeta {
        self.meta
    }
    fn layout_role(&self) -> LayoutRole {
        self.rule().layout_role()
    }
    fn formats(&self) -> bool {
        self.rule().formats()
    }
    fn format_kinds(&self, grammar: &Grammar) -> Vec<SyntaxKind> {
        self.rule().format_kinds(grammar)
    }
    fn format_applies(
        &self,
        grammar: &Grammar,
        text: &str,
        own: &RuleOptions,
        format: &core_config::ResolvedOptions,
    ) -> bool {
        self.rule().format_applies(grammar, text, own, format)
    }
    fn kinds(&self) -> &[SyntaxKind] {
        self.rule().kinds()
    }
    fn tags(&self) -> &[&'static str] {
        self.rule().tags()
    }
    fn unavailable(&self) -> Option<String> {
        self.rule().unavailable()
    }
    fn applies_to_text(&self, text: &str) -> bool {
        self.rule().applies_to_text(text)
    }
    fn applies_to_file(&self, text: &str, ranges: &TraversalCache) -> bool {
        self.rule().applies_to_file(text, ranges)
    }
    fn text_hits(&self, text: &str, ascii: &mut dyn FnMut() -> bool, out: &mut Vec<u32>) -> bool {
        self.rule().text_hits(text, ascii, out)
    }
    fn reads_embedded(&self) -> bool {
        self.rule().reads_embedded()
    }
    fn reads_formatted(&self) -> bool {
        self.rule().reads_formatted()
    }
    fn reads_index(&self) -> bool {
        self.rule().reads_index()
    }
    fn check_index(
        &self,
        index: &dyn core_rules::index_rules::IndexView,
        ctx: &mut RuleContext<'_>,
    ) {
        self.rule().check_index(index, ctx);
    }
    fn bodies(&self) -> bool {
        self.rule().bodies()
    }
    fn check(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        self.rule().check(node, ctx);
    }
    fn check_file(&self, file: &core_rules::FileContext<'_>, ctx: &mut RuleContext<'_>) {
        self.rule().check_file(file, ctx);
    }
    fn check_body(&self, body: &core_rules::BodyContext<'_>, ctx: &mut RuleContext<'_>) {
        self.rule().check_body(body, ctx);
    }
    fn scope(&self) -> core_rules::Scope {
        self.rule().scope()
    }
    fn collect(&self, file: &core_rules::FileContext<'_>, facts: &mut core_rules::ProjectFacts) {
        self.rule().collect(file, facts);
    }
    fn finish(&self, facts: &core_rules::ProjectFacts, ctx: &mut core_rules::ProjectContext<'_>) {
        self.rule().finish(facts, ctx);
    }
}

fn load_full(
    source: &str,
    language: &str,
    parser: &Arc<dyn SnippetParser + Send + Sync>,
    families: &[Family],
) -> Result<Vec<Box<dyn Rule>>, PatternError> {
    read_specs(source)?
        .into_iter()
        // A rule written on roles that no node of the language has is not part of the language.
        .filter(|spec| {
            let rule = spec.rule.as_ref();
            let grammar = parser.grammar();
            let has = |n: &String| !grammar.nodes_with_tag(n).is_empty();
            rule.and_then(|r| r.role.as_ref())
                .is_none_or(|r| r.list().iter().any(has))
                && rule
                    .and_then(|r| r.needs_role.as_ref())
                    .is_none_or(|r| r.list().iter().all(has))
        })
        .filter(|spec| !spec.per_language || parser.grammar().rule_row(&spec.id).is_some())
        .map(|mut spec| {
            let id = spec.id.clone();
            let err = |e: String| PatternError(format!("rule `{id}`: {e}"));
            apply_row(&mut spec, parser.grammar()).map_err(err)?;
            if spec.language.is_empty() {
                spec.language = language.to_string();
            }
            if spec.language != language {
                return Err(err(format!("language must be `{language}`")));
            }
            if !spec.layout.is_empty() {
                return Err(err("a built-in rule cannot have `layout`".into()));
            }
            let meta = meta_of(&spec).map_err(err)?;
            if let Some(name) = &spec.family {
                let family = families.iter().find(|f| f.name == *name);
                let family = family.ok_or_else(|| err(format!("unknown family `{name}`")))?;
                let mut params = spec.params.clone();
                params.extend(spec.message.clone().map(|m| ("message".to_string(), m)));
                return (family.build)(meta, Params::new(params)).map_err(err);
            }
            Ok(Box::new(PatternRule {
                meta,
                message: spec.message.clone().map(Cow::Owned),
                has_layout: !spec.layout.is_empty(),
                body: OnceLock::new(),
                failure: Mutex::default(),
                needs_keys: spec
                    .rule
                    .as_ref()
                    .and_then(|r| r.top_level.as_ref())
                    .map_or_else(Vec::new, |m| m.keys().cloned().collect()),
                pending: Some(Pending {
                    source: Source::Spec(Box::new(spec)),
                    parser: parser.clone(),
                }),
            }) as Box<dyn Rule>)
        })
        .collect()
}

/// The language's `rule` row of the rule: its level and option values replace the file's.
fn apply_row(spec: &mut FileSpec, grammar: &core_syntax::Grammar) -> Result<(), String> {
    let Some(row) = grammar.rule_row(&spec.id) else {
        return Ok(());
    };
    if let Some(level) = &row.level {
        spec.severity = Some(match level.as_str() {
            "off" => Level::Off,
            "warn" => Level::Warn,
            "error" => Level::Error,
            other => return Err(format!("rule row: `{other}` is not a level")),
        });
    }
    for (name, values) in &row.options {
        let o = spec
            .options
            .iter_mut()
            .find(|o| o.name == *name)
            .ok_or_else(|| format!("rule row: no option `{name}`"))?;
        let one = || values.first().cloned().unwrap_or_default();
        o.default = match o.ty {
            OptionType::List => DefaultSpec::List(values.clone()),
            OptionType::Bool => DefaultSpec::Bool(one() == "true"),
            OptionType::Int => DefaultSpec::Int(
                one()
                    .parse()
                    .map_err(|_| format!("rule row: `{name}` is not an integer"))?,
            ),
            OptionType::String | OptionType::Regex => DefaultSpec::Str(one()),
        };
    }
    Ok(())
}

fn substitute(tpl: &str, captures: &Captures, text: &str) -> String {
    template(tpl, |meta| captured(meta, captures, text))
}

/// Reported once per file, after which the rule skips the rest of the file.
const OVER_BUDGET: &str = "the pattern took too many steps on this node (several `$$$` in one pattern?); \nthis rule is off for the rest of the file";

/// The range of the first token that is not trivia, within `within`.
fn first_token_range(node: &SyntaxNode, within: TextRange, grammar: &Grammar) -> TextRange {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| {
            !grammar.is_trivia(t.kind())
                && !t.text().is_empty()
                && within.contains_range(t.text_range())
        })
        .map_or(within, |t| t.text_range())
}

impl PatternRule {
    /// Compiles the patterns now (a built-in rule does it on first use): the error a broken
    /// built-in file would panic with.
    pub fn compile_now(&self) -> Result<(), String> {
        self.compiled().map(drop)
    }

    fn compiled(&self) -> Result<&Body, String> {
        if let Some(body) = self.body.get() {
            return Ok(body);
        }
        let p = self
            .pending
            .as_ref()
            .expect("an uncompiled rule is pending");
        let read;
        let spec = match &p.source {
            Source::Spec(spec) => &**spec,
            Source::Doc(doc) => {
                read = read_specs(doc).map(|mut specs| specs.remove(0));
                match &read {
                    Ok(spec) => spec,
                    Err(e) => return Err(e.0.clone()),
                }
            }
        };
        let compiled = compile_body(spec, &*p.parser, self.meta.options, true);
        *self.failure.lock().unwrap() = compiled.as_ref().err().cloned();
        compiled.map(|body| self.body.get_or_init(|| body))
    }

    /// The compiled patterns; callers have checked [`PatternRule::compiled`] succeeded.
    fn body(&self) -> &Body {
        self.body.get().expect("the rule compiled before it ran")
    }

    /// The span of the diagnostic.
    fn report_range(
        &self,
        node: &SyntaxNode,
        captures: &Captures,
        range: TextRange,
        grammar: &Grammar,
    ) -> TextRange {
        let Some(on) = &self.body().report_on else {
            return range;
        };
        if let Some(field) = &on.field {
            return match grammar.slot(node, field) {
                Some(SyntaxElement::Node(n)) => {
                    significant_range(&crate::expr::unwrap(&n, grammar), grammar)
                }
                Some(SyntaxElement::Token(t)) => t.text_range(),
                None => range,
            };
        }
        let capture = on.target.as_ref().and_then(|n| captures.get(n));
        let target = capture.map_or(range, |c| c.range);
        if on.start {
            // Of the whole node, trivia before it included, when no capture is named.
            let at = capture
                .map_or_else(|| node.text_range(), |c| c.range)
                .start();
            TextRange::empty(at)
        } else if on.first_token {
            first_token_range(node, target, grammar)
        } else {
            target
        }
    }

    /// Attaches the rule's directives: to the matched node, or to the single node a metavariable
    /// captured (a metavariable that captured a token or a run gets nothing).
    fn attach_layout(&self, node: &SyntaxNode, captures: &Captures, ctx: &mut RuleContext<'_>) {
        let grammar = ctx.file.grammar;
        for entry in &self.body().layout {
            let target = match &entry.target {
                None => Some(node.clone()),
                Some(name) => captures.get(name).and_then(|c| {
                    let kind = c.kind?;
                    node.descendants()
                        .find(|n| n.kind() == kind && significant_range(n, grammar) == c.range)
                }),
            };
            if let Some(target) = target {
                ctx.attach(&target, entry.directive.clone());
            }
        }
    }

    fn constraints_hold(&self, captures: &Captures, text: &str, options: &RuleOptions) -> bool {
        self.body().constraints.iter().all(|(name, c)| {
            let Some(capture) = captures.get(name) else {
                return true;
            };
            let captured = capture.text(text);
            c.regex
                .as_ref()
                .is_none_or(|re| re.is_match(captured, false, captures, text))
                && c.not_regex
                    .as_ref()
                    .is_none_or(|re| !re.is_match(captured, false, captures, text))
                && c.kind.is_none_or(|k| capture.kind == Some(k))
                && c.in_option.as_ref().is_none_or(|(option, is_list)| {
                    if *is_list {
                        options.list_has(option, captured, false)
                    } else {
                        options.string(option) == captured
                    }
                })
                && c.regex_option
                    .as_ref()
                    .is_none_or(|(option, cache)| cache.is_match(options.string(option), captured))
        })
    }

    /// The edit of the fix: the matched node, or what `fix-on` captured, with the spaces and
    /// tabs before it when asked.
    fn fix_edit(fix: &FixTemplate, captures: &Captures, range: TextRange, text: &str) -> Edit {
        let mut target = fix
            .on
            .as_ref()
            .and_then(|n| captures.get(n))
            .map_or(range, |c| c.range);
        if fix.trim_before {
            let before = &text[..usize::from(target.start())];
            let start = before.trim_end_matches([' ', '\t']).len();
            target = TextRange::new((start as u32).into(), target.end());
        }
        Edit::replace(target, substitute(&fix.template, captures, text))
    }
}

/// The longest text a `words` list is looked for in before the rule is run: a small text (a script
/// embedded in a workflow) with no listed word skips building the regexes, and a scan of a large
/// one would cost more than the nodes it spares.
const WORDS_GATE: usize = 2048;

impl PatternRule {
    /// Does a small text hold a word of the rule's `words` list (always, when it has none)?
    fn words_gate(&self, text: &str) -> bool {
        text.len() > WORDS_GATE
            || self
                .compiled()
                .ok()
                .and_then(|b| b.expr.required_words())
                .is_none_or(|(words, fold)| crate::expr::holds_listed_word(text, words, fold))
    }
}

impl Rule for PatternRule {
    fn meta(&self) -> &'static RuleMeta {
        self.meta
    }

    fn bodies(&self) -> bool {
        false
    }

    /// Empty when the patterns cannot compile now (the worker is down): the rule is skipped
    /// for the file and [`Rule::unavailable`] says why.
    fn kinds(&self) -> &[SyntaxKind] {
        self.compiled().map_or(&[], |b| &b.kinds)
    }

    fn applies_to_text(&self, text: &str) -> bool {
        self.needs_keys.iter().all(|k| text.contains(k.as_str()))
    }

    /// A file without a match of the rule's regex has no node for the rule (an ASCII file only:
    /// the regex is built in the form the nodes use).
    fn applies_to_file(&self, text: &str, ranges: &TraversalCache) -> bool {
        self.applies_to_text(text)
            && self
                .compiled()
                .ok()
                .and_then(Body::required)
                .is_none_or(|re| !ranges.ascii(text) || re.is_match_in(text, true))
            && self.words_gate(text)
    }

    fn text_hits(&self, text: &str, ascii: &mut dyn FnMut() -> bool, out: &mut Vec<u32>) -> bool {
        let Some(re) = self.compiled().ok().and_then(Body::required) else {
            return false;
        };
        re.starts(text, text.len() / 32 + 16, ascii, out)
    }

    fn unavailable(&self) -> Option<String> {
        let why = self.failure.lock().unwrap().clone()?;
        Some(format!(
            "pattern rule `{}` could not compile: {why}",
            self.meta.id
        ))
    }

    fn layout_role(&self) -> LayoutRole {
        match (&self.message, self.has_layout) {
            (None, _) => LayoutRole::Only,
            (Some(_), true) => LayoutRole::Also,
            (Some(_), false) => LayoutRole::None,
        }
    }

    fn check(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        let file = ctx.file;
        let body = self.body();
        if body.metered && ctx.has_reported(OVER_BUDGET) {
            return; // the rule is off for this file
        }
        if let Some(t) = body.token.as_ref().filter(|t| !t.needs.is_empty()) {
            let r = node.text_range();
            let text = &file.text[usize::from(r.start())..usize::from(r.end())];
            if !t.needs.iter().any(|&c| text.contains(c)) {
                return;
            }
        }
        let local;
        let ranges = match ctx.ranges() {
            Some(ranges) => ranges,
            None => {
                local = TraversalCache::default();
                &local
            }
        };
        let cx = Ctx {
            grammar: file.grammar,
            path: file.path,
            language: file.language,
            text: file.text,
            hooks: file.hooks,
            options: ctx.options,
            budget: Cell::new(STEP_BUDGET),
            ranges,
            env: body.templated.then(Default::default),
            cells: file.cells,
        };
        let found = body.expr.matches(node, &cx);
        if body.metered && cx.budget.get() == 0 {
            if !ctx.laying_out() {
                ctx.report(significant_range(node, file.grammar), OVER_BUDGET);
            }
            return;
        }
        let Some(captures) = found else {
            return;
        };
        if !self.constraints_hold(&captures, file.text, ctx.options) {
            return;
        }
        if let Some(t) = &body.token {
            if ctx.laying_out() {
                return;
            }
            let ascii = ranges.ascii(file.text);
            if t.deep {
                self.token_hits(
                    node.descendants_with_tokens(),
                    node,
                    t,
                    ascii,
                    &captures,
                    ctx,
                );
            } else {
                self.token_hits(node.children_with_tokens(), node, t, ascii, &captures, ctx);
            }
            return;
        }
        let range = ranges.significant_range(node, file.grammar);
        if ctx.laying_out() {
            self.attach_layout(node, &captures, ctx);
        } else {
            let nofix = body
                .fix_skip
                .as_ref()
                .is_some_and(|e| e.matches(node, &cx).is_some());
            self.report_hit(node, &captures, range, nofix, ctx);
        }
    }
}

impl PatternRule {
    /// Reports the elements of `children` that the rule's `token` asks for.
    fn token_hits(
        &self,
        children: impl Iterator<Item = SyntaxElement>,
        node: &SyntaxNode,
        t: &TokenMatch,
        ascii: bool,
        captures: &Captures,
        ctx: &mut RuleContext<'_>,
    ) {
        let mut skip = t.skip_first;
        for child in children {
            let kind = child.kind();
            if skip == Some(kind) {
                skip = None;
            } else if t.kinds.contains(&kind) {
                self.token_hit(node, t, child, ascii, captures, ctx);
            }
        }
    }

    /// Reports `child` when it is a token the rule asks for.
    #[inline(never)]
    fn token_hit(
        &self,
        node: &SyntaxNode,
        t: &TokenMatch,
        child: SyntaxElement,
        ascii: bool,
        captures: &Captures,
        ctx: &mut RuleContext<'_>,
    ) {
        let file = ctx.file;
        let range = match &child {
            SyntaxElement::Node(n) => significant_range(n, file.grammar),
            SyntaxElement::Token(t) => t.text_range(),
        };
        let text = &file.text[usize::from(range.start())..usize::from(range.end())];
        let mut spans = Vec::new();
        match t.regex.as_ref() {
            Some(Rx::Fixed(re)) if !t.groups.is_empty() => match re.groups_in(text, ascii) {
                Some(g) => spans = g,
                None => return,
            },
            Some(re) if !re.is_match(text, ascii, captures, file.text) => return,
            _ => {}
        }
        if t.not_regex
            .as_ref()
            .is_some_and(|r| r.is_match(text, ascii, captures, file.text))
        {
            return;
        }
        if !t.hit_captures {
            return self.report_hit(node, captures, range, false, ctx);
        }
        // `$0` is the child, `$1`... the groups of `regex`.
        let mut hit = captures.clone();
        hit.insert("0".into(), Capture::span(range));
        hit.extend(Capture::groups(&t.groups, spans, range.start()));
        self.report_hit(node, &hit, range, false, ctx);
    }

    /// Reports one match, at `range` unless `report-on` says otherwise, with the fix of the rule.
    fn report_hit(
        &self,
        node: &SyntaxNode,
        captures: &Captures,
        range: TextRange,
        nofix: bool,
        ctx: &mut RuleContext<'_>,
    ) {
        let (file, body, options) = (ctx.file, self.body(), ctx.options);
        if let Some(message) = &self.message {
            let at = self.report_range(node, captures, range, file.grammar);
            let diagnostic = ctx.report(at, substitute(message, captures, file.text));
            let target = body
                .fix
                .as_ref()
                .and_then(|f| f.on_field.as_deref())
                .and_then(|path| {
                    let mut at = node.clone();
                    for slot in path.split('.') {
                        at = match file.grammar.slot(&at, slot)? {
                            SyntaxElement::Node(n) => n,
                            SyntaxElement::Token(_) => return None,
                        };
                    }
                    Some(significant_range(&at, file.grammar))
                });
            let mut with_target;
            let mut captures = captures;
            if let Some(range) = target {
                with_target = captures.clone();
                with_target.insert("0".into(), Capture::span(range));
                captures = &with_target;
            }
            if let Some(fix) = body
                .fix
                .as_ref()
                .filter(|_| !nofix)
                .filter(|f| f.on_field.is_none() || target.is_some())
                .filter(|f| {
                    f.versions.is_empty()
                        || file
                            .hooks
                            .language_version()
                            .is_some_and(|v| f.versions.iter().any(|w| w == v))
                })
                .filter(|f| f.names.iter().all(|n| captures.get(n).is_some()))
            {
                let edits = match &fix.text {
                    _ if fix.statement => core_rules::remove_node::statement_at(
                        file.root,
                        range,
                        file.grammar,
                        file.text,
                    ),
                    _ if fix.keep_branch => core_rules::keep_branch::replace_by_branch(
                        node,
                        file.grammar,
                        file.text,
                        &|t| {
                            if options.list_has("truthy", t, false) {
                                Some(true)
                            } else if options.list_has("falsy", t, false) {
                                Some(false)
                            } else {
                                None
                            }
                        },
                    ),
                    _ if fix.compare => core_rules::literal_compare::replace_by_result(
                        node,
                        file.grammar,
                        file.text,
                        options.string("true_literal"),
                        options.string("false_literal"),
                    ),
                    _ if fix.comment.is_some() => fix.comment.as_ref().and_then(|(c, field)| {
                        core_rules::fill_block::comment_between_braces(
                            node,
                            field.as_deref(),
                            file.grammar,
                            file.text,
                            c,
                        )
                    }),
                    Some(t) => t.edits_in(file.text, range, &|n| options.string(n).to_string()),
                    None => Some(vec![Self::fix_edit(
                        fix,
                        captures,
                        target.unwrap_or(range),
                        file.text,
                    )]),
                };
                if let Some(edits) = edits {
                    diagnostic.fix(Fix::new(fix.title.clone(), fix.kind, edits));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{declared_options, documents, light_options, read_specs};

    #[test]
    fn documents_split_at_separator_lines_only() {
        let text = "id: a\nregex: 'x---y'\n---\nid: b\n--- \nid: c\n  ---\n";
        let docs = documents(text);
        assert_eq!(
            docs,
            ["id: a\nregex: 'x---y'\n", "id: b\n", "id: c\n  ---\n"]
        );
        assert_eq!(documents("---\nid: a\n"), ["id: a\n"]);
    }

    #[test]
    fn plain_options_read_light_equal_the_full_read() {
        let doc = "id: x\nmessage: m\nseverity: off\nrule:\n  kind: A\noptions:\n  - name: words\n    type: list\n    description: \"Some words.\"\n    default: [\n      a, b_c,\n      d.e\n    ]\n  - name: flag\n    type: bool\n    description: A flag\n    default: true\n  - name: n\n    type: int\n    description: A number\n    default: 3\n  - name: s\n    type: string\n    description: A string\n    default: word\n  - name: none\n    type: list\n    description: Empty\n    default: []\n";
        let lines: Vec<&'static str> = Box::leak(doc.to_string().into_boxed_str())
            .lines()
            .skip_while(|l| *l != "options:")
            .skip(1)
            .collect();
        let light = light_options(&lines).expect("plain options are read light");
        let full = declared_options(&read_specs(doc).unwrap()[0].options).unwrap();
        assert_eq!(format!("{light:?}"), format!("{full:?}"));
        assert_eq!(light.len(), 5);
        let quoted = [
            "  - name: w",
            "    type: list",
            "    description: D",
            "    default: ['a']",
        ];
        assert!(light_options(&quoted).is_none());
    }
}
