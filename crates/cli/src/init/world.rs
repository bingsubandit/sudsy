//! What `sudsy init` learns before it asks: the languages in the working directory, the presets
//! the binary has, and the configs of other tools that can be migrated.

use super::js_config::JsConfig;
use super::out::Out;
use super::{NotFound, Tool, migrate};
use anyhow::Result;
use clap::ValueEnum;
use provider_api::LanguageProvider;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// The scan stops at this many files or this much time, whichever comes first.
const MAX_FILES: usize = 20_000;
const MAX_TIME: Duration = Duration::from_secs(2);

pub struct Lang {
    pub name: String,
    pub files: usize,
    /// Off until the project names it (`languages: { <name>: on }`).
    pub off: bool,
    /// VS Code language ids of its crate.
    pub vscode: Vec<String>,
}

pub struct PresetInfo {
    pub name: String,
    pub text: &'static str,
    /// Sets formatting options (a style); otherwise it only sets rule levels.
    pub style: bool,
    /// Sets lint levels.
    pub rules: bool,
}

pub struct Found {
    pub tool: Tool,
    pub name: String,
    pub source: String,
    pub out: Out,
}

pub struct World {
    pub langs: Vec<Lang>,
    /// (path, index into `langs`) of every scanned file.
    pub files: Vec<(PathBuf, usize)>,
    pub capped: bool,
    pub presets: Vec<PresetInfo>,
    pub tools: Vec<Found>,
    /// Configs that exist but cannot be read, each with what to do.
    pub problems: Vec<String>,
    /// JavaScript configs that only the tool itself can resolve.
    pub js: Vec<JsConfig>,
    /// `.claude/` exists: the agent step is on by default.
    pub claude_dir: bool,
    pub vscode_dir: bool,
    pub github: bool,
    /// A new repository: no git repository, no commit, or fewer than [`NEW_REPO_COMMITS`]
    /// commits; a shallow clone is an existing one.
    pub new_repo: bool,
}

/// A repository with fewer commits than this is new.
const NEW_REPO_COMMITS: usize = 20;

fn is_new_repo(dir: &Path) -> bool {
    match core_workspace::git::Repo::discover(dir) {
        Ok(repo) => !repo.is_shallow() && repo.commits_up_to(NEW_REPO_COMMITS) < NEW_REPO_COMMITS,
        Err(_) => true,
    }
}

impl World {
    /// `dir` scanned for languages; `tools` also looks for the configs of other tools in the
    /// working directory.
    pub fn load(dir: &Path, providers: &[Box<dyn LanguageProvider>], tools: bool) -> Result<World> {
        let (langs, files, capped) = scan(dir, providers)?;
        let (tools, problems, js) = if tools { detect() } else { Default::default() };
        let github = dir.join(".github").is_dir()
            || std::fs::read_to_string(dir.join(".git/config"))
                .is_ok_and(|c| c.contains("github.com"));
        Ok(World {
            langs,
            files,
            capped,
            presets: presets(providers),
            tools,
            problems,
            js,
            claude_dir: dir.join(".claude").is_dir(),
            vscode_dir: dir.join(".vscode").is_dir(),
            github,
            new_repo: is_new_repo(dir),
        })
    }

    /// Only the presets: the working directory is not read.
    pub fn bare(providers: &[Box<dyn LanguageProvider>]) -> World {
        World {
            langs: Vec::new(),
            files: Vec::new(),
            capped: false,
            presets: presets(providers),
            tools: Vec::new(),
            problems: Vec::new(),
            js: Vec::new(),
            claude_dir: false,
            vscode_dir: false,
            github: false,
            new_repo: false,
        }
    }

    /// The style preset a tool's output extends for `language`, if any (rule-only presets do
    /// not decide the style).
    pub fn own_style<'a>(&self, out: &'a Out, language: &'a str) -> Option<&'a str> {
        out.presets_of(language)
            .find(|p| self.preset(p).is_some_and(|i| i.style))
    }

    /// The languages `out` sets something for that this repository has (all of them when nothing
    /// was scanned).
    pub fn covered(&self, out: &Out) -> Vec<String> {
        out.languages()
            .into_iter()
            .filter(|l| self.langs.is_empty() || self.langs.iter().any(|x| &x.name == l))
            .collect()
    }

    /// One scanned file of `language` per extension, at most `max`.
    pub fn samples(&self, language: &str, max: usize) -> Vec<&Path> {
        let mut seen: Vec<Option<&std::ffi::OsStr>> = Vec::new();
        let mut files = Vec::new();
        for (path, at) in &self.files {
            let ext = path.extension();
            if self.langs[*at].name == language && !seen.contains(&ext) && files.len() < max {
                seen.push(ext);
                files.push(path.as_path());
            }
        }
        files
    }

    pub fn preset(&self, name: &str) -> Option<&PresetInfo> {
        self.presets.iter().find(|p| p.name == name)
    }
}

/// The presets of every provider, each once (a dialect lists the presets of its base).
fn presets(providers: &[Box<dyn LanguageProvider>]) -> Vec<PresetInfo> {
    let mut seen = std::collections::HashSet::new();
    providers
        .iter()
        .flat_map(|p| p.option_schema().presets())
        .filter(|p| seen.insert(p.name.as_str()))
        .map(|p| describe(&p.name, p.text))
        .collect()
}

fn describe(name: &str, text: &'static str) -> PresetInfo {
    let tree: serde_json::Value = serde_saphyr::from_str(text).unwrap_or_default();
    let style = tree.as_object().is_some_and(|sections| {
        sections
            .values()
            .any(|s| s.get("format").is_some_and(|f| f.is_object()))
    });
    let rules = tree.as_object().is_some_and(|sections| {
        sections
            .values()
            .any(|s| s.get("lint").is_some_and(|f| f.is_object()))
    });
    PresetInfo {
        name: name.to_string(),
        text,
        style,
        rules,
    }
}

type Scanned = (Vec<Lang>, Vec<(PathBuf, usize)>, bool);

fn scan(dir: &Path, providers: &[Box<dyn LanguageProvider>]) -> Result<Scanned> {
    let seen = std::sync::Arc::new(AtomicUsize::new(0));
    let start = Instant::now();
    let over = {
        let seen = seen.clone();
        move || seen.load(Ordering::Relaxed) >= MAX_FILES || start.elapsed() > MAX_TIME
    };
    let filter = core_workspace::Filter {
        exclude: {
            let over = over.clone();
            std::sync::Arc::new(move |_| over())
        },
        include: std::sync::Arc::new(move |_| {
            seen.fetch_add(1, Ordering::Relaxed);
            true
        }),
    };
    let found = core_workspace::discover_files(&[dir.to_path_buf()], &filter)?;
    let mut langs: Vec<Lang> = Vec::new();
    let mut files = Vec::new();
    for path in found {
        let Some((i, _)) = provider_api::select_provider_index(providers, &path) else {
            continue;
        };
        let name = providers[i].language();
        let at = match langs.iter().position(|l| l.name == name) {
            Some(at) => at,
            None => {
                langs.push(Lang {
                    name: name.to_string(),
                    files: 0,
                    off: core_config::Need::enablement(
                        None,
                        languages::enabled_by_default(providers[i].crate_name()),
                        core_config::enable_all(),
                    ) != core_config::Enablement::On,
                    vscode: crate_ids(providers, name),
                });
                langs.len() - 1
            }
        };
        langs[at].files += 1;
        files.push((path, at));
    }
    // Most files first, by name among equals.
    let mut order: Vec<usize> = (0..langs.len()).collect();
    order.sort_by(|&a, &b| (langs[b].files, &langs[a].name).cmp(&(langs[a].files, &langs[b].name)));
    let rank = |i: usize| order.iter().position(|&o| o == i).expect("ranked");
    let files = files.into_iter().map(|(p, i)| (p, rank(i))).collect();
    let mut sorted: Vec<Option<Lang>> = langs.into_iter().map(Some).collect();
    let langs = order
        .iter()
        .map(|&i| sorted[i].take().expect("once"))
        .collect();
    Ok((langs, files, over()))
}

fn crate_ids(providers: &[Box<dyn LanguageProvider>], language: &str) -> Vec<String> {
    providers
        .iter()
        .filter(|p| p.language() == language)
        .flat_map(|p| languages::vscode_languages(p.crate_name()))
        .map(String::from)
        .collect()
}

/// Every tool whose config is here and maps to something; the ones that cannot be read are
/// returned as messages, the JavaScript ones also as such.
fn detect() -> (Vec<Found>, Vec<String>, Vec<JsConfig>) {
    let mut tools = Vec::new();
    let mut problems: Vec<String> = Vec::new();
    let mut js = Vec::new();
    for &tool in Tool::value_variants() {
        match migrate(tool) {
            Ok((out, source)) if !out.is_empty() => {
                let name = tool
                    .to_possible_value()
                    .expect("named")
                    .get_name()
                    .to_string();
                tools.push(Found {
                    tool,
                    name,
                    source,
                    out,
                });
            }
            Ok(_) => {}
            Err(e) if e.downcast_ref::<NotFound>().is_some() => {}
            Err(e) => match e.downcast::<JsConfig>() {
                Ok(config) => {
                    problems.push(config.message.clone());
                    js.push(config);
                }
                Err(e) => {
                    let text = format!("{e:#}");
                    if !problems.contains(&text) {
                        problems.push(text);
                    }
                }
            },
        }
    }
    (tools, problems, js)
}
