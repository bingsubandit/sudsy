//! The flow of `sudsy init` on scripted answers: the questions, their defaults, cancelling and
//! the files the answers lead to. The terminal itself is covered by `prompt` and by hand.

use super::ask::{Flags, ask};
use super::js_config::{self, JsConfig};
use super::out::Out;
use super::plan::{Answers, plan};
use super::prompt::{Cancelled, Lines};
use super::world::{Found, World};
use super::{Tool, providers};
use std::fs;
use std::path::Path;

fn tree(files: &[(&str, &str)]) -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    for (name, text) in files {
        let path = t.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    t
}

/// The answers to `input` and what was printed.
fn run(world: &World, input: &str) -> (anyhow::Result<Answers>, String) {
    let mut p = Lines {
        input: input.as_bytes(),
        out: Vec::new(),
    };
    let a = ask(world, &Flags::default(), &mut p);
    (a, String::from_utf8(p.out).unwrap())
}

fn answers(world: &World, input: &str) -> anyhow::Result<Answers> {
    run(world, input).0
}

fn config(world: &World, a: &Answers, dir: &Path) -> String {
    let p = plan(world, a, dir, &dir.join("sudsy.yaml"), "header").unwrap();
    p.files[0].text.clone()
}

#[test]
fn nothing_found_asks_neither_style_nor_lint_and_every_language_is_set_up() {
    let t = tree(&[("a.py", "x = 1\n"), ("b.json", "{}\n"), ("c.json", "{}\n")]);
    let world = World::load(t.path(), &providers(), false).unwrap();
    // One question only: the agents.
    let (a, said) = run(&world, "\n\n");
    let a = a.unwrap();
    assert!(said.contains("Found: json 2, python 1"), "{said}");
    assert!(!said.contains("Style") && !said.contains("Lint"), "{said}");
    assert!(!a.agents && !a.vscode && !a.ci);
    assert!(a.styles.is_empty() && a.lint_presets.is_empty() && a.tools.is_empty());
    let text = config(&world, &a, t.path());
    assert!(
        text.starts_with("# header\n") && !text.contains("exclude"),
        "{text}"
    );
}

#[test]
fn ending_the_input_at_any_question_cancels() {
    let t = tree(&[("a.py", "x = 1\n"), (".vscode/a.json", "{}\n")]);
    let world = World::load(t.path(), &providers(), false).unwrap();
    // The fixes, the agents, then the VS Code extension.
    for answered in 0..3 {
        let err = answers(&world, &"\n".repeat(answered)).unwrap_err();
        assert!(err.downcast_ref::<Cancelled>().is_some(), "{answered}");
    }
}

#[test]
fn the_agent_question_defaults_to_yes_with_a_claude_folder_and_lists_what_it_writes() {
    let t = tree(&[("a.py", ""), (".claude/settings.json", "{}\n")]);
    let world = World::load(t.path(), &providers(), false).unwrap();
    let (a, said) = run(&world, "\n\n");
    assert!(a.unwrap().agents);
    for file in [
        ".claude/skills, .agents/skills",
        ".mcp.json",
        ".claude/settings.json",
    ] {
        assert!(said.contains(file), "{said}");
    }
    let t = tree(&[("a.py", "")]);
    let world = World::load(t.path(), &providers(), false).unwrap();
    assert!(!answers(&world, "\n\n").unwrap().agents);
    assert!(answers(&world, "\n1\n").unwrap().agents);
}

fn found(tool: Tool, name: &str, width: i64) -> Found {
    let mut out = Out::new("prettier");
    out.opt_free(&["json"], "indent_size", width);
    Found {
        tool,
        name: name.into(),
        source: format!("{name}.json"),
        out,
    }
}

#[test]
fn two_tools_that_set_one_value_differently_are_asked_which_wins() {
    let t = tree(&[]);
    let mut world = World::load(t.path(), &providers(), false).unwrap();
    world.tools = vec![
        found(Tool::Prettier, "prettier", 2),
        found(Tool::Biome, "biome", 4),
    ];
    let first = answers(&world, "\n\n\n\n").unwrap();
    assert!(config(&world, &first, t.path()).contains("indent_size: 2"));
    let second = answers(&world, "\n2\n\n\n").unwrap();
    assert!(second.take_later.contains("json.format.indent_size"));
    assert!(config(&world, &second, t.path()).contains("indent_size: 4"));
}

#[test]
fn a_preset_named_by_the_user_wins_over_the_tools_settings_for_that_language() {
    let t = tree(&[]);
    let mut world = World::load(t.path(), &providers(), false).unwrap();
    world.tools = vec![found(Tool::Prettier, "prettier", 2)];
    let mut a = Answers {
        tools: vec![0],
        ..Answers::default()
    };
    super::ask::apply_presets(&world, &["json/biome".to_string()], &mut a).unwrap();
    let text = config(&world, &a, t.path());
    assert!(text.contains("preset:json/biome") && !text.contains("indent_size: 2"));
    assert!(super::ask::apply_presets(&world, &["json/nope".to_string()], &mut a).is_err());
}

fn tool_out(name: &'static str, style: Option<&str>, langs: &[&str], width: i64) -> Found {
    let mut out = Out::new(name);
    if let Some(style) = style {
        out.extend(style);
    }
    out.opt_free(langs, "line_width", width);
    Found {
        tool: Tool::Prettier,
        name: name.into(),
        source: format!("{name}.json"),
        out,
    }
}

#[test]
fn keeping_the_tools_reports_the_settings_of_a_tool_that_lost_a_language() {
    let t = tree(&[("a.yaml", "a: 1\n"), ("b.json", "{}\n")]);
    let mut world = World::load(t.path(), &providers(), false).unwrap();
    world.tools = vec![
        tool_out("yamllint", Some("yaml/yamllint"), &[], 0),
        tool_out("prettier", None, &["yaml", "json", "css"], 100),
    ];
    let a = answers(&world, &"\n".repeat(8)).unwrap();
    assert_eq!(a.tools, vec![0, 1]);
    assert_eq!(
        a.styles.get("yaml").map(String::as_str),
        Some("yaml/yamllint")
    );
    let p = plan(&world, &a, t.path(), &t.path().join("sudsy.yaml"), "h").unwrap();
    let text = &p.files[0].text;
    assert!(text.contains("preset:yaml/yamllint"), "{text}");
    // The width reaches json; for yaml it is reported, not dropped silently.
    assert!(
        text.contains("json:\n  format:\n    line_width: 100"),
        "{text}"
    );
    assert!(!text.contains("yaml:\n  format"), "{text}");
    let reported: Vec<&String> = p
        .reports
        .iter()
        .flat_map(|(_, r)| &r.not_migrated)
        .collect();
    assert!(
        reported
            .iter()
            .any(|m| m.starts_with("yaml format.line_width of prettier")),
        "{reported:?}"
    );
}

#[test]
fn only_the_languages_found_get_a_section() {
    let t = tree(&[("b.json", "{}\n")]);
    let mut world = World::load(t.path(), &providers(), false).unwrap();
    world.tools = vec![tool_out("prettier", None, &["json", "css", "html"], 100)];
    let a = answers(&world, &"\n".repeat(8)).unwrap();
    let text = config(&world, &a, t.path());
    assert!(
        text.contains("json:") && !text.contains("css:") && !text.contains("html:"),
        "{text}"
    );
}

fn tool_with_lint(width: i64) -> Found {
    tool_out("eslint", Some("js/eslint-recommended"), &["js"], width)
}

#[test]
fn style_and_lint_are_asked_when_a_tool_config_was_found() {
    let t = tree(&[("a.js", "")]);
    let mut world = World::load(t.path(), &providers(), false).unwrap();
    world.tools = vec![tool_with_lint(100)];
    // Enter: keep the tools' settings, Sudsy's default rule set, no agents.
    let (a, said) = run(&world, "\n\n\n\n");
    let a = a.unwrap();
    assert!(
        said.contains("Keep your tools' settings · eslint: js"),
        "{said}"
    );
    assert!(
        said.contains("Sudsy's default set") && said.contains("eslint"),
        "{said}"
    );
    let text = config(&world, &a, t.path());
    assert!(
        text.contains("line_width: 100") && !text.contains("eslint-recommended"),
        "{text}"
    );
    // The rule set of the tool added.
    let a = answers(&world, "\n2\n\n\n").unwrap();
    let text = config(&world, &a, t.path());
    assert!(
        text.contains("line_width: 100") && text.contains("preset:js/eslint-recommended"),
        "{text}"
    );
    // Sudsy's style with the tool's rule set.
    let a = answers(&world, "2\n2\n\n\n").unwrap();
    let text = config(&world, &a, t.path());
    assert!(
        !text.contains("line_width") && text.contains("preset:js/eslint-recommended"),
        "{text}"
    );
    // Sudsy's style and default rules: nothing of the tool.
    let a = answers(&world, "2\n\n\n\n").unwrap();
    assert!(!config(&world, &a, t.path()).contains("eslint"));
}

#[test]
fn a_rule_set_the_kept_style_already_extends_is_not_offered_as_lint() {
    let t = tree(&[("a.yaml", "a: 1\n")]);
    let mut world = World::load(t.path(), &providers(), false).unwrap();
    world.tools = vec![tool_out("yamllint", Some("yaml/yamllint"), &[], 0)];
    // Style, agents: no lint question.
    let (a, said) = run(&world, "\n\n\n");
    assert!(a.is_ok() && !said.contains("Lint"), "{said}");
}

#[cfg(unix)]
mod js {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const ESLINT_JS: &str = include_str!("../../../../tests/fixtures/init-resolved/eslint-js.json");
    const ESLINT_JSON: &str =
        include_str!("../../../../tests/fixtures/init-resolved/eslint-json.json");

    /// `node_modules/.bin/eslint` that leaves `ran` behind and prints the resolved config of the
    /// file it is given: what the real ESLint 9 printed for them, trimmed.
    fn fake_eslint(dir: &Path) {
        let body = format!(
            "#!/bin/sh\ntouch ran\ncase \"$2\" in\n*.json) printf '%s' '{ESLINT_JSON}';;\n*) printf '%s' '{ESLINT_JS}';;\nesac\n"
        );
        let path = dir.join("node_modules/.bin/eslint");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, body).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn world_with_js_config(t: &Path) -> World {
        let mut world = World::load(t, &providers(), false).unwrap();
        let file = "eslint.config.js";
        world.js = vec![JsConfig {
            tool: Tool::Eslint,
            file: file.into(),
            message: format!("{file} is JavaScript"),
        }];
        world.problems = vec![format!("{file} is JavaScript")];
        world
    }

    fn resolve(world: &mut World, dir: &Path, run: bool, yes: bool, input: &str) -> String {
        let mut p = Lines {
            input: input.as_bytes(),
            out: Vec::new(),
        };
        js_config::resolve(world, dir, run, yes, &mut p).unwrap();
        String::from_utf8(p.out).unwrap()
    }

    fn repo() -> tempfile::TempDir {
        tree(&[
            ("src/a.js", "let a = 1;\n"),
            ("data.json", "{}\n"),
            ("eslint.config.js", ""),
        ])
    }

    #[test]
    fn the_installed_tool_runs_only_when_the_user_or_the_flag_says_so() {
        let t = repo();
        fake_eslint(t.path());
        let ran = t.path().join("ran");
        // Declined, and `--yes` without the flag: nothing runs, the message stays.
        let mut world = world_with_js_config(t.path());
        let said = resolve(&mut world, t.path(), false, false, "n\n");
        assert!(said.contains("eslint.config.js is JavaScript: run your eslint to read it?"));
        assert!(!ran.exists() && world.tools.is_empty() && world.problems.len() == 1);
        let mut world = world_with_js_config(t.path());
        resolve(&mut world, t.path(), false, true, "");
        assert!(!ran.exists() && world.tools.is_empty());
        // Accepted: the JS file gives the script rules, the JSON file the jsonc rules.
        let mut world = world_with_js_config(t.path());
        resolve(&mut world, t.path(), false, false, "\n");
        assert!(
            ran.exists() && world.problems.is_empty(),
            "{:?}",
            world.problems
        );
        let a = Answers {
            tools: vec![0],
            lint_tools: vec![0],
            ..Answers::default()
        };
        let text = config(&world, &a, t.path());
        assert!(
            text.contains("no-debugger") && text.contains("sorted-keys"),
            "{text}"
        );
        assert!(world.tools[0].source.contains("resolved by eslint"));
        // The flag answers for scripts.
        fs::remove_file(&ran).unwrap();
        let mut world = world_with_js_config(t.path());
        resolve(&mut world, t.path(), true, true, "");
        assert!(ran.exists() && world.tools.len() == 1);
    }

    #[test]
    fn a_tool_that_is_not_installed_is_not_asked_about_and_keeps_the_message() {
        let t = repo();
        let mut world = world_with_js_config(t.path());
        let said = resolve(&mut world, t.path(), true, false, "");
        assert!(said.is_empty() && world.tools.is_empty() && world.problems.len() == 1);
    }

    #[test]
    fn a_tool_that_fails_is_reported_and_nothing_is_taken_over() {
        let t = repo();
        let path = t.path().join("node_modules/.bin/eslint");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            "#!/bin/sh\necho 'Cannot find module x' >&2\nexit 2\n",
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        let mut world = world_with_js_config(t.path());
        resolve(&mut world, t.path(), true, false, "");
        assert!(world.tools.is_empty());
        let problem = &world.problems[0];
        assert!(
            problem.starts_with("eslint.config.js: eslint failed")
                && problem.contains("Cannot find"),
            "{problem}"
        );
    }
}

#[test]
fn the_fix_question_marks_the_recommendation_with_its_reason_and_defaults_to_it() {
    let t = tree(&[("a.py", "")]);
    let mut world = World::load(t.path(), &providers(), false).unwrap();
    world.new_repo = true;
    let (a, said) = run(&world, "\n\n");
    assert!(a.unwrap().allow_unsafe);
    assert!(
        said.contains("Which fixes does `sudsy fix` apply?")
            && said.contains("Safe fixes only · they never change behaviour")
            && said.contains(
                "Safe and unsafe fixes · recommended for new repos; unsafe fixes can change behaviour, so review the diff"
            )
            && said.contains("Fixes: safe and unsafe (recommended for new repos)"),
        "{said}"
    );
    // An existing one: safe is marked and the default.
    world.new_repo = false;
    let (a, said) = run(&world, "\n\n");
    assert!(!a.unwrap().allow_unsafe);
    assert!(
        said.contains(
            "Safe fixes only · recommended for existing repos; they never change behaviour"
        ) && said.contains(
            "Safe and unsafe fixes · unsafe fixes can change behaviour, so review the diff"
        ) && said.contains("Fixes: safe only (recommended for existing repos)"),
        "{said}"
    );
    // Against the recommendation: the summary says it was the person's choice.
    let (a, said) = run(&world, "2\n\n");
    assert!(a.unwrap().allow_unsafe);
    assert!(
        said.contains(
            "Fixes: safe and unsafe (your choice; safe only is recommended for existing repos)"
        ),
        "{said}"
    );
    // A flag answers it and nothing is asked.
    let mut p = Lines {
        input: "\n".as_bytes(),
        out: Vec::new(),
    };
    let flags = Flags {
        allow_unsafe: Some(false),
        ..Flags::default()
    };
    let a = ask(&world, &flags, &mut p).unwrap();
    assert!(!a.allow_unsafe);
    assert!(!String::from_utf8(p.out).unwrap().contains("Which fixes"));
}

#[test]
fn only_the_unsafe_answer_is_written_with_one_comment() {
    let t = tree(&[("a.py", "")]);
    let world = World::load(t.path(), &providers(), false).unwrap();
    let mut a = Answers::default();
    assert!(!config(&world, &a, t.path()).contains("fix:"));
    a.allow_unsafe = true;
    let text = config(&world, &a, t.path());
    assert!(
        text.ends_with("`--safe` skips them.\nfix: { unsafe: true }\n")
            && text.matches('#').count() == 2,
        "{text}"
    );
}
