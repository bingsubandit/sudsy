//! The tools of `sudsy mcp`: `check`, `fix`, `explain`, `search` and `test_rule`. Each answers
//! with the text the CLI prints (the human report with source lines and fix ids), which costs an
//! agent fewer tokens than JSON. Arguments a tool does not know, or of the wrong type, are a tool
//! error the model can read and correct; an unknown tool is a JSON-RPC error.

use crate::{Answer, INVALID_PARAMS};
use commands::lint::{LintArgs, ReportArgs};
use commands::report::OutputFormat;
use commands::session::Sink;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::sync::Arc;

struct Tool {
    name: &'static str,
    description: &'static str,
    /// `(name, JSON Schema of the value)`.
    arguments: fn() -> Vec<(&'static str, Value)>,
    required: &'static [&'static str],
    read_only: bool,
}

fn paths(what: &str) -> Value {
    json!({"type": "array", "items": {"type": "string"}, "description": format!(
        "Files or directories, relative to the project root; {what} when omitted.")})
}

fn check_args() -> Vec<(&'static str, Value)> {
    vec![
        ("paths", paths("the whole project")),
        (
            "new",
            json!({"type": ["boolean", "string"], "description":
                "Only findings that are new against a git revision: true for HEAD (the uncommitted \
                 changes), or a revision such as \"origin/main\". Use it in a repository that has \
                 findings already; a clean result is then empty."}),
        ),
    ]
}

fn fix_args() -> Vec<(&'static str, Value)> {
    vec![
        ("paths", paths("the whole project")),
        (
            "unsafe",
            json!({"type": "boolean", "description":
                "Also apply the unsafe fixes (they can change behaviour; a report lists them as \
                 `fix ID (unsafe)`). Default: `fix.unsafe` of sudsy.yaml (false when unset); false means only the safe ones."}),
        ),
        (
            "apply",
            json!({"type": "array", "items": {"type": "string"}, "description":
                "Apply exactly these fix ids of a `check` report (the 6 characters after `fix`, \
                 suggestions included) and no other fix. Not with `unsafe`."}),
        ),
    ]
}

fn explain_args() -> Vec<(&'static str, Value)> {
    vec![(
        "rule",
        json!({"type": "string", "description":
            "A rule id from a report (the text in brackets: `warning[no-empty-block]`), an id of \
             another tool (`SA1005`, `E501`, `no-console`), or a word to look for in the rules."}),
    )]
}

fn language() -> Value {
    let providers = languages::providers();
    let names: Vec<&str> = providers.iter().map(|p| p.language()).collect();
    json!({"type": "string", "description": format!(
        "The language of the pattern and of the files searched, one of: {}.", names.join(", "))})
}

fn search_args() -> Vec<(&'static str, Value)> {
    vec![
        (
            "pattern",
            json!({"type": "string", "description":
                "Code of the language with metavariables: `$X` matches one node, `$$$ARGS` any \
                 number of them, e.g. `console.log($$$ARGS)` or `if ($A == null) { $$$B }`. It \
                 matches the syntax tree, so spacing, line breaks and comments do not matter, and \
                 a match in a string or comment is no match."}),
        ),
        ("language", language()),
        ("paths", paths("the whole project")),
    ]
}

fn test_rule_args() -> Vec<(&'static str, Value)> {
    vec![
        (
            "rule",
            json!({"type": "string", "description":
                "A pattern rule file (YAML), as it would be saved and listed under \
                 `plugins: {patterns: [...]}` in sudsy.yaml: `id`, `language`, `message`, \
                 `rule: {pattern: ...}` (also `kind`, `regex`, `inside`, `has`, `not`, `any`, \
                 `all`), optionally `constraints`, `fix`, `fix-kind`, `severity`."}),
        ),
        (
            "code",
            json!({"type": "string", "description":
                "Code to run the rule on. Without it the rule runs on the files of `paths`."}),
        ),
        (
            "path",
            json!({"type": "string", "description":
                "The file name `code` is read as, which picks the language and its variant \
                 (`example.tsx`); a file of the rule's language when omitted."}),
        ),
        ("paths", paths("the whole project, when `code` is omitted")),
    ]
}

const TOOLS: [Tool; 5] = [
    Tool {
        name: "check",
        description: "Lint the files and check their formatting with the project's Sudsy config. \
            Each finding is `path:line:col: severity[rule]: message`, then the source line and \
            the fixes: `fix (safe)` is applied by `fix`, `fix ID (unsafe|suggestion)` needs a \
            decision and is applied by `fix` with `apply: [ID]`. Ends with a summary line.",
        arguments: check_args,
        required: &[],
        read_only: true,
    },
    Tool {
        name: "fix",
        description: "Apply fixes, then format the changed files, and report what is left (as \
            `check` does). Rewrites files on disk: read a file again before editing it.",
        arguments: fix_args,
        required: &[],
        read_only: false,
    },
    Tool {
        name: "explain",
        description: "What a rule reports and why, its options with defaults, and an example.",
        arguments: explain_args,
        required: &["rule"],
        read_only: true,
    },
    Tool {
        name: "search",
        description: "Structural search: find code by its syntax tree instead of its text, \
            in the files of one language. Each match is `path:line: source line`, then a count.",
        arguments: search_args,
        required: &["pattern", "language"],
        read_only: true,
    },
    Tool {
        name: "test_rule",
        description: "Try a pattern rule without saving it: its findings on a code snippet (or \
            on files), with message and fix, as `check` would report them.",
        arguments: test_rule_args,
        required: &["rule"],
        read_only: true,
    },
];

/// The `tools` of `tools/list`.
pub fn list() -> Vec<Value> {
    TOOLS
        .iter()
        .map(|t| {
            let properties: Map<String, Value> = (t.arguments)()
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect();
            json!({
                "name": t.name,
                "description": t.description,
                "inputSchema": {
                    "type": "object",
                    "properties": properties,
                    "required": t.required,
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": t.read_only},
            })
        })
        .collect()
}

/// The arguments of one call, checked against the tool's schema as they are read.
struct Args<'a>(&'a Map<String, Value>);

type Bad = String;

impl Args<'_> {
    fn text(&self, key: &str) -> Result<Option<String>, Bad> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(_) => Err(format!("`{key}` must be a string")),
        }
    }

    fn required(&self, key: &str) -> Result<String, Bad> {
        self.text(key)?
            .ok_or_else(|| format!("`{key}` is required"))
    }

    fn flag(&self, key: &str) -> Result<bool, Bad> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(false),
            Some(Value::Bool(b)) => Ok(*b),
            Some(_) => Err(format!("`{key}` must be true or false")),
        }
    }

    /// A flag that can be absent: `None` leaves the choice to the config.
    fn opt_flag(&self, key: &str) -> Result<Option<bool>, Bad> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(None),
            _ => self.flag(key).map(Some),
        }
    }

    fn strings(&self, key: &str) -> Result<Vec<String>, Bad> {
        let bad = || format!("`{key}` must be a list of strings");
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(Vec::new()),
            Some(Value::Array(items)) => items
                .iter()
                .map(|v| v.as_str().map(String::from).ok_or_else(bad))
                .collect(),
            Some(_) => Err(bad()),
        }
    }

    fn paths(&self) -> Result<Vec<PathBuf>, Bad> {
        Ok(self
            .strings("paths")?
            .into_iter()
            .map(PathBuf::from)
            .collect())
    }

    /// `new`: true is `HEAD`, a string a revision.
    fn base(&self) -> Result<Option<String>, Bad> {
        match self.0.get("new") {
            None | Some(Value::Null) | Some(Value::Bool(false)) => Ok(None),
            Some(Value::Bool(true)) => Ok(Some("HEAD".into())),
            Some(Value::String(rev)) => Ok(Some(rev.clone())),
            Some(_) => Err("`new` must be true, false or a git revision".into()),
        }
    }
}

/// What a tool returns: its text, and whether it is an error.
struct Reply {
    text: String,
    error: bool,
}

fn report(paths: Vec<PathBuf>, new: Option<String>) -> ReportArgs {
    ReportArgs {
        paths,
        format: Some(OutputFormat::Human),
        analysis: None,
        new,
    }
}

/// Runs a command that reports into a captured sink: its report, then its messages; exit code 2
/// (a file could not be processed, an unknown fix id) is an error.
fn captured(run: impl FnOnce(Arc<Sink>) -> anyhow::Result<u8>) -> anyhow::Result<Reply> {
    let sink = Sink::captured();
    let code = run(sink.clone())?;
    let out = sink.take();
    let mut text = out.report + &out.messages;
    if text.is_empty() {
        text = "No new findings.\n".into();
    }
    Ok(Reply {
        text,
        error: code == 2,
    })
}

fn run(name: &str, args: &Args) -> Result<anyhow::Result<Reply>, Bad> {
    let text = |r: anyhow::Result<String>| r.map(|text| Reply { text, error: false });
    Ok(match name {
        "check" => {
            let lint = LintArgs {
                report: report(args.paths()?, args.base()?),
                rule: Vec::new(),
            };
            captured(|sink| commands::check::run(lint, sink))
        }
        "fix" => {
            let (allow_unsafe, apply) = (args.opt_flag("unsafe")?, args.strings("apply")?);
            // Absent `unsafe` follows `fix.unsafe` of sudsy.yaml; `false` means safe only.
            let fix = commands::fix::FixArgs {
                report: report(args.paths()?, None),
                allow_unsafe: allow_unsafe == Some(true),
                safe: allow_unsafe == Some(false) && apply.is_empty(),
                apply,
            };
            if fix.allow_unsafe && !fix.apply.is_empty() {
                return Err("give `unsafe` or `apply`, not both".into());
            }
            captured(|sink| commands::fix::run(fix, sink))
        }
        "explain" => text(commands::rules::text(&commands::rules::RulesArgs {
            term: Some(args.required("rule")?),
            language: None,
        })),
        "search" => {
            let (pattern, language) = (args.required("pattern")?, args.required("language")?);
            let paths = args.paths()?;
            text(commands::search::search(
                &pattern,
                &language,
                &paths,
                Sink::captured(),
            ))
        }
        "test_rule" => {
            let (rule, code, path) = (
                args.required("rule")?,
                args.text("code")?,
                args.text("path")?,
            );
            let paths = args.paths()?;
            text(commands::search::test_rule(
                &rule,
                code.as_deref(),
                path.as_deref(),
                &paths,
                Sink::captured(),
            ))
        }
        _ => unreachable!("a listed tool"),
    })
}

/// `tools/call`.
pub fn call(params: &Value) -> Answer {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let Some(tool) = TOOLS.iter().find(|t| t.name == name) else {
        let names: Vec<&str> = TOOLS.iter().map(|t| t.name).collect();
        return Err((
            INVALID_PARAMS,
            format!("unknown tool `{name}`; the tools are {}", names.join(", ")),
        ));
    };
    let empty = Map::new();
    let arguments = match params.get("arguments") {
        None | Some(Value::Null) => &empty,
        Some(Value::Object(map)) => map,
        Some(_) => {
            return Ok(result(
                "invalid arguments: `arguments` must be an object",
                true,
            ));
        }
    };
    let known: Vec<&str> = (tool.arguments)().iter().map(|(k, _)| *k).collect();
    if let Some(unknown) = arguments.keys().find(|k| !known.contains(&k.as_str())) {
        return Ok(result(
            &format!(
                "invalid arguments: `{name}` has no argument `{unknown}`; it takes {}",
                known.join(", ")
            ),
            true,
        ));
    }
    let outcome =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(name, &Args(arguments))));
    Ok(match outcome {
        Ok(Ok(Ok(reply))) => result(&reply.text, reply.error),
        Ok(Ok(Err(e))) => result(&format!("error: {e:#}"), true),
        Ok(Err(bad)) => result(&format!("invalid arguments: {bad}"), true),
        Err(_) => result(
            "error: Sudsy failed inside (a panic); the details are on stderr",
            true,
        ),
    })
}

fn result(text: &str, error: bool) -> Value {
    json!({"content": [{"type": "text", "text": text}], "isError": error})
}
