//! Format strings that do not fit their arguments, and the ones an interpolated string would
//! say better. The grammar's `format` rows say which strings are format strings (`percent`,
//! `brace`: [`flavor`]) and where their arguments are (`operator`: the right operand, `method`:
//! the arguments of the call); the tags of [`shape`] say what an argument is. A format string is
//! read as the language's library reads it; which right-hand sides are one value, a sequence or a
//! mapping follows ruff. One analysis of a node serves every rule: each reports its own findings. The
//! unsafe fix of `string-dot-format-extra-positional-arguments`, `string-dot-format-extra-named-arguments`, `percent-format-extra-named-arguments` (a dict entry)
//! and `percent-format-positional-count-mismatch` (a tuple with too many values) deletes the unused
//! arguments when they are neighbours in their list.
//!
//! concept: format-string-checks
//! what: Format strings that do not fit their arguments, by flavor (percent, brace).
//! tools: ruff F501-F509 F521-F525, pyupgrade UP031 UP032
//! reads: grammar:format

mod convert;
mod flavor;
mod shape;

use crate::rule::{Level, RuleContext, RuleMeta};
use crate::tree::significant_range;
use crate::{Category, Rule};
use crate::{Edit, remove_node};
use core_syntax::roles::code_text;
use core_syntax::{FormatRow, FormatVia, Grammar, SyntaxNode};
use flavor::{Failure, Flavor, Spec};
use shape::{Reader, Rhs};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    PercentInvalid,
    PercentCharacter,
    PercentCount,
    PercentMixed,
    PercentMapping,
    PercentExtraNames,
    PercentMissingName,
    PercentSequence,
    PercentStar,
    PrintfToInterpolation,
    BraceInvalid,
    BraceMixing,
    BraceExtraPositional,
    BraceExtraNames,
    BraceMissing,
    BraceToInterpolation,
}

/// The kind, what the message names and the nodes a fix deletes (none: no fix).
type Finding = (Kind, String, Vec<SyntaxNode>);

/// Does the grammar describe format strings?
pub fn applies(g: &Grammar) -> bool {
    !g.formats.is_empty()
}

/// One rule per finding: the id, the metadata and the message (`{name}` is what the finding
/// names).
pub struct FormatRule {
    meta: &'static RuleMeta,
    kind: Kind,
    message: &'static str,
}

macro_rules! rules {
    ($($kind:ident $id:literal $category:ident $level:ident $message:literal
        $description:literal $why:literal $example:literal $(fix $fix:ident)?;)*) => {
        pub static RULES: &[FormatRule] = &[$(FormatRule {
            meta: &RuleMeta {
                id: $id,
                category: Category::$category,
                why: $why,
                source: "",
                description: $description,
                example: $example,
                default_level: Level::$level,
                fix: crate::__fix!($($fix)?),
                requires: &[],
                uses: &[],
                options: &[],
            },
            kind: Kind::$kind,
            message: $message,
        }),*];
    };
}

rules! {
    PercentInvalid "percent-format-invalid-format" Correctness Warn
        "`%`-format string is invalid: {name}"
        "Reports a `\"...\" % x` whose format string does not parse, such as a `%` at the \
         end of the string."
        "Python raises `ValueError: incomplete format` when the line runs, so the failure \
         is at run time and only on the path that reaches the line.\n\
         To fix, escape a literal percent sign as `%%`, or complete the conversion."
        "\"%\" % x";
    PercentCharacter "percent-format-unsupported-format-character" Correctness Warn
        "`%`-format string has an unsupported format character `{name}`"
        "Reports a `%` format with a conversion character that Python does not know, as in \
         `\"%z\" % x`."
        "Python raises `ValueError: unsupported format character` when the line runs. It \
         is usually a literal `%` that should have been written `%%`.\n\
         To fix, write `%%` for a percent sign, or a conversion Python has (`s`, `r`, `a`, \
         `d`, `i`, `f`, `x` and so on)."
        "\"%z\" % x";
    PercentMixed "percent-format-mixed-positional-and-named" Correctness Warn
        "`%`-format string mixes positional and named placeholders"
        "Reports a `%` format that has both positional placeholders (`%s`) and named ones \
         (`%(a)s`)."
        "A format takes its values from a tuple or from a mapping, not both. Python raises \
         a `TypeError` at run time.\n\
         To fix, use only named placeholders with a dict, or only positional ones with a \
         tuple."
        "\"%s %(a)s\" % x";
    PercentMapping "percent-format-expected-mapping" Correctness Warn
        "`%`-format string has named placeholders but the right side is a sequence"
        "Reports a `%` format that has named placeholders (`%(a)s`) applied to a tuple, \
         list or set."
        "Named placeholders look their value up in a mapping. With a tuple, Python raises \
         `TypeError: format requires a mapping` when the line runs.\n\
         To fix, pass a dict, or use positional placeholders."
        "\"%(a)s\" % (1,)";
    PercentSequence "percent-format-expected-sequence" Correctness Warn
        "`%`-format string has several placeholders but the right side is a mapping"
        "Reports a `%` format that has several positional placeholders applied to a dict."
        "Positional placeholders take one value each from a tuple. A dict is taken as one \
         value, so with two or more placeholders Python raises `TypeError: not enough \
         arguments for format string`.\n\
         To fix, pass a tuple, or name the placeholders (`%(a)s`)."
        "\"%s %s\" % {\"a\": 1}";
    PercentExtraNames "percent-format-extra-named-arguments" Correctness Warn
        "`%`-format string has unused named argument(s): {name}"
        "Reports a `%` format applied to a dict that has keys that no placeholder names."
        "Python ignores the extra keys without an error. The key is a leftover after the \
         format string was edited, or a placeholder was misspelled and the value is never \
         shown.\n\
         To fix, remove the key, or add the placeholder."
        "\"%(a)s\" % {\"a\": 1, \"b\": 2}" fix Unsafe;
    PercentMissingName "percent-format-missing-argument" Correctness Warn
        "`%`-format string is missing argument(s) for placeholder(s): {name}"
        "Reports a `%` format with named placeholders that the dict does not have."
        "Python raises a `KeyError` for the first missing key when the line runs. A key \
         that is misspelled in the string or in the dict is the usual cause.\n\
         To fix, add the key, or correct the name."
        "\"%(a)s\" % {\"b\": 1}";
    PercentCount "percent-format-positional-count-mismatch" Correctness Warn
        "`%`-format string has {name}"
        "Reports a `%` format whose number of placeholders differs from the number of \
         values in the tuple."
        "Python raises a `TypeError` when the line runs: `not enough arguments for format \
         string` with too few values, `not all arguments converted during string \
         formatting` with too many.\n\
         To fix, make the two counts the same."
        "\"%s %s\" % (1,)" fix Unsafe;
    PercentStar "percent-format-star-requires-sequence" Correctness Warn
        "`%`-format string `*` specifier requires a sequence"
        "Reports a `%` format with a `*` width or precision applied to a dict."
        "A `*` takes its number from a tuple of values. \
         Python raises `TypeError: * wants int`.\n\
         To fix, pass a tuple with the width before the value, or write the number in the \
         format."
        "\"%*s\" % {\"a\": 1}";
    BraceInvalid "string-dot-format-invalid-format" Correctness Warn
        "`.format` call has an invalid format string: {name}"
        "Reports a `\"...\".format(...)` call whose string does not parse, such as an \
         unmatched `{` or `}`."
        "Python raises a `ValueError` (`Single '{' encountered in format string`) when the \
         line runs. It is usually a literal brace that should have been doubled.\n\
         To fix, write `{{` and `}}` for literal braces."
        "\"{\".format(1)";
    BraceExtraNames "string-dot-format-extra-named-arguments" Correctness Warn
        "`.format` call has unused named argument(s): {name}"
        "Reports a `.format` call with keyword arguments that no field names."
        "Python ignores the extra keywords without an error, so a leftover after an edit, \
         or a field that was misspelled, goes unnoticed.\n\
         To fix, remove the keyword, or add the field."
        "\"{}\".format(1, a=2)" fix Unsafe;
    BraceExtraPositional "string-dot-format-extra-positional-arguments" Correctness Warn
        "`.format` call has unused arguments at position(s): {name}"
        "Reports a `.format` call with positional arguments that no field uses."
        "Python ignores the extra arguments without an error. It is usually a field that \
         was removed from the string, or one that was never added.\n\
         To fix, remove the argument, or add the field."
        "\"{}\".format(1, 2)" fix Unsafe;
    BraceMissing "string-dot-format-missing-arguments" Correctness Warn
        "`.format` call is missing argument(s) for placeholder(s): {name}"
        "Reports a `.format` call without an argument for a field of its string."
        "Python raises an `IndexError` for a positional field or a `KeyError` for a named \
         one when the line runs.\n\
         To fix, pass the argument, or correct the field."
        "\"{} {}\".format(1)";
    BraceMixing "string-dot-format-mixing-automatic" Correctness Warn
        "`.format` string mixes automatic and manual numbering"
        "Reports a `.format` string that has both automatic fields (`{}`) and numbered \
         ones (`{0}`)."
        "Python raises `ValueError: cannot switch from automatic field numbering to manual \
         field specification` when the line runs.\n\
         To fix, use one kind of field in a string."
        "\"{} {0}\".format(1)";
    PrintfToInterpolation "printf-string-formatting" Style Off
        "use format specifiers or an f-string instead of `%` formatting"
        "Reports a `\"...\" % x` whose format string and values pair up: a tuple with as \
         many values as placeholders, a dict for named fields, or one value for one \
         placeholder."
        "The `%` operator is the oldest of Python's three ways to format a string. An \
         f-string or `.format` puts the value where it is used, and a single value or a \
         tuple that is mistaken for the arguments (`\"%s\" % some_tuple`) is a classic bug \
         of `%`.\n\
         To fix, write an f-string, or use `.format`."
        "x = \"%s\" % y" fix Unsafe;
    BraceToInterpolation "f-string" Style Off
        "use an f-string instead of a `.format` call"
        "Reports a `\"...\".format(...)` call on a string literal whose fields all name an \
         argument."
        "An f-string puts the expression where it is shown, so the reader does not look \
         from the field to the argument list and count positions. It is also the faster \
         form.\n\
         To fix, write an f-string."
        "x = \"{}\".format(y)" fix Unsafe;
}

impl Rule for FormatRule {
    fn meta(&self) -> &'static RuleMeta {
        self.meta
    }

    fn bodies(&self) -> bool {
        false
    }

    fn tags(&self) -> &[&'static str] {
        &["binary", "call"]
    }

    fn cluster(&self) -> Option<&'static str> {
        Some("format-strings")
    }

    /// Runs for the first active rule of the family and reports for each member.
    fn check(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        let g = ctx.file.grammar;
        let found = findings(&Reader { g }, node);
        if found.is_empty() {
            return;
        }
        let range = significant_range(node, g);
        for (kind, name, delete) in found {
            let Some(rule) = RULES.iter().find(|r| r.kind == kind) else {
                continue;
            };
            let member = ctx.members().iter().find(|m| std::ptr::eq(m.0, rule.meta));
            if let Some(&member) = member {
                let reader = Reader { g };
                let text = ctx.file.text;
                let fix = match kind {
                    Kind::PrintfToInterpolation => convert::percent_to_brace(&reader, node, text)
                        .map(|e| ("Write the string with .format", vec![e])),
                    Kind::BraceToInterpolation => {
                        convert::brace_to_interpolation(&reader, node, text)
                            .map(|e| ("Write an f-string", vec![e]))
                    }
                    _ => delete_run(&delete, g).map(|e| ("Delete the unused argument", e)),
                };
                ctx.report_as_fix(member, range, rule.message.replace("{name}", &name), fix);
            }
        }
    }
}

/// The edit that deletes `nodes`, which must be neighbours in one list, with a separator.
fn delete_run(nodes: &[SyntaxNode], g: &Grammar) -> Option<Vec<Edit>> {
    let items: Vec<SyntaxNode> = nodes.first()?.parent()?.children().collect();
    let first = items.iter().position(|n| n == &nodes[0])?;
    let last = first + nodes.len() - 1;
    if items.get(first..=last)? != nodes {
        return None;
    }
    remove_node::run_from_list(&items, first, last, g)
}

fn join<T: ToString>(items: impl IntoIterator<Item = T>) -> String {
    items
        .into_iter()
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn findings(r: &Reader<'_>, n: &SyntaxNode) -> Vec<Finding> {
    for row in &r.g.formats {
        let Some(flavor) = Flavor::named(&row.flavor) else {
            continue;
        };
        let found = match row.via {
            // The cheap rejects first: the operator's own token, the callee's kind.
            FormatVia::Operator
                if r.tag(n, "binary")
                    && n.children_with_tokens()
                        .filter_map(|e| e.into_token())
                        .any(|t| t.text() == row.name) =>
            {
                operator(r, row, flavor, n)
            }
            FormatVia::Method
                if r.tag(n, "call")
                    && n.children()
                        .next()
                        .is_some_and(|c| r.tag(&c, "member-access")) =>
            {
                method(r, row, flavor, n)
            }
            _ => None,
        };
        if let Some(found) = found {
            return found;
        }
    }
    Vec::new()
}

/// `"..." % right`.
fn operator(
    r: &Reader<'_>,
    row: &FormatRow,
    flavor: Flavor,
    b: &SyntaxNode,
) -> Option<Vec<Finding>> {
    if r.operator(b)? != row.name {
        return None;
    }
    let left = r.field(b, "left").filter(|l| r.is_string(l))?;
    let right = r.field(b, "right")?;
    let spec = match flavor.parse(&r.string_value(&left)) {
        Ok(spec) => spec,
        Err(Failure::Invalid(why)) => {
            return Some(vec![(Kind::PercentInvalid, why.to_owned(), Vec::new())]);
        }
        Err(Failure::Char(c)) => {
            return Some(vec![(Kind::PercentCharacter, c.to_string(), Vec::new())]);
        }
    };
    let mut out: Vec<Finding> = Vec::new();
    let (named, pos) = (!spec.names.is_empty(), spec.auto);
    let count = |out: &mut Vec<Finding>, got: usize, extra: Vec<SyntaxNode>| {
        if pos != got {
            let why = format!("{pos} placeholder(s) but {got} substitution(s)");
            out.push((Kind::PercentCount, why, extra));
        }
    };
    let starred = |e: &SyntaxNode| r.tag(&core_syntax::roles::un(e), "rest");
    if named && pos > 0 {
        out.push((Kind::PercentMixed, String::new(), Vec::new()));
    }
    let rhs = r.classify(&right);
    match &rhs {
        Rhs::Tuple(_) | Rhs::Sequence if named => {
            out.push((Kind::PercentMapping, String::new(), Vec::new()));
        }
        Rhs::Tuple(t) => {
            if !t.iter().any(starred) {
                count(&mut out, t.len(), t.iter().skip(pos).cloned().collect());
            }
        }
        Rhs::Sequence => count(&mut out, 1, Vec::new()),
        Rhs::Dict(keys, nodes) => {
            if named || pos == 0 {
                if let Some(keys) = keys {
                    let unused: Vec<_> = keys.iter().filter(|k| !spec.names.contains(k)).collect();
                    let mut missing: Vec<_> =
                        spec.names.iter().filter(|k| !keys.contains(k)).collect();
                    missing.sort();
                    if !unused.is_empty() {
                        let delete = keys
                            .iter()
                            .zip(nodes.chunks(2))
                            .filter(|(k, _)| !spec.names.contains(k))
                            .flat_map(|(_, pair)| pair.iter().cloned())
                            .collect();
                        out.push((Kind::PercentExtraNames, join(unused), delete));
                    }
                    if !missing.is_empty() {
                        out.push((Kind::PercentMissingName, join(missing), Vec::new()));
                    }
                }
                if !named {
                    count(&mut out, 1, Vec::new());
                }
            } else {
                if pos > 1 {
                    out.push((Kind::PercentSequence, String::new(), Vec::new()));
                }
                count(&mut out, 1, Vec::new());
            }
            if spec.star {
                out.push((Kind::PercentStar, String::new(), Vec::new()));
            }
        }
        Rhs::Single if !named => count(&mut out, 1, Vec::new()),
        Rhs::Unknown if !named && pos == 0 => count(&mut out, 1, Vec::new()),
        Rhs::Single | Rhs::Unknown => {}
    }
    if out.is_empty() && interpolates_percent(r, &rhs, &right, &spec) {
        out.push((Kind::PrintfToInterpolation, String::new(), Vec::new()));
    }
    Some(out)
}

/// Would an interpolated string say the same: the values pair up with the placeholders.
fn interpolates_percent(r: &Reader<'_>, rhs: &Rhs, right: &SyntaxNode, spec: &Spec) -> bool {
    let (named, pos) = (!spec.names.is_empty(), spec.auto);
    let right = core_syntax::roles::un(right);
    match rhs {
        Rhs::Tuple(t) => !named && !t.iter().any(|e| r.tag(&core_syntax::roles::un(e), "rest")),
        Rhs::Dict(keys, _) => named && keys.is_some(),
        Rhs::Unknown => ["reference", "member-access", "index", "call"]
            .iter()
            .any(|t| r.tag(&right, t)),
        Rhs::Single => {
            let logical = r.tag(&right, "binary")
                && r.operator(&right)
                    .and_then(|o| r.g.operator_kind(&o).map(|k| k == "logical"))
                    .unwrap_or(false);
            !named && pos == 1 && !logical && !r.tag(&right, "conditional")
        }
        Rhs::Sequence => false,
    }
}

/// `"...".method(arguments)`.
fn method(
    r: &Reader<'_>,
    row: &FormatRow,
    flavor: Flavor,
    call: &SyntaxNode,
) -> Option<Vec<Finding>> {
    let callee = r
        .field(call, "callee")
        .filter(|f| r.tag(f, "member-access"))?;
    let string = r.field(&callee, "object").filter(|s| r.is_string(s))?;
    if code_text(&r.g.slot(&callee, "member")?.into_node()?) != row.name {
        return None;
    }
    let spec = match flavor.parse(&r.string_value(&string)) {
        Ok(spec) => spec,
        Err(Failure::Invalid(why)) => {
            return Some(vec![(Kind::BraceInvalid, why.to_owned(), Vec::new())]);
        }
        Err(Failure::Char(c)) => {
            return Some(vec![(Kind::BraceInvalid, c.to_string(), Vec::new())]);
        }
    };
    let mut out: Vec<Finding> = Vec::new();
    if spec.auto > 0 && !spec.index.is_empty() {
        out.push((Kind::BraceMixing, String::new(), Vec::new()));
    }
    let (mut args, mut keywords) = (Vec::new(), Vec::new());
    if let Some(list) = r.g.slot(call, "arguments").and_then(|a| a.into_node()) {
        for c in list.children() {
            if r.tag(&c, "key-value") {
                keywords.push(c);
            } else {
                args.push(c);
            }
        }
    }
    let starred = |a: &SyntaxNode| r.tag(a, "rest");
    let used = |i: usize| i < spec.auto || spec.index.contains(&i);
    let unused: Vec<usize> = (0..args.len())
        .filter(|&i| !starred(&args[i]) && !used(i))
        .collect();
    if !unused.is_empty() {
        let nodes = unused.iter().map(|&i| args[i].clone()).collect();
        out.push((Kind::BraceExtraPositional, join(unused), nodes));
    }
    let named: Vec<String> = keywords
        .iter()
        .filter_map(|kw| r.g.slot(kw, "key")?.into_node().map(|k| code_text(&k)))
        .collect();
    let splat = named.len() < keywords.len();
    if !splat {
        let extra: Vec<_> = named.iter().filter(|n| !spec.names.contains(n)).collect();
        if !extra.is_empty() {
            let nodes = keywords
                .iter()
                .zip(&named)
                .filter(|(_, n)| !spec.names.contains(n))
                .map(|(k, _)| k.clone())
                .collect();
            out.push((Kind::BraceExtraNames, join(extra), nodes));
        }
    }
    if !splat && !args.iter().any(starred) {
        let positions = (0..spec.auto)
            .chain(spec.index.iter().copied())
            .filter(|&i| i >= args.len())
            .collect::<BTreeSet<_>>();
        let names = spec.names.iter().filter(|k| !named.contains(k));
        let missing = join(
            positions
                .into_iter()
                .map(|i| i.to_string())
                .chain(names.cloned()),
        );
        if !missing.is_empty() {
            out.push((Kind::BraceMissing, missing, Vec::new()));
        }
    }
    // The arguments move into the string: they must not hold its quote character.
    let quote = string
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| r.g.has_tag(t.kind(), "string"))
        .and_then(|t| t.text().chars().find(|c| matches!(c, '\'' | '"')));
    let clash = |a: &SyntaxNode| quote.is_none_or(|q| code_text(a).contains(q));
    if out.is_empty()
        && !splat
        && !args.iter().any(starred)
        && !args.iter().any(clash)
        && !keywords.iter().any(clash)
    {
        out.push((Kind::BraceToInterpolation, String::new(), Vec::new()));
    }
    Some(out)
}
