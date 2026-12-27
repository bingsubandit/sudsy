//! The command defaults of `sudsy.yaml` (`fix.unsafe`, `output`), the flags that beat them, who
//! follows them, and the `fix` question of `sudsy init`.

use super::lint::{CONFIG, err, out, project, read, sudsy, write};
use super::new::git;
use std::path::Path;

const SAFE_ONLY_B: &str = "---\nz: yes\na: 1\n";
const UNSAFE_B: &str = "---\na: 1\nz: \"yes\"\n";

fn with_setting(unsafe_: &str) -> tempfile::TempDir {
    let t = project();
    write(
        t.path(),
        "sudsy.yaml",
        &format!("fix: {{ unsafe: {unsafe_} }}\n{CONFIG}"),
    );
    t
}

#[test]
fn the_setting_makes_fix_apply_unsafe_fixes_and_says_how_many() {
    let t = with_setting("true");
    let o = sudsy(t.path(), &["fix"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(read(t.path(), "b.yaml"), UNSAFE_B);
    let said = err(&o);
    assert!(
        said.contains("file(s) changed, ") && said.contains("unsafe fix(es) applied"),
        "{said}"
    );
    assert!(!said.contains(", 0 unsafe"), "{said}");
}

#[test]
fn the_setting_off_or_missing_keeps_fix_safe() {
    for t in [with_setting("false"), project()] {
        let o = sudsy(t.path(), &["fix"]);
        assert_eq!(read(t.path(), "b.yaml"), SAFE_ONLY_B, "{}", err(&o));
        assert!(!err(&o).contains("unsafe fix"), "{}", err(&o));
    }
}

#[test]
fn a_flag_beats_the_setting_in_both_directions() {
    let t = with_setting("true");
    let o = sudsy(t.path(), &["fix", "--safe"]);
    assert_eq!(read(t.path(), "b.yaml"), SAFE_ONLY_B, "{}", err(&o));
    assert!(!err(&o).contains("unsafe fix"), "{}", err(&o));
    let t = with_setting("false");
    let o = sudsy(t.path(), &["fix", "--unsafe"]);
    assert_eq!(read(t.path(), "b.yaml"), UNSAFE_B, "{}", err(&o));
    // The flag, not the setting: nothing to explain.
    assert!(!err(&o).contains("unsafe fix"), "{}", err(&o));
}

#[test]
fn safe_conflicts_with_unsafe_and_apply_and_apply_ignores_the_setting() {
    let t = with_setting("true");
    for args in [
        ["fix", "--safe", "--unsafe"].as_slice(),
        ["fix", "--safe", "--apply", "abcdef"].as_slice(),
    ] {
        let o = sudsy(t.path(), args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(err(&o).contains("cannot be used with"), "{}", err(&o));
    }
    // An id that exists nowhere: nothing else is applied, and no unsafe note.
    let o = sudsy(t.path(), &["fix", "--apply", "abcdef"]);
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert_eq!(read(t.path(), "b.yaml"), "---\nz: yes\na: 1\n");
    assert!(!err(&o).contains("unsafe fix(es)"), "{}", err(&o));
}

#[test]
fn config_print_names_where_the_defaults_come_from() {
    let t = with_setting("true");
    write(
        t.path(),
        "sudsy.yaml",
        &format!("output: concise\nfix: {{ unsafe: true }}\n{CONFIG}"),
    );
    let o = sudsy(t.path(), &["config", "print"]);
    let text = out(&o);
    assert!(text.contains("fix.unsafe: true (sudsy.yaml:2:"), "{text}");
    assert!(text.contains("output: concise (sudsy.yaml:1:"), "{text}");
    let o = sudsy(project().path(), &["config", "print"]);
    let text = out(&o);
    assert!(
        text.contains("fix.unsafe: false (default)") && text.contains("output: human (default)"),
        "{text}"
    );
}

#[test]
fn output_is_the_default_format_and_the_flag_wins() {
    let t = project();
    write(t.path(), "sudsy.yaml", &format!("output: json\n{CONFIG}"));
    for command in ["lint", "check", "fix"] {
        let o = sudsy(t.path(), &[command, "a.json"]);
        assert!(out(&o).starts_with(['{', '[']), "{command}: {}", out(&o));
    }
    let o = sudsy(t.path(), &["lint", "--format", "concise", "a.json"]);
    assert!(out(&o).starts_with("a.json:"), "{}", out(&o));
}

#[test]
fn unknown_keys_and_overrides_are_refused() {
    let t = project();
    for (text, wanted) in [
        ("fix: { unsfe: true }\n", "unsfe"),
        ("output: loud\n", "loud"),
        (
            "overrides:\n  - files: [\"a/**\"]\n    fix: { unsafe: true }\n",
            "cannot be set in `overrides`",
        ),
    ] {
        write(t.path(), "sudsy.yaml", text);
        let o = sudsy(t.path(), &["lint"]);
        assert_eq!(o.status.code(), Some(2), "{text}");
        assert!(err(&o).contains(wanted), "{text}: {}", err(&o));
    }
}

#[test]
fn the_schema_knows_both_settings() {
    let schema = include_str!("../../../schemas/sudsy.schema.json");
    let schema: serde_json::Value = serde_json::from_str(schema).unwrap();
    let props = &schema["properties"];
    assert_eq!(props["fix"]["properties"]["unsafe"]["default"], false);
    assert_eq!(props["output"]["enum"][4], "github");
    assert_eq!(props["fix"]["additionalProperties"], false);
}

#[test]
fn the_stop_hook_stays_safe_with_the_setting_on() {
    let t = project();
    write(
        t.path(),
        "sudsy.yaml",
        "fix: { unsafe: true }\nlint:\n  rules:\n    ambiguous-booleans: error\n",
    );
    write(t.path(), "a.yaml", "- 1\n");
    git(t.path(), &["init", "-q"]);
    git(t.path(), &["add", "-A"]);
    git(t.path(), &["commit", "-qm", "base"]);
    write(t.path(), "a.yaml", "- yes\n-    1\n");
    let cwd = t.path().display().to_string().replace('\\', "/");
    let input = format!(
        r#"{{"session_id": "s", "cwd": "{cwd}", "hook_event_name": "Stop", "stop_hook_active": false}}"#
    );
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_sudsy"))
        .args(["hook", "stop"])
        .current_dir(t.path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), input.as_bytes()).unwrap();
    let o = child.wait_with_output().unwrap();
    // Formatted (safe), but `yes` is not quoted: that fix is unsafe.
    assert_eq!(read(t.path(), "a.yaml"), "- yes\n- 1\n", "{}", err(&o));
    assert!(err(&o).contains("error[ambiguous-booleans]"), "{}", err(&o));
}

// ---------------------------------------------------------------- sudsy init

fn commits(dir: &Path, n: usize) {
    git(dir, &["init", "-q"]);
    for i in 0..n {
        git(
            dir,
            &["commit", "-q", "--allow-empty", "-m", &format!("c{i}")],
        );
    }
}

/// `sudsy init` in `dir`, which no repository above it may claim.
fn init(dir: &Path, args: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_sudsy"))
        .arg("init")
        .args(args)
        .current_dir(dir)
        .env("GIT_CEILING_DIRECTORIES", dir.parent().unwrap())
        .output()
        .unwrap()
}

fn init_yes(dir: &Path) -> (String, String) {
    write(dir, "a.json", "{}\n");
    let o = init(dir, &["--yes"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    (err(&o), read(dir, "sudsy.yaml"))
}

#[test]
fn init_yes_recommends_unsafe_for_a_new_repository_and_says_why() {
    // No git repository, no commits, and 19 commits are new.
    let none = tempfile::tempdir().unwrap();
    let empty = tempfile::tempdir().unwrap();
    commits(empty.path(), 0);
    let nineteen = tempfile::tempdir().unwrap();
    commits(nineteen.path(), 19);
    for dir in [none.path(), empty.path(), nineteen.path()] {
        let (said, yaml) = init_yes(dir);
        assert!(
            said.contains("Fixes: safe and unsafe (recommended for new repos)"),
            "{said}"
        );
        assert!(yaml.contains("fix: { unsafe: true }"), "{yaml}");
        assert!(
            yaml.contains("# `sudsy fix` also applies unsafe fixes"),
            "{yaml}"
        );
    }
}

#[test]
fn init_yes_recommends_safe_for_an_existing_or_shallow_repository() {
    let twenty = tempfile::tempdir().unwrap();
    commits(twenty.path(), 20);
    let shallow = tempfile::tempdir().unwrap();
    let source = tempfile::tempdir().unwrap();
    commits(source.path(), 2);
    let url = format!("file://{}", source.path().display());
    git(shallow.path(), &["clone", "-q", "--depth", "1", &url, "."]);
    for dir in [twenty.path(), shallow.path()] {
        let (said, yaml) = init_yes(dir);
        assert!(
            said.contains("Fixes: safe only (recommended for existing repos)"),
            "{said}"
        );
        assert!(!yaml.contains("fix:"), "{yaml}");
    }
}

#[test]
fn init_flag_and_no_terminal_default() {
    let t = tempfile::tempdir().unwrap();
    // No terminal, no flag: the safe default, nothing written for it.
    assert!(init(t.path(), &[]).status.success());
    assert!(!read(t.path(), "sudsy.yaml").contains("fix:"));
    std::fs::remove_file(t.path().join("sudsy.yaml")).unwrap();
    // The flag answers the question, also without a terminal and against the recommendation.
    assert!(init(t.path(), &["--fix", "unsafe"]).status.success());
    assert!(read(t.path(), "sudsy.yaml").contains("fix: { unsafe: true }"));
    let o = sudsy(t.path(), &["config", "print"]);
    assert!(out(&o).contains("fix.unsafe: true"), "{}", out(&o));
    let existing = tempfile::tempdir().unwrap();
    commits(existing.path(), 20);
    write(existing.path(), "a.json", "{}\n");
    let o = init(existing.path(), &["--yes", "--fix", "unsafe"]);
    assert!(
        err(&o).contains("Fixes: safe and unsafe (--fix)"),
        "{}",
        err(&o)
    );
    assert!(read(existing.path(), "sudsy.yaml").contains("unsafe: true"));
}

#[test]
fn init_leaves_an_existing_config_alone() {
    let t = project();
    let before = read(t.path(), "sudsy.yaml");
    let o = sudsy(t.path(), &["init", "--yes", "--fix", "unsafe"]);
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert_eq!(read(t.path(), "sudsy.yaml"), before);
}
