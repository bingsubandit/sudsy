//! The Rust rules of HCL (tflint's terraform ruleset): the checks that read several nodes or build
//! a fix. The checks on one node's own text are pattern files in `rules/`.
//!
//! concept: new deprecated-interpolation, new deprecated-index, new comment-syntax, naming-convention
//! what: deprecated-interpolation: A string that is one interpolation, `"${var.a}"`, where the expression alone does (tflint terraform_deprecated_interpolation)
//! what: deprecated-index: A list item read with the legacy dot syntax, `a.0` (tflint terraform_deprecated_index)
//! what: comment-syntax: A `//` comment where `#` is the convention (tflint terraform_comment_syntax)

use crate::generated::kind as k;
use core_rules::diagnostic::Edit;
use core_rules::options::{Check, Opt, OptionDecl};
use core_rules::rule::FileContext;
use core_rules::{Rule, RuleContext, rule};
use core_syntax::roles::code_tokens;
use core_syntax::{SyntaxNode, SyntaxNodeExt, SyntaxToken, TextRange};

pub static RULES: &[&dyn Rule] = &[
    &DeprecatedInterpolation,
    &DeprecatedIndex,
    &CommentSyntax,
    &NamingConvention,
    &crate::modules::UNUSED_DECLARATIONS,
    &crate::modules::REQUIRED_PROVIDERS,
    &crate::modules::REQUIRED_VERSION,
];

/// The labels of a block (`resource "a" "b"`: `a`, `b`) as written between the quotes, and the
/// token of each.
fn labels(block: &SyntaxNode) -> Vec<(String, SyntaxToken)> {
    code_tokens(block)
        .skip(1)
        .take_while(|t| t.kind() != k::OPEN)
        .filter(|t| matches!(t.kind(), k::STRING | k::IDENT))
        .map(|t| (t.text().trim_matches('"').to_string(), t))
        .collect()
}

/// Nomad job files fill `"${attr.kernel.name}"` and `"${NOMAD_PORT_http}"` in at run time: the
/// Terraform rules about interpolation and indexes leave them alone.
fn is_nomad(path: &std::path::Path) -> bool {
    path.extension().is_some_and(|e| e == "nomad")
        || path.to_str().is_some_and(|p| p.ends_with(".nomad.hcl"))
}

fn block_type(block: &SyntaxNode) -> Option<String> {
    block
        .tokens()
        .find(|t| t.kind() == k::IDENT)
        .map(|t| t.text().to_string())
}

rule! {
    pub DeprecatedInterpolation {
        id: "deprecated-interpolation",
        category: Style,
        default: Off,
        fix: Safe,
        description: "Reports a string that is one interpolation, `\"${var.a}\"`, where the expression alone \
                  does. The fix writes the expression. It is not reported in Nomad job files \
                  (`.nomad`, `.nomad.hcl`), whose agent fills those in at run time.",
        why: "Since Terraform 0.12 an expression can stand alone, and wrapping it in a string \
                  turns the value into a string, which loses its type (a list or a number becomes \
                  text) and adds noise.",
        example: "name = \"${var.name}\"   // name = var.name",
        options: [OptionDecl {
            name: "except_in",
            default: Opt::List(&[]),
            check: Check::Any,
            description: "Kinds of the parent (for example `Tuple`) whose strings are left alone. `Tuple`: only a \
                      string that is a whole argument is reported and unwrapped, as `terraform fmt` does.",
        }],
        kinds: &[k::QUOTED_TEMPLATE],
    }

    fn check(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        if is_nomad(ctx.file.path) {
            return;
        }
        let only = node.tokens().all(|t| t.kind() != k::TEMPLATE_TEXT);
        let mut parts = node.children();
        let (Some(interp), None) = (parts.next(), parts.next()) else { return };
        if !only || interp.kind() != k::INTERPOLATION || interp.tokens().any(|t| t.kind() == k::STRIP) {
            return;
        }
        let Some(expr) = interp.child(k::EXPR) else { return };
        // The node's range includes the trivia after the closing quote.
        let quotes: Vec<_> = node.tokens().filter(|t| matches!(t.kind(), k::QUOTE_OPEN | k::QUOTE_CLOSE)).collect();
        let (Some(open), Some(close)) = (quotes.first(), quotes.last()) else { return };
        let range = TextRange::new(open.text_range().start(), close.text_range().end());
        let message = "interpolation-only expressions are deprecated";
        // The fix needs the string to be a whole expression (an operand would change meaning) and
        // a key to stay one: `{ "${a}" = 1 }` is `{ (a) = 1 }`.
        let whole = node.parent().filter(|p| p.kind() == k::EXPR && p.children().count() == 1);
        let Some(whole) = whole else {
            ctx.report(range, message);
            return;
        };
        if core_rules::tree::parent_named_in(&whole, ctx.file.grammar, &ctx.options.list("except_in")) {
            return;
        }
        let is_key = whole.parent().is_some_and(|o| o.kind() == k::OBJECT_ELEM && o.first_child().as_ref() == Some(&whole));
        let inner = expr.text().to_string().trim().to_string();
        // A line break ends an attribute: a multi-line expression outside parentheses would split.
        if inner.contains('\n') {
            ctx.report(range, message);
            return;
        }
        let text = if is_key { format!("({inner})") } else { inner };
        ctx.report_fix(range, message, ("Remove the interpolation", vec![Edit::replace(range, text)]));
    }
}

rule! {
    pub DeprecatedIndex {
        id: "deprecated-index",
        category: Style,
        default: Off,
        fix: Safe,
        description: "Reports a list item read with the legacy dot syntax, `a.0`. The fix writes `a[0]`, except after an attribute splat (`a.*.b.0`), where `[0]` is another value.",
        why: "The dot form is a deprecated spelling of the index. Newer versions of the language \
                  reject it or treat it differently, and the bracket form works with every expression.",
        example: "x = aws_instance.web.0.id   // aws_instance.web[0].id",
    }

    fn check_file(&self, file: &FileContext<'_>, ctx: &mut RuleContext<'_>) {
        if is_nomad(file.path) {
            return;
        }
        for t in file.root.descendants_with_tokens().filter_map(|e| e.into_token()) {
            if t.kind() == k::LEGACY_INDEX {
                let fixed = format!("[{}]", &t.text()[1..]);
                let message = "list items should be accessed using square brackets";
                // After an attribute splat (`a.*.b.0`) the legacy index applies to each element,
                // while `[0]` applies to the whole result: not the same value.
                let before = &file.text[..usize::from(t.text_range().start())];
                let chain = before.len()
                    - before
                        .trim_end_matches(|c: char| c.is_alphanumeric() || "_-.*[]".contains(c))
                        .len();
                if before[before.len() - chain..].contains(".*") {
                    ctx.report(t.text_range(), message);
                    continue;
                }
                ctx.report_fix(
                    t.text_range(),
                    message,
                    ("Use square brackets", vec![Edit::replace(t.text_range(), fixed)]),
                );
            }
        }
    }
}

rule! {
    pub CommentSyntax {
        id: "comment-syntax",
        category: Style,
        default: Off,
        fix: Safe,
        description: "Reports a `//` comment where `#` is the convention. The fix writes `#`.",
        why: "Both forms are valid in the language, but the style that the Terraform documentation \
                  and the formatter use is `#`. Comments in one style are easy to search for and look \
                  the same in every module.",
        example: "// note   # note",
    }

    fn check_file(&self, file: &FileContext<'_>, ctx: &mut RuleContext<'_>) {
        for t in file.root.descendants_with_tokens().filter_map(|e| e.into_token()) {
            if t.kind() == k::COMMENT && t.text().starts_with("//") {
                let marker = TextRange::at(t.text_range().start(), 2.into());
                ctx.report_fix(
                    marker,
                    "single line comments should begin with #",
                    ("Use #", vec![Edit::replace(marker, "#")]),
                );
            }
        }
    }
}

/// `snake_case`, or `mixed_snake_case` with capitals allowed.
fn well_named(name: &str, mixed: bool) -> bool {
    let word = |w: &str| {
        !w.is_empty()
            && w.chars().all(|c| {
                c.is_ascii_digit() || c.is_ascii_lowercase() || mixed && c.is_ascii_uppercase()
            })
    };
    name.starts_with(|c: char| c.is_ascii_alphabetic() && (mixed || c.is_ascii_lowercase()))
        && name.split('_').all(word)
}

rule! {
    pub NamingConvention {
        id: "naming-convention",
        category: Style,
        default: Off,
        description: "Reports the name of a variable, output, module, resource, data source or local that \
                  does not follow the format: the first label of `variable`, `output` and `module`, \
                  the second of `resource` and `data`, and the names assigned in `locals`. The option \
                  `format` is `snake_case` (lower case letters, digits, single underscores) or \
                  `mixed_snake_case` (upper case letters too).",
        example: "variable \"myVar\" {}   // my_var",
        options: [
            OptionDecl {
                name: "format",
                default: Opt::Str("snake_case"),
                check: Check::OneOf(&["snake_case", "mixed_snake_case"]),
                description: "`snake_case` (lower case letters, digits, single underscores) or \
                          `mixed_snake_case` (upper case letters too).",
            },
        ],
        kinds: &[k::BLOCK],
    }

    fn check(&self, node: &SyntaxNode, ctx: &mut RuleContext<'_>) {
        let mixed = ctx.options.string("format") == "mixed_snake_case";
        let Some(kind) = block_type(node) else { return };
        let names: Vec<(String, TextRange)> = match kind.as_str() {
            "variable" | "output" | "module" => labels(node).into_iter().take(1).map(|(n, t)| (n, t.text_range())).collect(),
            "resource" | "data" => labels(node).into_iter().skip(1).take(1).map(|(n, t)| (n, t.text_range())).collect(),
            "locals" => node.child(k::BODY)
                .into_iter()
                .flat_map(|b| b.children().collect::<Vec<_>>())
                .filter(|a| a.kind() == k::ATTRIBUTE)
                .filter_map(|a| a.tokens().find(|t| t.kind() == k::IDENT))
                .map(|t| (t.text().to_string(), t.text_range()))
                .collect(),
            _ => return,
        };
        for (name, range) in names {
            if !well_named(&name, mixed) {
                ctx.report(range, format!("`{name}` is not in {}", ctx.options.string("format")));
            }
        }
    }
}
