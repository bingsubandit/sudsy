//! `sudsy check [paths...]`: `format --check` and `lint` in one run, for CI. A file that
//! `format` would change is reported like any other diagnostic (rule `format`, an error), so every
//! output format carries it.

use crate::lint::{LintArgs, collect, exit_code};
use crate::session::Sink;
use anyhow::{Result, anyhow};
use core_incremental::{Stage, format_changes, lint as lint_query};
use core_rules::{Category, Diagnostic, FORMAT, Severity};
use core_syntax::{TextRange, TextSize};
use std::sync::Arc;

pub fn run(args: LintArgs, sink: Arc<Sink>) -> Result<u8> {
    let base = args.report.base()?;
    let mut session = args.report.open(sink)?;
    let loaded = session.load_linted(|db, file| {
        lint_query(db, file);
        let _ = format_changes(db, file);
    });
    let mut collected = collect(&session, &loaded)?;
    let db = &session.db;
    let files = loaded.iter().filter_map(|f| f.as_ref().ok());
    for (entry, file) in collected.files.iter_mut().zip(files) {
        // A file that does not parse is reported by `lint`; it has nothing to format.
        if lint_query(db, *file).as_ref().is_ok_and(|l| !l.parses) {
            continue;
        }
        match format_changes(db, *file) {
            Ok(false) => {}
            Ok(true) => {
                entry.diagnostics.insert(
                    0,
                    Diagnostic {
                        rule: FORMAT.into(),
                        category: Category::Style,
                        severity: Severity::Error,
                        message: "the file is not formatted; run `sudsy format`".into(),
                        range: TextRange::empty(TextSize::from(0)),
                        related: Vec::new(),
                        fixes: Vec::new(),
                    },
                );
            }
            Err(failure) if matches!(failure.stage, Stage::Options | Stage::Config) => {
                return Err(anyhow!("{}", failure.message));
            }
            Err(failure) => {
                collected.failed += 1;
                session.sink.file_error(&entry.path, &failure.message);
            }
        }
    }
    args.print(&session, base.as_ref(), &loaded, &mut collected.files)?;
    Ok(exit_code(&collected))
}
