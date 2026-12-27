//! Languages that are off by default: skipped with one note, turned on and off by `languages:`,
//! and listed by `sudsy init`. PHP stands for a language that is off by default, JSON for one that
//! is on.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const PHP: &str = "<?php\nfunction  f( $a ){return   $a;}\n";
const JSON: &str = "{\"a\":1}";

fn sudsy(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sudsy"))
        .args(args)
        .current_dir(dir)
        .env_remove("SUDSY_ENABLE_ALL_LANGUAGES")
        .env("SUDSY_NOTES", "1")
        .output()
        .unwrap()
}

fn write(dir: &Path, rel: &str, content: &str) {
    let p = dir.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, content).unwrap();
}

fn read(dir: &Path, rel: &str) -> String {
    fs::read_to_string(dir.join(rel)).unwrap()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn project(config: Option<&str>) -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), "a.php", PHP);
    write(t.path(), "b.rs", "fn  main( ){ }\n");
    write(t.path(), "c.json", JSON);
    if let Some(config) = config {
        write(t.path(), "sudsy.yaml", config);
    }
    t
}

#[test]
fn a_language_that_is_off_by_default_is_skipped_with_one_note() {
    let t = project(None);
    let out = sudsy(t.path(), &["format"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(read(t.path(), "a.php"), PHP, "the PHP file is untouched");
    assert_ne!(read(t.path(), "c.json"), JSON, "JSON is formatted");
    let err = stderr(&out);
    assert_eq!(err.matches("note: ").count(), 1, "{err}");
    assert!(
        err.contains("1 php file(s) skipped") && err.contains("languages: { php: on }"),
        "{err}"
    );
}

#[test]
fn rust_is_on_by_default_and_formats_without_lint_findings() {
    let t = tempfile::tempdir().unwrap();
    let src = "fn  main( ){ let x = 1 as u32;   \n  let y: &'static str = \"a\"; }\n";
    write(t.path(), "a.rs", src);
    let no_findings = |command: &str| {
        let out = sudsy(t.path(), &[command]);
        let text = String::from_utf8_lossy(&out.stdout).into_owned() + &stderr(&out);
        assert_eq!(out.status.code(), Some(0), "{command}: {text}");
        assert!(
            text.contains("1 file(s) checked, no findings"),
            "{command}: {text}"
        );
    };
    no_findings("lint");
    let out = sudsy(t.path(), &["format"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_ne!(read(t.path(), "a.rs"), src, "the Rust file is formatted");
    no_findings("lint");
    no_findings("check");
}

#[test]
fn lint_and_check_skip_it_too_and_keep_their_exit_status() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), "a.php", PHP);
    for command in ["lint", "check"] {
        let out = sudsy(t.path(), &[command]);
        assert_eq!(out.status.code(), Some(0), "{command}: {}", stderr(&out));
        assert!(stderr(&out).contains("php"), "{command}: {}", stderr(&out));
    }
}

#[test]
fn a_file_named_on_the_command_line_gets_the_note_too() {
    let t = project(None);
    let out = sudsy(t.path(), &["format", "a.php"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(read(t.path(), "a.php"), PHP);
    assert!(
        stderr(&out).contains("1 php file(s) skipped"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn on_turns_a_language_on() {
    let t = project(Some("languages: { php: on }\n"));
    let out = sudsy(t.path(), &["format"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_ne!(read(t.path(), "a.php"), PHP, "the PHP file is formatted");
    let err = stderr(&out);
    assert!(!err.contains("php"), "no note for php: {err}");
    assert!(!err.contains("skipped"), "{err}");
}

#[test]
fn required_turns_a_language_on_too() {
    let t = project(Some("languages: { php: required }\n"));
    let out = sudsy(t.path(), &["format"]);
    assert_ne!(read(t.path(), "a.php"), PHP, "{}", stderr(&out));
}

#[test]
fn off_turns_a_language_that_is_on_off_without_a_note() {
    let t = project(Some("languages: { json: off, php: off }\n"));
    let out = sudsy(t.path(), &["format"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(read(t.path(), "c.json"), JSON, "JSON is untouched");
    assert_eq!(read(t.path(), "a.php"), PHP);
    assert!(!stderr(&out).contains("note:"), "{}", stderr(&out));
}

#[test]
fn the_file_closest_to_the_user_wins_across_extends() {
    let t = project(Some("extends: [./base.yaml]\nlanguages: { php: off }\n"));
    write(t.path(), "base.yaml", "languages: { php: on }\n");
    sudsy(t.path(), &["format"]);
    assert_eq!(read(t.path(), "a.php"), PHP, "the child's off wins");
    write(t.path(), "sudsy.yaml", "extends: [./base.yaml]\n");
    sudsy(t.path(), &["format"]);
    assert_ne!(read(t.path(), "a.php"), PHP, "the base's on applies");
}

#[test]
fn the_environment_variable_turns_every_language_on() {
    let t = project(None);
    let out = Command::new(env!("CARGO_BIN_EXE_sudsy"))
        .args(["format"])
        .current_dir(t.path())
        .env("SUDSY_ENABLE_ALL_LANGUAGES", "1")
        .output()
        .unwrap();
    assert_ne!(read(t.path(), "a.php"), PHP, "{}", stderr(&out));
    assert!(!stderr(&out).contains("note:"), "{}", stderr(&out));
}

#[test]
fn an_unknown_language_in_languages_is_an_error() {
    let t = project(Some("languages: { nope: on }\n"));
    let out = sudsy(t.path(), &["format"]);
    assert_ne!(out.status.code(), Some(0));
}

#[test]
fn init_lists_the_languages_it_found_that_are_off_and_keeps_them_off_with_yes() {
    let t = project(None);
    let out = sudsy(t.path(), &["init", "--yes"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let err = stderr(&out);
    assert!(err.contains("Off by default until released: php"), "{err}");
    assert!(err.contains("`languages: {"), "{err}");
    assert!(!read(t.path(), "sudsy.yaml").contains("languages"));
}

#[test]
fn init_enable_writes_the_languages_line() {
    let t = project(None);
    let out = sudsy(t.path(), &["init", "--yes", "--enable", "php"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let config = read(t.path(), "sudsy.yaml");
    assert!(config.contains("languages: { php: on }"), "{config}");
    let out = sudsy(t.path(), &["format"]);
    assert_ne!(read(t.path(), "a.php"), PHP, "{}", stderr(&out));
}

#[test]
fn init_enable_rejects_an_unknown_language_and_writes_nothing() {
    let t = tempfile::tempdir().unwrap();
    let out = sudsy(t.path(), &["init", "--enable", "nope"]);
    assert_ne!(out.status.code(), Some(0));
    assert!(
        stderr(&out).contains("unknown language `nope`"),
        "{}",
        stderr(&out)
    );
    assert!(!t.path().join("sudsy.yaml").exists());
}

#[test]
fn c_and_cpp_format_by_default_without_lint_and_objective_c_is_left_alone() {
    let t = tempfile::tempdir().unwrap();
    let c = "int  main( ){ int top = 1 << 31;  return top; }\n";
    let objc = "@interface Foo : NSObject\n@property (nonatomic) int y;\n@end\n";
    write(t.path(), "a.c", c);
    write(t.path(), "b.hpp", "class  A{ };\n");
    write(t.path(), "o.h", objc);
    let out = sudsy(t.path(), &["lint"]);
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &stderr(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("no findings"), "{text}");
    let out = sudsy(t.path(), &["format"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_ne!(read(t.path(), "a.c"), c, "the C file is formatted");
    assert_eq!(read(t.path(), "o.h"), objc, "the Objective-C header stays");
    assert!(stderr(&out).contains("Objective-C"), "{}", stderr(&out));
}

#[test]
fn gradle_and_mako_are_on_by_default_and_a_template_of_a_text_host_keeps_its_blanks() {
    let t = tempfile::tempdir().unwrap();
    write(t.path(), "build.gradle", "plugins {\nid 'java'\n}\n");
    let blanks = "a\n\n\nb ${x}\n";
    write(t.path(), "script.py.mako", blanks);
    let page = "<html><title>${t}</title><p id=\"${i}\"></p><p id=\"${i}\"></p></html>\n";
    write(t.path(), "page.mako", page);
    let out = sudsy(t.path(), &["lint"]);
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &stderr(&out);
    assert!(!text.contains("empty-title"), "{text}");
    assert!(!text.contains("no-duplicate-id"), "{text}");
    let out = sudsy(t.path(), &["format"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(read(t.path(), "build.gradle").contains("    id 'java'"));
    assert_eq!(read(t.path(), "script.py.mako"), blanks);
}
