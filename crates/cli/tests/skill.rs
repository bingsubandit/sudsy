//! The Claude Code skill `init --agents` writes (`.claude/skills/sudsy/SKILL.md`): written once,
//! and its config, rule and plugin snippets run against the built CLI, so the text cannot drift.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const SKILL: &str = ".claude/skills/sudsy/SKILL.md";

fn sudsy(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sudsy"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

/// A directory where `init --agents` ran, and the skill it wrote.
fn with_skill() -> (tempfile::TempDir, String) {
    let t = tempfile::tempdir().unwrap();
    assert!(sudsy(t.path(), &["init", "--agents"]).status.success());
    let skill = fs::read_to_string(t.path().join(SKILL)).unwrap();
    (t, skill)
}

#[test]
fn agents_writes_the_skill_once_and_keeps_an_existing_one() {
    let (t, skill) = with_skill();
    let dir = t.path();
    assert!(
        skill.starts_with("---\nname: sudsy\ndescription: ") && skill.contains("\n---\n"),
        "{skill}"
    );
    // The skill listing cuts the description at 1,536 characters.
    assert!(skill.lines().nth(2).unwrap().len() < 1000);
    // Again: unchanged, and the formatter leaves the file as it is.
    assert!(sudsy(dir, &["init", "--agents"]).status.success());
    assert_eq!(fs::read_to_string(dir.join(SKILL)).unwrap(), skill);
    let checked = sudsy(dir, &["format", "--check", SKILL]);
    assert_eq!(checked.status.code(), Some(0), "{}", text(&checked.stdout));
    // A file that is there is the project's.
    fs::write(dir.join(SKILL), "mine\n").unwrap();
    assert!(sudsy(dir, &["init", "--agents"]).status.success());
    assert_eq!(fs::read_to_string(dir.join(SKILL)).unwrap(), "mine\n");
    // The interactive flow (here its defaults) writes it too, and not without the flag.
    let t = tempfile::tempdir().unwrap();
    let out = sudsy(t.path(), &["init", "--yes", "--agents"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(t.path().join(SKILL).exists());
    let t = tempfile::tempdir().unwrap();
    assert!(sudsy(t.path(), &["init", "--yes"]).status.success());
    assert!(!t.path().join(".claude").exists());
}

#[test]
fn one_file_per_project_folder_and_tool_folders_only_for_tools_in_use() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path();
    fs::create_dir(dir.join(".kiro")).unwrap();
    let out = sudsy(dir, &["init", "--agents"]);
    assert!(out.status.success());
    let skill = fs::read_to_string(dir.join(SKILL)).unwrap();
    // The shared folder holds the same file, once; a detected tool has its own folder.
    assert_eq!(
        fs::read_to_string(dir.join(".agents/skills/sudsy/SKILL.md")).unwrap(),
        skill
    );
    assert_eq!(
        fs::read_to_string(dir.join(".kiro/skills/sudsy/SKILL.md")).unwrap(),
        skill
    );
    // No Cline marker: no Cline folder, and the summary names what was written.
    assert!(!dir.join(".cline").exists());
    let said = text(&out.stdout) + &text(&out.stderr);
    assert!(said.contains(".agents/skills/sudsy/SKILL.md"), "{said}");
    // An edited file in a tool folder is kept.
    fs::write(dir.join(".kiro/skills/sudsy/SKILL.md"), "mine\n").unwrap();
    assert!(sudsy(dir, &["init", "--agents"]).status.success());
    assert_eq!(
        fs::read_to_string(dir.join(".kiro/skills/sudsy/SKILL.md")).unwrap(),
        "mine\n"
    );
    // The `.clinerules` marker writes the Cline folder.
    fs::write(dir.join(".clinerules"), "").unwrap();
    assert!(sudsy(dir, &["init", "--agents"]).status.success());
    assert!(dir.join(".cline/skills/sudsy/SKILL.md").exists());
}

/// The fenced blocks of `skill` whose info string is `yaml <name>`: (name, text).
fn blocks(skill: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut open: Option<(String, String)> = None;
    for line in skill.lines() {
        match (&mut open, line.strip_prefix("```")) {
            (None, Some(info)) => {
                open = info
                    .strip_prefix("yaml ")
                    .map(|name| (name.to_string(), String::new()));
            }
            (Some(_), Some(_)) => found.extend(open.take()),
            (Some((_, body)), None) => {
                body.push_str(line);
                body.push('\n');
            }
            (None, None) => {}
        }
    }
    found
}

#[test]
fn the_config_and_pattern_rule_snippets_work() {
    let (t, skill) = with_skill();
    let dir = t.path();
    let found = blocks(&skill);
    let names: Vec<&str> = found.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["sudsy.yaml", "rules/no-print.yaml", "wasm"]);
    for (path, body) in &found[..2] {
        fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
        fs::write(dir.join(path), body).unwrap();
    }
    fs::create_dir(dir.join("tests")).unwrap();
    let code = "def f(x):\n    print(x)\n    breakpoint()\n";
    fs::write(dir.join("a.py"), code).unwrap();
    fs::write(dir.join("tests/a.py"), code).unwrap();
    let run = |args: &[&str], code: i32| {
        let out = sudsy(dir, args);
        assert_eq!(
            out.status.code(),
            Some(code),
            "{args:?}: {}",
            text(&out.stderr)
        );
        text(&out.stdout)
    };
    // The config loads; `rules` explains the pattern rule; the rule reports with an unsafe fix
    // id; the options and the per-path override apply (`no-debugger` is off under `tests/`).
    run(&["config", "print"], 0);
    assert!(run(&["rules", "team/no-print"], 0).contains("fix:           unsafe"));
    let report = run(&["lint", "a.py", "tests/a.py"], 1);
    assert!(
        report.contains("a.py:2:5: warning[team/no-print]"),
        "{report}"
    );
    assert!(report.contains("[unsafe fix "), "{report}");
    assert!(report.contains("a.py:3:5: error[no-debugger]"), "{report}");
    assert!(!report.contains("tests/a.py:3:"), "{report}");
    let id = report
        .lines()
        .find_map(|l| l.split("[unsafe fix ").nth(1)?.split(']').next())
        .unwrap();
    run(&["fix", "--apply", id, "a.py"], 1);
    assert!(
        fs::read_to_string(dir.join("a.py"))
            .unwrap()
            .contains("logging.info(x)")
    );
    // Every suppression comment of the skill silences the rule.
    let cases = [
        "# sudsy-disable-next-line team/no-print\nprint(1)\n",
        "print(1)  # sudsy-disable-line team/no-print\n",
        "# sudsy-disable team/no-print\nprint(1)\n# sudsy-enable team/no-print\n",
        "# sudsy-disable-file team/no-print\nprint(1)\n",
    ];
    for case in cases {
        let comment = case.lines().find(|l| l.contains("sudsy-")).unwrap();
        let comment = comment.trim_start_matches("print(1)  ");
        assert!(skill.contains(comment), "{comment}");
        fs::write(dir.join("s.py"), case).unwrap();
        let report = run(&["lint", "--rule", "team/no-print", "s.py"], 0);
        assert!(!report.contains("warning["), "{case}: {report}");
    }
    fs::write(dir.join("s.py"), "print(1)\n").unwrap();
    assert!(run(&["lint", "--rule", "team/no-print", "s.py"], 0).contains("warning["));
}

#[test]
fn the_plugin_snippet_registers_a_wasm_rule_with_level_and_options() {
    let (t, skill) = with_skill();
    let dir = t.path();
    let (_, body) = blocks(&skill).pop().unwrap();
    // The sample plugin has the rule the snippet names (`no-debug-flag`, option `key`) under its
    // own plugin name.
    let config = body
        .replace("plugins/team.wasm", "sample.wasm")
        .replace("team/", "sample/");
    fs::write(dir.join("sudsy.yaml"), config).unwrap();
    fs::copy(
        provider_api::testing::sample_plugin(),
        dir.join("sample.wasm"),
    )
    .unwrap();
    fs::write(dir.join("a.json"), "{\"debug\": true}\n").unwrap();
    let out = sudsy(dir, &["lint", "a.json"]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stderr));
    assert!(text(&out.stdout).contains("error[sample/no-debug-flag]"));
}

#[test]
fn the_links_name_this_version_and_point_at_files_that_exist() {
    let (_, skill) = with_skill();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tag = format!("v{}", env!("CARGO_PKG_VERSION"));
    assert!(!skill.contains("@VERSION@"));
    let mut paths = Vec::new();
    for part in skill.split("https://github.com/bingsubandit/sudsy").skip(1) {
        if let Some(rest) = part
            .strip_prefix("/blob/")
            .or_else(|| part.strip_prefix("/tree/"))
        {
            let path = rest.strip_prefix(&format!("{tag}/")).expect(rest);
            paths.push(path.split(')').next().unwrap().to_string());
        } else {
            // The git dependency.
            assert!(part.starts_with(&format!("\", tag = \"{tag}\"")), "{part}");
        }
    }
    assert_eq!(paths.len(), 4, "{paths:?}");
    for path in paths {
        assert!(root.join(&path).exists(), "{path} moved: fix the skill");
    }
}
