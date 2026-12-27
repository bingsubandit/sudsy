//! The questions of `sudsy init`. Each has a default taken from the repository and is skipped
//! when a flag already answers it; the answers are the struct of [`plan`](super::plan).

use super::Tool;
use super::plan::{Answers, config};
use super::prompt::{Item, Prompter};
use super::world::World;
use anyhow::{Result, bail};
use std::collections::BTreeMap;

/// What the command line already answers.
#[derive(Default)]
pub struct Flags {
    pub presets: Vec<String>,
    pub from: Vec<Tool>,
    pub agents: bool,
    pub vscode: bool,
    pub ci: bool,
    /// `--enable`: languages to turn on, also those off by default.
    pub enable: Vec<String>,
    /// `--fix`: whether `sudsy fix` applies unsafe fixes.
    pub allow_unsafe: Option<bool>,
}

pub fn ask(world: &World, flags: &Flags, p: &mut dyn Prompter) -> Result<Answers> {
    let mut a = Answers::default();
    found(world, p);
    enable(world, flags, p, &mut a)?;
    style(world, flags, p, &mut a)?;
    lint(world, flags, p, &mut a)?;
    fixes(world, flags, p, &mut a)?;
    agents(world, flags, p, &mut a)?;
    editor(world, flags, p, &mut a)?;
    Ok(a)
}

/// What the scan found; every language found is set up.
fn found(world: &World, p: &mut dyn Prompter) {
    if world.langs.is_empty() {
        p.say("No files of a known language here; the config starts with Sudsy's defaults.");
        return;
    }
    let list: Vec<String> = world
        .langs
        .iter()
        .map(|l| format!("{} {}", l.name, l.files))
        .collect();
    p.say(&format!("Found: {}", list.join(", ")));
    let off: Vec<&str> = (world.langs.iter())
        .filter(|l| l.off)
        .map(|l| l.name.as_str())
        .collect();
    if !off.is_empty() {
        p.say(&format!(
            "Off by default until released: {}; `languages: {{ {} }}` in sudsy.yaml turns them on.",
            off.join(", "),
            off.iter()
                .map(|l| format!("{l}: on"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if world.capped {
        p.say("The scan stopped early; the counts are partial.");
    }
}

/// The languages off by default that were found: each is asked about (default No; `--yes` keeps
/// them off); `--enable` names them up front.
fn enable(world: &World, flags: &Flags, p: &mut dyn Prompter, a: &mut Answers) -> Result<()> {
    a.enable = flags.enable.clone();
    for lang in world.langs.iter().filter(|l| l.off) {
        if a.enable.contains(&lang.name) {
            continue;
        }
        if p.confirm(
            &format!("Turn on {} ({} files)?", lang.name, lang.files),
            false,
        )? {
            a.enable.push(lang.name.clone());
        }
    }
    Ok(())
}

/// The style preset a detected tool's config maps to for `language`.
fn tool_style(world: &World, language: &str) -> Option<String> {
    world
        .tools
        .iter()
        .find_map(|t| world.own_style(&t.out, language))
        .map(String::from)
}

/// The styles the detected tools' own presets stand for, where no preset was named: their
/// settings are kept as they are.
pub fn keep_tool_styles(world: &World, a: &mut Answers) {
    for lang in world.tools.iter().flat_map(|t| t.out.languages()) {
        if let Some(style) = tool_style(world, &lang) {
            a.styles.entry(lang).or_insert(style);
        }
    }
}

/// Presets named by the user: a style replaces the language's, a rule-only one is added.
pub fn apply_presets(world: &World, names: &[String], a: &mut Answers) -> Result<()> {
    for name in names {
        let Some(info) = world.preset(name) else {
            let known: Vec<&str> = world.presets.iter().map(|p| p.name.as_str()).collect();
            bail!(
                "unknown preset `{name}`; known presets: {}",
                known.join(", ")
            );
        };
        if info.style {
            a.styles
                .insert(super::out::language_of(name).into(), name.clone());
        } else {
            a.lint_presets.push(name.clone());
        }
    }
    Ok(())
}

/// With another tool's config found: keep its settings or take Sudsy's defaults. Without one
/// there is nothing to ask; the config holds Sudsy's defaults.
fn style(world: &World, flags: &Flags, p: &mut dyn Prompter, a: &mut Answers) -> Result<()> {
    for problem in &world.problems {
        p.say(&format!("Cannot migrate: {problem}"));
    }
    if !flags.presets.is_empty() || !flags.from.is_empty() {
        apply_presets(world, &flags.presets, a)?;
        keep_tool_styles(world, a);
        a.tools = flags
            .from
            .iter()
            .filter_map(|t| world.tools.iter().position(|f| f.tool == *t))
            .collect();
        a.lint_tools = a.tools.clone();
        return settle(world, p, a);
    }
    let usable: Vec<usize> = (0..world.tools.len())
        .filter(|&i| !world.covered(&world.tools[i].out).is_empty())
        .collect();
    if usable.is_empty() {
        return Ok(());
    }
    let hint: Vec<String> = usable
        .iter()
        .map(|&i| {
            let t = &world.tools[i];
            format!("{}: {}", t.name, world.covered(&t.out).join(", "))
        })
        .collect();
    let items = [
        Item::new("Keep your tools' settings", hint.join("; ")),
        Item::new("Sudsy's defaults", "no preset"),
    ];
    if p.select("Style", &items, 0)? == 0 {
        keep(world, &usable, p, a)?;
    }
    settle(world, p, a)
}

/// Takes over the tools' settings and their styles; where two tools stand for different styles
/// of one language the user picks (the other tool's settings for it are reported as not migrated).
fn keep(world: &World, usable: &[usize], p: &mut dyn Prompter, a: &mut Answers) -> Result<()> {
    a.tools = usable.to_vec();
    let mut by_lang: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
    for &i in usable {
        let out = &world.tools[i].out;
        for lang in world.covered(out) {
            let style = world.own_style(out, &lang).map(String::from);
            if let Some(style) = style {
                by_lang.entry(lang).or_default().push((i, style));
            }
        }
    }
    for (lang, mut options) in by_lang {
        options.dedup_by(|x, y| x.1 == y.1);
        let at = if options.len() == 1 {
            0
        } else {
            let items: Vec<Item> = options
                .iter()
                .map(|(i, style)| {
                    Item::new(
                        style.split_once('/').map_or(style.as_str(), |(_, s)| s),
                        format!("from {}", world.tools[*i].name),
                    )
                })
                .collect();
            p.select(&format!("Style for {lang}"), &items, 0)?
        };
        a.styles.insert(lang, options.swap_remove(at).1);
    }
    Ok(())
}

/// Two tools that set one value differently: the user decides, nothing is dropped silently.
fn settle(world: &World, p: &mut dyn Prompter, a: &mut Answers) -> Result<()> {
    let (_, conflicts, _, _) = config(world, a);
    for c in conflicts {
        let items = [
            Item::new(&c.kept, "from the first config"),
            Item::new(&c.other, "from the second config"),
        ];
        let at = p.select(&format!("`{}` is set twice", c.path), &items, 0)?;
        if at == 1 {
            a.take_later.insert(c.path);
        }
    }
    Ok(())
}

/// With another tool's config found: Sudsy's default rule set, or the rule sets of the tools
/// (their presets and rule levels). A preset the kept style already extends is not offered again.
fn lint(world: &World, flags: &Flags, p: &mut dyn Prompter, a: &mut Answers) -> Result<()> {
    if !flags.presets.is_empty() || !flags.from.is_empty() {
        return Ok(());
    }
    let extended: Vec<&String> = a.styles.values().collect();
    let rule_preset = |name: &str| {
        !extended.iter().any(|e| *e == name) && world.preset(name).is_some_and(|i| i.rules)
    };
    let having: Vec<usize> = (0..world.tools.len())
        .filter(|&i| world.tools[i].out.has_lint(rule_preset))
        .collect();
    if having.is_empty() {
        return Ok(());
    }
    let names: Vec<&str> = having
        .iter()
        .map(|&i| world.tools[i].name.as_str())
        .collect();
    let items = [
        Item::new("Sudsy's default set", "what Sudsy reports without a preset"),
        Item::new("Add the rule sets of your tools", names.join(", ")),
    ];
    if p.select("Lint", &items, 0)? == 1 {
        a.lint_tools = having;
    }
    Ok(())
}

/// Which fixes `sudsy fix` applies. The recommendation depends on the repository: unsafe for a
/// new one, safe for an existing one; it is the default choice and `--yes` takes it.
fn fixes(world: &World, flags: &Flags, p: &mut dyn Prompter, a: &mut Answers) -> Result<()> {
    let (recommended, reason) = recommendation(world.new_repo);
    let at = match flags.allow_unsafe {
        Some(allow) => usize::from(allow),
        None => {
            let mark = |own: usize, text: &str| {
                if own == usize::from(recommended) {
                    format!("recommended {reason}; {text}")
                } else {
                    text.to_string()
                }
            };
            let items = [
                Item::new("Safe fixes only", mark(0, "they never change behaviour")),
                Item::new(
                    "Safe and unsafe fixes",
                    mark(1, "unsafe fixes can change behaviour, so review the diff"),
                ),
            ];
            p.select(
                "Which fixes does `sudsy fix` apply?",
                &items,
                usize::from(recommended),
            )?
        }
    };
    a.allow_unsafe = at == 1;
    let mode = if a.allow_unsafe {
        "safe and unsafe"
    } else {
        "safe only"
    };
    let why = if flags.allow_unsafe.is_some() {
        "--fix".to_string()
    } else if (at == 1) == recommended {
        format!("recommended {reason}")
    } else {
        format!(
            "your choice; {} is recommended {reason}",
            recommendation_name(recommended)
        )
    };
    p.say(&format!("Fixes: {mode} ({why})"));
    Ok(())
}

/// Whether unsafe is recommended, and the reason shown with the mark.
fn recommendation(new_repo: bool) -> (bool, &'static str) {
    if new_repo {
        (true, "for new repos")
    } else {
        (false, "for existing repos")
    }
}

fn recommendation_name(unsafe_: bool) -> &'static str {
    if unsafe_ {
        "safe and unsafe"
    } else {
        "safe only"
    }
}

/// One question; what it writes is in the option.
fn agents(world: &World, flags: &Flags, p: &mut dyn Prompter, a: &mut Answers) -> Result<()> {
    if flags.agents {
        a.agents = true;
        return Ok(());
    }
    let yes = format!(
        "agent skill ({} and the folder of Cline or Kiro when in use), MCP server (.mcp.json), Claude Code hooks (.claude/settings.json)",
        super::skill::always()
    );
    let items = [Item::new("Yes", yes), Item::new("No", "")];
    a.agents = p.select("Set up AI agents?", &items, usize::from(!world.claude_dir))? == 0;
    Ok(())
}

fn editor(world: &World, flags: &Flags, p: &mut dyn Prompter, a: &mut Answers) -> Result<()> {
    if flags.vscode {
        (a.vscode, a.format_on_save) = (true, true);
    } else if world.vscode_dir && p.confirm("Recommend the VS Code extension?", false)? {
        a.vscode = true;
        a.format_on_save = p.confirm("Format on save with Sudsy?", false)?;
    }
    a.ci = flags.ci
        || (world.github
            && p.confirm("Add a GitHub Actions job that runs `sudsy check`?", false)?);
    Ok(())
}
