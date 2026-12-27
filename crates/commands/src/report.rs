//! Output formats for diagnostics: human-readable (`human.rs`), JSON, SARIF and GitHub Actions
//! annotations. Rendering is a pure function of the diagnostics, so the formats are snapshot-tested.

use crate::session::Skip;
use clap::ValueEnum;
use core_rules::fix_ids::fix_ids;
use core_rules::{Diagnostic, LineIndex, Severity};
use core_syntax::TextRange;
use serde_json::{Value, json};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    /// Each finding with its source line and fixes; collapsed by rule above 100 findings.
    #[default]
    Human,
    /// One line per finding.
    Concise,
    Json,
    Sarif,
    Github,
}

impl From<core_config::Output> for OutputFormat {
    fn from(o: core_config::Output) -> OutputFormat {
        use core_config::Output;
        match o {
            Output::Human => OutputFormat::Human,
            Output::Concise => OutputFormat::Concise,
            Output::Json => OutputFormat::Json,
            Output::Sarif => OutputFormat::Sarif,
            Output::Github => OutputFormat::Github,
        }
    }
}

/// The diagnostics of one file, with the text they point into.
pub struct FileDiagnostics {
    /// As printed: relative to the working directory, with `/`.
    pub path: String,
    pub text: String,
    pub diagnostics: Vec<Diagnostic>,
}

/// `(id, description)` of every rule a report can mention, for SARIF's rule table.
pub type Catalog = Vec<(String, String)>;

pub(crate) struct Position {
    pub line: usize,
    pub column: usize,
    offset: usize,
}

pub(crate) fn position(
    file: &FileDiagnostics,
    lines: &LineIndex,
    offset: core_syntax::TextSize,
) -> Position {
    let (line, column) = lines.line_col(&file.text, offset);
    Position {
        line,
        column,
        offset: usize::from(offset),
    }
}

fn span(file: &FileDiagnostics, lines: &LineIndex, range: TextRange) -> (Position, Position) {
    (
        position(file, lines, range.start()),
        position(file, lines, range.end()),
    )
}

/// `collapse`: a long human report may be collapsed by rule (not when the run names the rules).
/// `catalog` is called only for SARIF: building it walks every rule of every language.
pub fn render(
    format: OutputFormat,
    files: &[FileDiagnostics],
    catalog: impl FnOnce() -> Catalog,
    collapse: bool,
    skipped: &[Skip],
) -> String {
    match format {
        OutputFormat::Human => crate::human::human(files, collapse),
        OutputFormat::Concise => crate::human::concise(files),
        OutputFormat::Json => json_report(files, skipped),
        OutputFormat::Sarif => sarif(files, &catalog()),
        OutputFormat::Github => github(files),
    }
}

/// `(errors, warnings)`.
pub fn count(files: &[FileDiagnostics]) -> (usize, usize) {
    let all = files.iter().flat_map(|f| &f.diagnostics);
    let errors = all
        .clone()
        .filter(|d| d.severity == Severity::Error)
        .count();
    (errors, all.count() - errors)
}

/// Control characters (ANSI escapes, newlines that would fake a line such as a `::` workflow
/// command) shown as escapes: diagnostic text comes from repo-supplied rules and file names.
pub(crate) fn clean(s: &str) -> std::borrow::Cow<'_, str> {
    let bad = |c: char| c.is_control() && c != '\t';
    if !s.chars().any(bad) {
        return s.into();
    }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if bad(c) {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out.into()
}

fn location(file: &FileDiagnostics, lines: &LineIndex, range: TextRange) -> Value {
    let (start, end) = span(file, lines, range);
    json!({
        "start": { "line": start.line, "column": start.column, "offset": start.offset },
        "end": { "line": end.line, "column": end.column, "offset": end.offset },
    })
}

fn json_report(files: &[FileDiagnostics], skipped: &[Skip]) -> String {
    let mut diagnostics = Vec::new();
    for file in files {
        let lines = LineIndex::new(&file.text);
        let ids = fix_ids(&file.path, &file.text, &lines, &file.diagnostics);
        for (d, ids) in file.diagnostics.iter().zip(ids) {
            let related: Vec<Value> = d
                .related
                .iter()
                .map(|r| json!({ "message": r.message, "range": location(file, &lines, r.range) }))
                .collect();
            let fixes: Vec<Value> = d
                .fixes
                .iter()
                .zip(ids)
                .map(|(f, id)| {
                    let edits: Vec<Value> = f
                        .edits
                        .iter()
                        .map(|e| {
                            json!({
                                "start": usize::from(e.range.start()),
                                "end": usize::from(e.range.end()),
                                "text": e.text,
                            })
                        })
                        .collect();
                    let mut fix =
                        json!({ "title": f.title, "kind": f.kind.as_str(), "edits": edits });
                    if let Some(id) = id {
                        fix["id"] = id.into();
                    }
                    fix
                })
                .collect();
            diagnostics.push(json!({
                "path": file.path,
                "rule": d.rule,
                "category": d.category.as_str(),
                "severity": d.severity.as_str(),
                "message": d.message,
                "range": location(file, &lines, d.range),
                "related": related,
                "fixes": fixes,
            }));
        }
    }
    let (errors, warnings) = count(files);
    let report = json!({
        "version": 1,
        "summary": { "errors": errors, "warnings": warnings },
        "diagnostics": diagnostics,
        "skipped": skipped
            .iter()
            .map(|s| json!({ "path": s.path, "kind": s.kind, "reason": s.reason }))
            .collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&report).expect("a JSON value serializes") + "\n"
}

fn sarif(files: &[FileDiagnostics], catalog: &Catalog) -> String {
    let rules: Vec<Value> = catalog
        .iter()
        .map(|(id, text)| json!({ "id": id, "shortDescription": { "text": text } }))
        .collect();
    let mut results = Vec::new();
    for file in files {
        let lines = LineIndex::new(&file.text);
        for d in &file.diagnostics {
            let (start, end) = span(file, &lines, d.range);
            results.push(json!({
                "ruleId": d.rule,
                "level": match d.severity { Severity::Error => "error", Severity::Warning => "warning" },
                "message": { "text": d.message },
                "locations": [{
                    "physicalLocation": {
                        "artifactLocation": { "uri": file.path },
                        "region": {
                            "startLine": start.line,
                            "startColumn": start.column,
                            "endLine": end.line,
                            "endColumn": end.column,
                        },
                    },
                }],
            }));
        }
    }
    let report = json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": { "driver": {
                "name": "sudsy",
                "version": env!("CARGO_PKG_VERSION"),
                "rules": rules,
            } },
            "results": results,
        }],
    });
    serde_json::to_string_pretty(&report).expect("a JSON value serializes") + "\n"
}

/// The escapes GitHub's workflow commands need: in the message, and in a property also `:` and `,`.
fn escape(s: &str, property: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '%' => out.push_str("%25"),
            '\r' => out.push_str("%0D"),
            '\n' => out.push_str("%0A"),
            ':' if property => out.push_str("%3A"),
            ',' if property => out.push_str("%2C"),
            c => out.push(c),
        }
    }
    out
}

fn github(files: &[FileDiagnostics]) -> String {
    let mut out = String::new();
    for file in files {
        let lines = LineIndex::new(&file.text);
        for d in &file.diagnostics {
            let (start, end) = span(file, &lines, d.range);
            let _ = writeln!(
                out,
                "::{} file={},line={},col={},endLine={},endColumn={},title={}::{}",
                d.severity.as_str(),
                clean(&escape(&file.path, true)),
                start.line,
                start.column,
                end.line,
                end.column,
                escape(&d.rule, true),
                clean(&escape(&d.message, false)),
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::OutputFormat;
    use super::{clean, render};

    #[test]
    fn control_characters_are_shown_as_escapes() {
        assert_eq!(clean("a\u{1b}[31m\n::x\tb"), "a\\u{1b}[31m\\n::x\tb");
        assert_eq!(clean("plain"), "plain");
    }

    #[test]
    fn only_sarif_builds_the_rule_catalog() {
        for format in [
            OutputFormat::Human,
            OutputFormat::Concise,
            OutputFormat::Json,
            OutputFormat::Github,
        ] {
            render(
                format,
                &[],
                || panic!("catalog built for {format:?}"),
                true,
                &[],
            );
        }
        let sarif = render(
            OutputFormat::Sarif,
            &[],
            || vec![("r".into(), "s".into())],
            true,
            &[],
        );
        assert!(sarif.contains("\"id\": \"r\""), "{sarif}");
    }
}
