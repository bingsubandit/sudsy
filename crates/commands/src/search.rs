//! Structural search and rule trials: a pattern rule (`core-patterns`, compiled with the
//! providers' snippet parsers) runs alone, syntax only, over the project's files or a snippet.
//! `search` reports `path:line: source line` per match; `test_rule` the human report with the
//! rule's message and fixes. Used by the MCP server's `search` and `test_rule` tools.

use crate::human::match_line;
use crate::report::FileDiagnostics;
use crate::session::{Session, Sink, database, load, par_map};
use anyhow::{Result, anyhow, bail};
use core_incremental::{Database, Db, File, lint, run_given};
use core_patterns::PatternRule;
use core_rules::{ALL_LANGUAGES, LineIndex, Rule};
use provider_api::{FilePattern, LanguageProvider};
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::Arc;

/// Matches listed by `search` at most; the count covers all.
const LISTED: usize = 200;

/// The files with matches, how many files were searched and how many did not parse.
struct Found {
    files: Vec<FileDiagnostics>,
    searched: usize,
    unparsed: usize,
}

fn compile(source: &str, db: &Database) -> Result<Vec<(String, PatternRule)>> {
    let rules = languages::compile_patterns(source, db.providers())
        .map_err(|e| anyhow!("the rule does not compile: {e}"))?;
    if rules.is_empty() {
        bail!("the YAML holds no rule");
    }
    Ok(rules)
}

/// Runs `rules` on each file of `session` whose language they are written for.
fn run_files(session: &Session, rules: &[(String, PatternRule)]) -> Found {
    let (db, project) = (&session.db, &session.project);
    let results = par_map(db, &session.paths, |db, path| {
        let language = db.providers()[db.provider_index(path)?].language();
        let mine: Vec<&dyn Rule> = rules
            .iter()
            .filter(|(l, _)| l == language || l == ALL_LANGUAGES)
            .map(|(_, r)| r as &dyn Rule)
            .collect();
        if mine.is_empty() {
            return None;
        }
        let found = load(db, project, path).and_then(|file| {
            run_given(db, file, &mine)
                .map(|d| (file, d))
                .map_err(|f| anyhow!("{}", f.message))
        });
        Some(found)
    });
    let mut out = Found {
        files: Vec::new(),
        searched: 0,
        unparsed: 0,
    };
    let ran = session.paths.iter().zip(results);
    for (path, found) in ran.filter_map(|(p, f)| Some((p, f?))) {
        out.searched += 1;
        match found {
            Ok((file, Some(diagnostics))) if !diagnostics.is_empty() => {
                out.files.push(FileDiagnostics {
                    path: project.show(path),
                    text: file.text(db).clone(),
                    diagnostics,
                });
            }
            Ok((_, Some(_))) => {}
            Ok((_, None)) => out.unparsed += 1,
            Err(e) if session.note_skipped(path, &e) => {}
            Err(e) => session.sink.file_error(&project.show(path), &e),
        }
    }
    session.report_skipped();
    out
}

fn summary(out: &mut String, found: &Found) {
    let matches: usize = found.files.iter().map(|f| f.diagnostics.len()).sum();
    let _ = write!(
        out,
        "{matches} match(es) in {} file(s); {} file(s) searched",
        found.files.len(),
        found.searched
    );
    if found.unparsed > 0 {
        let _ = write!(out, ", {} skipped (syntax errors)", found.unparsed);
    }
    out.push('\n');
}

/// `pattern`, a code snippet of `language` with `$X` / `$$$ARGS` metavariables, searched in the
/// files of `paths` (the working directory when empty).
pub fn search(pattern: &str, language: &str, paths: &[PathBuf], sink: Arc<Sink>) -> Result<String> {
    let session = Session::open(paths, None, sink)?;
    let known = session.db.providers().iter().map(|p| p.language());
    if !known.clone().any(|l| l == language) {
        bail!("{}", core_config::unknown_name("language", language, known));
    }
    let quote = |s: &str| serde_json::Value::from(s).to_string();
    let source = format!(
        "id: search\nlanguage: {}\nmessage: match\nseverity: warn\nrule:\n  pattern: {}\n",
        quote(language),
        quote(pattern)
    );
    let found = run_files(&session, &compile(&source, &session.db)?);
    let mut out = String::new();
    let mut listed = 0;
    for file in &found.files {
        let lines = LineIndex::new(&file.text);
        for d in &file.diagnostics {
            if listed < LISTED {
                match_line(&mut out, file, &lines, d);
            }
            listed += 1;
        }
    }
    if listed > LISTED {
        let _ = writeln!(out, "... {} more", listed - LISTED);
    }
    summary(&mut out, &found);
    Ok(out)
}

/// A file name the provider reads as its language: `snippet.<extension>`, or its file name.
fn example_path(provider: &dyn LanguageProvider) -> Option<String> {
    fn name(p: &FilePattern) -> Option<String> {
        match p {
            FilePattern::Extension(ext) => Some(format!("snippet.{ext}")),
            FilePattern::FileName(n) if !n.contains(['*', '/']) => Some(n.clone()),
            FilePattern::Except { pattern, .. } => name(pattern),
            _ => None,
        }
    }
    provider
        .file_matchers()
        .iter()
        .find_map(|m| name(&m.pattern))
}

/// What `test_rule` reports: the findings of the pattern rule file `rule` on `code` (read as the
/// file `path`, by default a file of the rule's language), or on the files of `paths` without
/// `code`.
pub fn test_rule(
    rule: &str,
    code: Option<&str>,
    path: Option<&str>,
    paths: &[PathBuf],
    sink: Arc<Sink>,
) -> Result<String> {
    let Some(code) = code else {
        let session = Session::open(paths, None, sink)?;
        let found = run_files(&session, &compile(rule, &session.db)?);
        let mut out = crate::human::human(&found.files, true);
        summary(&mut out, &found);
        return Ok(out);
    };
    let (_, db) = database(None)?;
    let rules = compile(rule, &db)?;
    let name = match path {
        Some(p) => p.to_string(),
        None => {
            let language = &rules[0].0;
            db.providers()
                .iter()
                .find(|p| p.language() == language)
                .and_then(|p| example_path(p.as_ref()))
                .ok_or_else(|| {
                    anyhow!("rule `{}` is for `{language}`: give `path`, a file name of the language of the code", rules[0].1.meta().id)
                })?
        }
    };
    let full = std::env::current_dir()?.join(&name);
    if !db.supports(&full) {
        bail!("no language reads a file named `{name}`");
    }
    let file = File::from_bytes(&db, full, name.as_str(), 1, code.as_bytes().to_vec())?;
    let language = db.providers()[db.provider_index(file.path(&db)).expect("supported")].language();
    let mine: Vec<&dyn Rule> = rules
        .iter()
        .filter(|(l, _)| l == language || l == ALL_LANGUAGES)
        .map(|(_, r)| r as &dyn Rule)
        .collect();
    if mine.is_empty() {
        bail!("`{name}` is {language}; the rule is for another language");
    }
    let shown = |diagnostics| FileDiagnostics {
        path: name.clone(),
        text: code.to_string(),
        diagnostics,
    };
    let Some(diagnostics) = run_given(&db, file, &mine).map_err(|f| anyhow!("{}", f.message))?
    else {
        // The syntax errors, so the snippet can be corrected.
        let errors = lint(&db, file)
            .as_ref()
            .map(|l| l.diagnostics.clone())
            .unwrap_or_default();
        let report = crate::human::human(&[shown(errors)], false);
        return Ok(format!(
            "{report}the code does not parse as {language}, so no rule ran\n"
        ));
    };
    let n = diagnostics.len();
    let report = crate::human::human(&[shown(diagnostics)], false);
    Ok(format!("{report}{n} match(es)\n"))
}
