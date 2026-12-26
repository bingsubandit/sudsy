//! CSS rules on the `<style>` blocks of Svelte, Vue and HTML files: pattern rules by host path,
//! `--new`.

use super::lint::{out, sudsy, write};
use super::new::git;

fn block(decls: &str) -> String {
    format!("<p>x</p>\n<style>\n.a {{\n{decls}}}\n</style>\n")
}

#[test]
fn style_blocks_are_linted_with_pattern_rules_by_host_path_and_new() {
    let t = tempfile::tempdir().unwrap();
    let config = "plugins:\n  patterns: [\"rules/*.yaml\"]\ncss:\n  lint:\n    rules:\n      color-no-hex: error\n";
    write(t.path(), "sudsy.yaml", config);
    // A pattern rule of css; its `path` is the path of the host file.
    let rule = "id: no-red\nlanguage: css\nmessage: no red\nseverity: error\nrule:\n  kind: Value\n  regex: '^red$'\n  path: 'a\\.svelte$'\n";
    write(t.path(), "rules/no-red.yaml", rule);
    for f in ["a.svelte", "a.vue", "a.html"] {
        write(t.path(), f, &block("  color: #fff;\n  background: red;\n"));
    }
    git(t.path(), &["init", "-q"]);
    git(t.path(), &["add", "-A"]);
    git(t.path(), &["commit", "-qm", "base"]);
    let o = sudsy(t.path(), &["lint", "--format", "concise"]);
    let report = out(&o);
    let at: Vec<&str> = report
        .lines()
        .map(|l| &l[..l.find(": ").unwrap()])
        .collect();
    let expected = [
        "a.html:4:10",
        "a.svelte:4:10",
        "a.svelte:5:15",
        "a.vue:4:10",
    ];
    assert_eq!(at, expected, "{report}");
    // `--new`: only the finding the revision lacks.
    let more = block("  color: #fff;\n  background: red;\n  border-color: #000;\n");
    write(t.path(), "a.svelte", &more);
    let o = sudsy(t.path(), &["lint", "--new", "--format", "concise"]);
    let report = out(&o);
    assert_eq!(report.lines().count(), 1, "{report}");
    assert!(report.starts_with("a.svelte:6:"), "{report}");
    assert!(report.contains("color-no-hex"), "{report}");
}
