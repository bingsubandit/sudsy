//! `sudsy format [--check] [paths...]`

use anyhow::{Context, Result, anyhow};
use clap::Args;
use commands::session::{Session, Sink};
use core_incremental::{Database, Failure, File, Stage, format, format_changes};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Args)]
pub struct FormatArgs {
    /// Report files that would change instead of writing them.
    #[arg(long)]
    check: bool,
    /// Files or directories; the current directory when omitted.
    paths: Vec<PathBuf>,
}

#[derive(Default)]
struct Summary {
    formatted: usize,
    changed: usize,
    failed: usize,
}

/// Why a file did not format.
enum Failed {
    /// Only this file; the run goes on.
    File(anyhow::Error),
    /// Invalid format options: the run stops, as it always has.
    Run(anyhow::Error),
}

pub fn run(args: FormatArgs) -> Result<ExitCode> {
    let session = Session::open(&args.paths, None, Sink::terminal())?;
    let (db, project) = (&session.db, &session.project);
    // A check keeps a flag per file, not the formatted text.
    let loaded = session.load_all(|db, file| {
        if args.check {
            let _ = format_changes(db, file);
        } else {
            format(db, file);
        }
    });

    // Reported in path order, so the output does not depend on thread timing.
    let mut summary = Summary::default();
    for (path, file) in session.paths.iter().zip(loaded) {
        match finish(db, file, args.check) {
            Ok(changed) => {
                summary.formatted += 1;
                if changed {
                    summary.changed += 1;
                    if args.check {
                        println!("would reformat {}", project.show(path));
                    }
                }
            }
            Err(Failed::Run(e)) => return Err(e),
            Err(Failed::File(e)) => {
                if !session.note_skipped(path, &e) {
                    summary.failed += 1;
                    session
                        .sink
                        .file_error(&project.show(path), &format!("{e:#}"));
                }
            }
        }
    }
    session.report_skipped();
    report(&summary, args.check);
    Ok(if summary.failed > 0 {
        ExitCode::from(2)
    } else if args.check && summary.changed > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}
/// Writes the formatted file unless `check`; returns whether its content changed.
fn finish(db: &Database, file: Result<File>, check: bool) -> Result<bool, Failed> {
    let file = file.map_err(Failed::File)?;
    let failed = |failure: &Failure| match failure.stage {
        Stage::Options | Stage::Config => Failed::Run(anyhow!("{}", failure.message)),
        _ => Failed::File(anyhow!("{}", failure.message)),
    };
    if check {
        return format_changes(db, file)
            .as_ref()
            .map(|c| *c)
            .map_err(failed);
    }
    let output = format(db, file).as_ref().map_err(failed)?;
    if *output == *file.text(db) {
        return Ok(false);
    }
    if !check {
        let bytes = commands::atomic::encode_like_file(file.path(db), output, file.had_bom(db))
            .map_err(Failed::File)?;
        commands::atomic::write(file.path(db), &bytes)
            .context("writing the file")
            .map_err(Failed::File)?;
    }
    Ok(true)
}

fn report(s: &Summary, check: bool) {
    let verb = if check {
        "would reformat"
    } else {
        "reformatted"
    };
    eprintln!(
        "{} file(s) checked, {} {verb}, {} unchanged{}{}",
        s.formatted + s.failed,
        s.changed,
        s.formatted - s.changed,
        if s.failed > 0 {
            format!(", {} failed", s.failed)
        } else {
            String::new()
        },
        match core_format::copied_through_files() {
            0 => String::new(),
            n => format!(", {n} copied through"),
        }
    );
}
