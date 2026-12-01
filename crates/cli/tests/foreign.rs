//! Files of another dialect or a template language are left untouched: exit 0, one summary line
//! per kind, a `skipped` entry in the JSON report.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn sudsy(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sudsy"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

/// (file, text, summary line)
const CASES: &[(&str, &str, &str)] = &[
    (
        "a.js",
        "// @flow\nfunction f(x: number): number { return x }\n",
        "1 Flow file skipped (Flow is not supported)",
    ),
    (
        "a.sh",
        "#!/bin/zsh\necho ${(k)parameters[@]}\n",
        "1 zsh file skipped (zsh is not supported)",
    ),
    (
        "a.html",
        "<a href=\"{% url \"x\" %}\">y</a>\n",
        "1 template file skipped (template syntax is not supported)",
    ),
    (
        "a.sql",
        "select cast({{ column_name }} / 100 as numeric(16,2)) from t\n",
        "1 template file skipped (template syntax is not supported)",
    ),
    (
        "a.py",
        "print \"x\"\n",
        "1 Python 2 file skipped (Python 2 is not supported)",
    ),
    (
        "Makefile",
        "!message a\n!message\n",
        "1 NMake file skipped (NMake is not supported)",
    ),
    (
        "a.cfg",
        "notifications_enabled\t\t0\n",
        "1 non-INI file skipped (the file is not INI)",
    ),
];

#[test]
fn every_command_skips_foreign_files_with_exit_0() {
    for (name, text, line) in CASES {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join(name), text).unwrap();
        for args in [
            vec!["format", "--check"],
            vec!["format"],
            vec!["lint"],
            vec!["check"],
            vec!["fix"],
        ] {
            let out = sudsy(t.path(), &args);
            let err = String::from_utf8_lossy(&out.stderr);
            assert_eq!(out.status.code(), Some(0), "{name} {args:?}: {err}");
            assert!(err.contains(line), "{name} {args:?}: {err}");
        }
        assert_eq!(&fs::read_to_string(t.path().join(name)).unwrap(), text);
    }
}

#[test]
fn json_report_lists_the_skipped_file_with_its_reason() {
    let t = tempfile::tempdir().unwrap();
    fs::write(t.path().join("a.js"), CASES[0].1).unwrap();
    let out = sudsy(t.path(), &["lint", "--format", "json"]);
    assert_eq!(out.status.code(), Some(0));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        json["skipped"][0],
        serde_json::json!({ "path": "a.js", "kind": "Flow", "reason": "Flow is not supported" })
    );
}

#[test]
fn a_marked_file_that_parses_stays_in_the_run() {
    let t = tempfile::tempdir().unwrap();
    fs::write(t.path().join("a.js"), "// @flow\nconst  a = 1\n").unwrap();
    let out = sudsy(t.path(), &["format"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("skipped"));
}

#[test]
fn maven_option_files_are_not_xml() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir(t.path().join(".mvn")).unwrap();
    fs::write(t.path().join(".mvn/maven.config"), "-Dx=1\n").unwrap();
    let out = sudsy(t.path(), &["lint"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
}
