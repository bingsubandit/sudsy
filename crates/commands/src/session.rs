//! What every command that works on files shares: the project, the database with its config, the
//! files to process (discovered, filtered by the config's include and exclude) and where the
//! output goes.

use anyhow::{Context, Result};
use core_config::Depth;
use core_incremental::{
    Database, File, Skipped, directory_scope, for_one_file, module_facts, open_projects,
    reads_index,
};
use languages::{Project, providers};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Where a command's report (stdout) and messages (stderr) go: the terminal, or a buffer the MCP
/// server returns to the agent.
#[derive(Default)]
pub struct Sink {
    captured: Option<Mutex<Captured>>,
    /// The missing-runtime message was shown in full once.
    runtime_shown: AtomicBool,
}

/// The text a captured run wrote.
#[derive(Clone, Debug, Default)]
pub struct Captured {
    pub report: String,
    pub messages: String,
}

impl Sink {
    pub fn terminal() -> Arc<Sink> {
        Arc::new(Sink::default())
    }

    pub fn captured() -> Arc<Sink> {
        Arc::new(Sink {
            captured: Some(Mutex::default()),
            ..Sink::default()
        })
    }

    /// Is a person at the terminal? Notes that only a person acts on (a language that is off) are
    /// left out of an agent's output: a captured run, or stderr piped (`SUDSY_NOTES=1` shows them).
    pub fn interactive(&self) -> bool {
        self.captured.is_none()
            && (std::io::IsTerminal::is_terminal(&std::io::stderr())
                || std::env::var_os("SUDSY_NOTES").is_some())
    }

    /// Report text (stdout).
    pub fn report(&self, text: &str) {
        match &self.captured {
            Some(c) => c.lock().expect("sink").report.push_str(text),
            None => print!("{text}"),
        }
    }

    /// One message line (stderr).
    pub fn message(&self, line: impl std::fmt::Display) {
        match &self.captured {
            Some(c) => {
                let mut c = c.lock().expect("sink");
                let _ = std::fmt::Write::write_fmt(&mut c.messages, format_args!("{line}\n"));
            }
            None => eprintln!("{line}"),
        }
    }

    /// What a captured sink holds, emptied.
    pub fn take(&self) -> Captured {
        self.captured
            .as_ref()
            .map(|c| std::mem::take(&mut *c.lock().expect("sink")))
            .unwrap_or_default()
    }

    /// `error: path: message` for a file that could not be processed. The missing-runtime message
    /// is the same for every C# file, so it is shown in full once; later files only say they were
    /// skipped.
    pub fn file_error(&self, path: &str, message: &dyn std::fmt::Display) {
        let message = message.to_string();
        if message.starts_with(provider_api::RUNTIME_MISSING)
            && self.runtime_shown.swap(true, Ordering::Relaxed)
        {
            self.message(format_args!(
                "error: {path}: skipped (the .NET runtime is missing)"
            ));
        } else {
            self.message(format_args!("error: {path}: {message}"));
        }
    }
}

pub struct Session {
    pub project: Project,
    pub db: Database,
    /// Absolute paths, in the order they are reported.
    pub paths: Vec<PathBuf>,
    /// The folders and files named on the command line (the working directory when none), absolute.
    roots: Vec<PathBuf>,
    pub sink: Arc<Sink>,
    /// The files left untouched because they are of another dialect or a template language.
    skipped: Mutex<Vec<Skip>>,
    /// The minified files a walk left out: not linted, but they may declare names, so the symbol
    /// index reads them.
    minified: Vec<PathBuf>,
}

/// A file left untouched ([`core_incremental::Skipped`]).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Skip {
    pub kind: &'static str,
    pub reason: &'static str,
    /// As printed: relative to the working directory, with `/`.
    pub path: String,
}

impl Session {
    /// One database per run: the config is an input, and so is every file, created by the thread
    /// that reads it. `depth` is the command line's `--analysis`, which beats the config.
    pub fn open(args: &[PathBuf], depth: Option<Depth>, sink: Arc<Sink>) -> Result<Session> {
        let (project, db) = database(depth)?;
        // The files semantic rules bind against: what was named on the command line, else the
        // working directory.
        let roots = if args.is_empty() {
            vec![std::env::current_dir()?]
        } else {
            args.to_vec()
        };
        let filter = project.filter();
        let found = core_workspace::discover_files(&roots, &filter)?;
        db.open_project(&roots, &found);
        let paths: Vec<PathBuf> = core_workspace::discover_files(args, &filter)?
            .into_iter()
            .filter(|path| db.supports(path))
            .collect();
        let mut paths = crate::enabled::skip(&db, &project, paths, &sink);
        // Minified files are left out of a walk, not when named on the command line.
        let mut minified = Vec::new();
        if project.chain.skip_minified() {
            let named: Vec<PathBuf> = args
                .iter()
                .filter_map(|a| std::path::absolute(a).ok())
                .collect();
            let (kept, left): (Vec<PathBuf>, Vec<PathBuf>) = paths
                .into_iter()
                .partition(|p| named.contains(p) || !core_workspace::is_minified(p));
            paths = kept;
            if !left.is_empty() {
                sink.message(format_args!(
                    "note: {} minified file(s) skipped (`skip_minified: false` in sudsy.yaml handles them)",
                    left.len()
                ));
            }
            minified = left;
        }
        #[cfg(feature = "pack-mode")]
        let paths = crate::missing::skip(&db, &project, paths, &sink);
        let roots = roots
            .iter()
            .map(|r| std::path::absolute(r).unwrap_or_else(|_| r.clone()))
            .collect();
        Ok(Session {
            project,
            db,
            paths,
            roots,
            sink,
            skipped: Mutex::default(),
            minified,
        })
    }

    /// Whether `error` (of reading `path`) says the file is of a foreign dialect: it is then
    /// listed in [`Session::skipped`], and is no failure.
    pub fn note_skipped(&self, path: &Path, error: &anyhow::Error) -> bool {
        let Some(s) = error.downcast_ref::<Skipped>() else {
            return false;
        };
        self.skipped.lock().expect("skipped").push(Skip {
            kind: s.kind,
            reason: s.reason,
            path: self.project.show(path),
        });
        true
    }

    /// The skipped files, in path order within each kind.
    pub fn skipped(&self) -> Vec<Skip> {
        let mut all = self.skipped.lock().expect("skipped").clone();
        all.sort();
        all
    }

    /// One stderr line per kind of skipped file: `841 Flow files skipped (Flow is not supported)`.
    pub fn report_skipped(&self) {
        let all = self.skipped();
        for group in all.chunk_by(|a, b| (a.kind, a.reason) == (b.kind, b.reason)) {
            let n = group.len();
            self.sink.message(format_args!(
                "{n} {} file{} skipped ({})",
                group[0].kind,
                if n == 1 { "" } else { "s" },
                group[0].reason
            ));
        }
    }

    /// Reads every file into the database and runs `warm` on it, in parallel; the results of the
    /// queries `warm` runs stay memoized for the caller. Returned in `paths` order. The file's
    /// parse tree lives only while `warm` runs (one worker, one pass), so the run holds one tree
    /// per worker, not one per file.
    pub fn load_all(&self, warm: impl Fn(&Database, File) + Sync) -> Vec<Result<File>> {
        let project = &self.project;
        let loaded = par_map(&self.db, &self.paths, |db, path| {
            let file = load(db, project, path)?;
            for_one_file(|| warm(db, file));
            Ok(file)
        });
        self.warn_ignored_editorconfig_keys(&loaded);
        loaded
    }

    /// [`Session::load_all`] for the commands that lint. When a rule of one of the languages reads
    /// the symbol index, every file is read first, the projects are opened, and `warm` runs then,
    /// so that a rule sees all files of its project; otherwise one pass reads and warms each file.
    pub fn load_linted(&mut self, warm: impl Fn(&Database, File) + Sync) -> Vec<Result<File>> {
        // The directory phase reads the facts of the file's pass, never its tree.
        let warm = |db: &Database, file: File| {
            warm(db, file);
            if directory_scope(db, file).is_some() {
                let _ = module_facts(db, file);
            }
        };
        if !self.index_wanted() {
            return self.load_all(warm);
        }
        let loaded = self.load_all(|_, _| {});
        let files: Vec<File> = loaded
            .iter()
            .filter_map(|f| f.as_ref().ok().copied())
            .collect();
        let project = &self.project;
        let unlinted = par_map(&self.db, &self.minified, |db, path| load(db, project, path));
        let mut known = files.clone();
        known.extend(unlinted.into_iter().filter_map(Result::ok));
        open_projects(&mut self.db, &known, &self.roots);
        par_map(&self.db, &files, |db, file| {
            for_one_file(|| warm(db, *file))
        });
        loaded
    }

    /// Whether a rule of the language of some path reads the index, decided on the first path of
    /// each language.
    fn index_wanted(&self) -> bool {
        let mut probed = Vec::new();
        for path in &self.paths {
            let Some(provider) = self.db.provider_index(path) else {
                continue;
            };
            if probed.contains(&provider) {
                continue;
            }
            probed.push(provider);
            if load(&self.db, &self.project, path).is_ok_and(|f| reads_index(&self.db, f)) {
                return true;
            }
        }
        false
    }

    /// One stderr warning per `.editorconfig` line that sets a C# formatting key Sudsy does not
    /// follow, however many files it applies to.
    fn warn_ignored_editorconfig_keys(&self, loaded: &[Result<File>]) {
        let mut seen = std::collections::HashSet::new();
        for (path, file) in self.paths.iter().zip(loaded) {
            let Ok(file) = file else { continue };
            if path.extension().is_none_or(|e| e != "cs" && e != "csx") {
                continue;
            }
            for ignored in &file.editorconfig(&self.db).ignored {
                if seen.insert((ignored.file.clone(), ignored.line)) {
                    self.sink.message(format_args!(
                        "warning: {}:{}: `{} = {}` is not supported by Sudsy and is ignored",
                        self.project.show(&ignored.file),
                        ignored.line,
                        ignored.key,
                        ignored.value
                    ));
                }
            }
        }
    }
}

/// The project of the working directory and a database with its config and extensions, no file
/// in it yet.
pub fn database(depth: Option<Depth>) -> Result<(Project, Database)> {
    let providers = providers();
    let mut project = Project::load(&std::env::current_dir()?, &providers)?;
    if let Some(depth) = depth {
        project.chain = project.chain.clone().with_depth(depth);
    }
    let mut db = Database::new(providers);
    db.set_config(Ok(project.chain.clone()));
    db.set_extensions(project.extensions.clone());
    Ok((project, db))
}

/// Reads one file into the database.
pub fn load(db: &Database, project: &Project, path: &Path) -> Result<File> {
    let bytes = std::fs::read(path).context("reading the file")?;
    let file = File::from_bytes(db, path.to_path_buf(), project.show(path), 1, bytes)?;
    match core_incremental::skipped(db, file) {
        Some(skipped) => Err(skipped.into()),
        None => Ok(file),
    }
}

/// Runs `work` on every path on all cores. Inputs are only ever created, never set, while the
/// workers run: each works through its own handle on the database (a salsa handle shares the
/// memos) and claims the next path from a shared counter. Results come back in `paths` order.
pub fn par_map<I: Sync, T: Send>(
    db: &Database,
    paths: &[I],
    work: impl Fn(&Database, &I) -> T + Sync,
) -> Vec<T> {
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(paths.len());
    let next = AtomicUsize::new(0);
    let mut slots: Vec<Option<T>> = paths.iter().map(|_| None).collect();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                let db = db.clone();
                let (next, work) = (&next, &work);
                scope.spawn(move || {
                    let mut done = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(path) = paths.get(index) else {
                            break done;
                        };
                        done.push((index, work(&db, path)));
                    }
                })
            })
            .collect();
        for worker in workers {
            match worker.join() {
                Ok(done) => {
                    for (index, result) in done {
                        slots[index] = Some(result);
                    }
                }
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
    });
    slots
        .into_iter()
        .map(|slot| slot.expect("every path is claimed by one worker"))
        .collect()
}
