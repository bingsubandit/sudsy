//! The one place that turns the answers of `sudsy init` (from questions or flags) into files.

use super::out::{Conflict, Out, Report};
use super::world::World;
use super::{editor, hooks, mcp, skill};
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Default, Debug)]
pub struct Answers {
    /// The style preset of a language; no entry: Sudsy's defaults.
    pub styles: BTreeMap<String, String>,
    /// Presets that only set rule levels.
    pub lint_presets: Vec<String>,
    /// Indexes into `World::tools` whose style settings are taken over.
    pub tools: Vec<usize>,
    /// Indexes into `World::tools` whose lint levels and rule sets are taken over.
    pub lint_tools: Vec<usize>,
    /// Paths of conflicts settled for the later tool.
    pub take_later: BTreeSet<String>,
    /// The agent files: skill, MCP server and Claude Code hooks.
    pub agents: bool,
    pub vscode: bool,
    pub format_on_save: bool,
    pub ci: bool,
    /// Languages turned on in the config (`languages: { rust: on }`), also those off by default.
    pub enable: Vec<String>,
    /// `sudsy fix` applies the unsafe fixes too (`fix: { unsafe: true }`).
    pub allow_unsafe: bool,
}

/// `text` with the `fix:` setting at its end when the answer is not the default.
pub fn with_fix(mut text: String, allow_unsafe: bool) -> String {
    if allow_unsafe {
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(
            "# `sudsy fix` also applies unsafe fixes (they can change behaviour: review the diff); `--safe` skips them.\nfix: { unsafe: true }\n",
        );
    }
    text
}

/// `languages: { a: on, b: on }` for the config, empty for no language.
fn languages_line(enable: &[String]) -> String {
    if enable.is_empty() {
        return String::new();
    }
    let items: Vec<String> = enable.iter().map(|l| format!("{l}: on")).collect();
    format!("languages: {{ {} }}\n", items.join(", "))
}

/// `text` with the `languages:` line of `enable` at its end.
pub fn with_languages(mut text: String, enable: &[String]) -> String {
    if !enable.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text + &languages_line(enable)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Create,
    /// An existing file whose content changes; `sudsy.yaml` with `--force` is one.
    Update,
}

pub struct File {
    pub path: PathBuf,
    pub text: String,
    pub action: Action,
    /// What the file is for, for the summary.
    pub note: String,
}

#[derive(Default)]
pub struct Plan {
    pub files: Vec<File>,
    /// Migration reports, by tool.
    pub reports: Vec<(String, Report)>,
    /// Said before the files are written: what was left out and why.
    pub notes: Vec<String>,
}

/// The config tree the answers describe, and the conflicts between the tools it merges.
pub fn config(world: &World, a: &Answers) -> (Out, Vec<Conflict>, Vec<usize>, Vec<String>) {
    let mut out = Out::new("");
    for preset in a.styles.values().chain(&a.lint_presets) {
        out.extend(preset);
    }
    let mut conflicts = Vec::new();
    let mut used = Vec::new();
    let mut dropped = Vec::new();
    let order: Vec<usize> = a
        .tools
        .iter()
        .chain(a.lint_tools.iter().filter(|i| !a.tools.contains(i)))
        .copied()
        .collect();
    for i in order {
        let found = &world.tools[i];
        let mut tool = found.out.clone();
        let preset = |p: &str| world.preset(p);
        if !a.lint_tools.contains(&i) {
            tool.strip("lint", |p| preset(p).is_some_and(|i| !i.style));
        }
        let covered = world.covered(&found.out);
        if !a.tools.contains(&i) {
            tool.strip("format", |p| preset(p).is_some_and(|i| i.style && !i.rules));
        } else {
            // What was left out on purpose (the lint of a tool the user took no rules from) is not
            // reported as lost.
            let wanted = tool.clone();
            // Where the user picked another style the tool's settings for that language stay out.
            tool.restrict(|l| {
                covered.iter().any(|c| c == l)
                    && a.styles.get(l).map(String::as_str) == world.own_style(&found.out, l)
            });
            for lang in &covered {
                if tool.languages().contains(lang) {
                    continue;
                }
                let style = a
                    .styles
                    .get(lang)
                    .map_or("Sudsy's defaults", String::as_str);
                let settings = wanted.settings_of(lang);
                if !settings.is_empty() {
                    dropped.push(format!(
                        "{lang} {} of {}: {lang} follows {style}",
                        settings.join(" and "),
                        found.name
                    ));
                }
            }
        }
        if !tool.is_empty() {
            used.push(i);
            conflicts.extend(out.merge(tool, &|path| a.take_later.contains(path)));
        }
    }
    (out, conflicts, used, dropped)
}

pub fn plan(
    world: &World,
    a: &Answers,
    dir: &Path,
    sudsy_path: &Path,
    header: &str,
) -> Result<Plan> {
    let mut plan = Plan::default();
    let (out, _, used, dropped) = config(world, a);
    let known: Vec<(&str, &'static str)> = world
        .presets
        .iter()
        .map(|p| (p.name.as_str(), p.text))
        .collect();
    let (text, mut report) = out.render(header, &known);
    let text = with_fix(with_languages(text, &a.enable), a.allow_unsafe);
    report.not_migrated.extend(dropped);
    let sources: Vec<&str> = used
        .iter()
        .map(|&i| world.tools[i].source.as_str())
        .collect();
    plan.reports.push((sources.join(", "), report));
    plan.files.push(File {
        path: sudsy_path.to_path_buf(),
        text,
        action: if sudsy_path.exists() {
            Action::Update
        } else {
            Action::Create
        },
        note: "the config".into(),
    });
    if a.agents {
        hooks::add(dir, &mut plan);
        mcp::add(dir, &mut plan);
        skill::add(dir, &mut plan);
    }
    if a.vscode {
        let ids: Vec<&str> = world
            .langs
            .iter()
            .flat_map(|l| &l.vscode)
            .map(String::as_str)
            .collect();
        editor::add(dir, &ids, a.format_on_save, &mut plan);
    }
    if a.ci {
        editor::ci(dir, &mut plan);
    }
    Ok(plan)
}
