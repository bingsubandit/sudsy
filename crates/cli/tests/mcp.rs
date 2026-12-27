//! `sudsy mcp` through the binary: one session (handshake, then tool calls) on a small project;
//! each tool answers with the CLI's text. The protocol alone is tested in `crates/mcp`.

use super::lint::{read, write};
use serde_json::{Value, json};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// The tool results of `calls` (`(tool, arguments)`) in one session in `dir`, after the handshake.
fn session(dir: &Path, calls: &[(&str, Value)]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sudsy"))
        .arg("mcp")
        .current_dir(dir)
        .env("GIT_CEILING_DIRECTORIES", dir.parent().unwrap())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = vec![
        json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "test", "version": "0"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    ];
    for (i, (name, arguments)) in calls.iter().enumerate() {
        lines.push(
            json!({"jsonrpc": "2.0", "id": i + 1, "method": "tools/call",
            "params": {"name": name, "arguments": arguments}}),
        );
    }
    let input: String = lines.iter().map(|l| format!("{l}\n")).collect();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let o = child.wait_with_output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let replies: Vec<Value> = String::from_utf8(o.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(replies.len(), calls.len() + 1, "{replies:?}");
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-11-25");
    replies[1..]
        .iter()
        .enumerate()
        .map(|(i, r)| {
            assert_eq!(r["id"], i + 1);
            r["result"].clone()
        })
        .collect()
}

fn text(result: &Value) -> &str {
    result["content"][0]["text"].as_str().unwrap()
}

#[test]
fn check_fix_and_explain_answer_with_the_cli_text() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path();
    write(
        dir,
        "sudsy.yaml",
        "lint:\n  rules:\n    ambiguous-booleans: error\n",
    );
    write(dir, "a.yaml", "- yes\n-   1\n");
    let r = session(
        dir,
        &[
            ("check", json!({"paths": ["a.yaml"]})),
            ("fix", json!({"unsafe": true})),
            ("check", json!({})),
            ("explain", json!({"rule": "ambiguous-booleans"})),
            ("explain", json!({"rule": "no-such-rule-at-all"})),
        ],
    );
    let check = text(&r[0]);
    assert!(
        check.starts_with("a.yaml:1:3: error[ambiguous-booleans]")
            && check.contains("error[format]: not formatted: a.yaml")
            && check.ends_with("1 file(s) checked, 2 errors\n"),
        "{check}"
    );
    assert_eq!(r[0]["isError"], false);
    assert!(text(&r[1]).contains("1 file(s) changed"), "{}", text(&r[1]));
    assert_eq!(read(dir, "a.yaml"), "- \"yes\"\n- 1\n");
    assert!(text(&r[2]).ends_with("no findings\n"), "{}", text(&r[2]));
    assert!(
        text(&r[3]).starts_with("ambiguous-booleans\n"),
        "{}",
        text(&r[3])
    );
    assert_eq!(r[4]["isError"], true);
    assert!(
        text(&r[4]).starts_with("error: no rule matches"),
        "{}",
        text(&r[4])
    );
}

#[test]
fn search_and_test_rule_match_by_syntax() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path();
    write(
        dir,
        "a.js",
        "console.log(1);\nconsole . log( 'x', 2 );\n// console.log(3)\nfoo(1);\n",
    );
    write(dir, "b.py", "print(1)\n");
    let rule = "id: no-log\nlanguage: js\nmessage: Use the logger.\nrule:\n  pattern: console.log($$$A)\nfix: logger.info($$$A)\n";
    let r = session(
        dir,
        &[
            (
                "search",
                json!({"pattern": "console.log($$$A)", "language": "js"}),
            ),
            ("search", json!({"pattern": "x", "language": "klingon"})),
            (
                "test_rule",
                json!({"rule": rule, "code": "console.log(a, b);\n"}),
            ),
            ("test_rule", json!({"rule": rule})),
            (
                "test_rule",
                json!({"rule": "id: x\nlanguage: js\nrule: {pattern: \"(\"}\n", "code": "x"}),
            ),
        ],
    );
    assert_eq!(
        text(&r[0]),
        "a.js:1: console.log(1);\na.js:2: console . log( 'x', 2 );\n2 match(es) in 1 file(s); 1 file(s) searched\n"
    );
    assert!(text(&r[1]).contains("unknown language"), "{}", text(&r[1]));
    assert_eq!(r[1]["isError"], true);
    let trial = text(&r[2]);
    assert!(
        trial.starts_with("snippet.js:1:1: warning[no-log]: Use the logger.\n")
            && trial.contains("    1 | logger.info(a, b);")
            && trial.ends_with("1 match(es)\n"),
        "{trial}"
    );
    assert!(
        text(&r[3]).ends_with("2 match(es) in 1 file(s); 1 file(s) searched\n"),
        "{}",
        text(&r[3])
    );
    assert_eq!(r[4]["isError"], true);
    assert!(
        text(&r[4]).starts_with("error: the rule does not compile"),
        "{}",
        text(&r[4])
    );
}

#[test]
fn fix_follows_the_setting_unless_the_call_says_unsafe_false() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path();
    write(
        dir,
        "sudsy.yaml",
        "fix: { unsafe: true }\nlint:\n  rules:\n    ambiguous-booleans: error\n",
    );
    write(dir, "a.yaml", "- yes\n-   1\n");
    let r = session(
        dir,
        &[("fix", json!({"unsafe": false})), ("fix", json!({}))],
    );
    // `unsafe: false` is safe only: formatted, `yes` stays.
    assert!(
        text(&r[0]).contains("error[ambiguous-booleans]"),
        "{}",
        text(&r[0])
    );
    // Without it the setting applies.
    assert!(text(&r[1]).contains("1 file(s) changed"), "{}", text(&r[1]));
    assert_eq!(read(dir, "a.yaml"), "- \"yes\"\n- 1\n");
}
