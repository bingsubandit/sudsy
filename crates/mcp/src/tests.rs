//! The protocol without the file system: handshake and version negotiation, the tool list, and
//! the errors. The tools on files are tested through the binary (`crates/cli/tests/mcp.rs`).

use super::{VERSIONS, answer, serve};
use serde_json::{Value, json};

fn ask(message: Value) -> Value {
    answer(&message.to_string()).expect("a reply")
}

fn init(version: &str) -> Value {
    ask(
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": version, "capabilities": {}, "clientInfo": {"name": "t", "version": "0"}}}),
    )
}

#[test]
fn initialize_answers_the_asked_version_or_the_newest() {
    let reply = init("2025-06-18");
    assert_eq!(reply["id"], 1);
    assert_eq!(reply["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(reply["result"]["serverInfo"]["name"], "sudsy");
    assert!(reply["result"]["capabilities"]["tools"].is_object());
    assert_eq!(init("2099-01-01")["result"]["protocolVersion"], VERSIONS[0]);
    let missing = ask(json!({"jsonrpc": "2.0", "id": 2, "method": "initialize", "params": {}}));
    assert_eq!(missing["error"]["code"], -32602);
}

#[test]
fn a_session_over_lines_answers_requests_only() {
    let input = [
        init("2025-11-25").to_string().replace("\"result\"", "\"x\""), // not a request: no method
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{}}}"#.into(),
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.into(),
        String::new(),
        r#"{"jsonrpc":"2.0","id":"p","method":"ping"}"#.into(),
    ]
    .join("\n");
    let mut out = Vec::new();
    serve(input.as_bytes(), &mut out).unwrap();
    let replies: Vec<Value> = String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(replies.len(), 3, "{replies:?}");
    assert_eq!(replies[0]["error"]["code"], -32600);
    assert_eq!(replies[1]["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(
        replies[2],
        json!({"jsonrpc": "2.0", "id": "p", "result": {}})
    );
}

#[test]
fn tools_list_has_the_five_tools_with_object_schemas() {
    let tools = ask(json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"}));
    let tools = tools["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["check", "fix", "explain", "search", "test_rule"]);
    for t in tools {
        assert_eq!(t["inputSchema"]["type"], "object");
        assert!(!t["description"].as_str().unwrap().is_empty());
        for (name, schema) in t["inputSchema"]["properties"].as_object().unwrap() {
            assert!(schema["description"].is_string(), "{name} of {}", t["name"]);
        }
    }
    let search = &tools[3]["inputSchema"];
    assert_eq!(search["required"], json!(["pattern", "language"]));
    assert!(
        search["properties"]["language"]["description"]
            .as_str()
            .unwrap()
            .contains("yaml")
    );
}

fn call(name: &str, arguments: Value) -> Value {
    ask(json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call",
        "params": {"name": name, "arguments": arguments}}))
}

/// The text of a tool result that is an error.
fn tool_error(reply: &Value) -> &str {
    assert_eq!(reply["result"]["isError"], true, "{reply}");
    reply["result"]["content"][0]["text"].as_str().unwrap()
}

#[test]
fn errors() {
    let unknown = call("lint", json!({}));
    assert_eq!(unknown["error"]["code"], -32602);
    assert!(
        unknown["error"]["message"]
            .as_str()
            .unwrap()
            .contains("check, fix")
    );
    assert!(tool_error(&call("check", json!({"path": "a"}))).contains("no argument `path`"));
    assert!(tool_error(&call("check", json!({"paths": "a.yaml"}))).contains("list of strings"));
    assert!(tool_error(&call("explain", json!({}))).contains("`rule` is required"));
    assert!(
        tool_error(&call("fix", json!({"unsafe": true, "apply": ["abc123"]}))).contains("not both")
    );
    let method = ask(json!({"jsonrpc": "2.0", "id": 5, "method": "server/discover"}));
    assert_eq!(method["error"]["code"], -32601);
    assert_eq!(answer("{not json").unwrap()["error"]["code"], -32700);
    assert_eq!(answer("[]").unwrap()["error"]["code"], -32600);
}

#[test]
fn explain_reads_no_files() {
    let reply = call("explain", json!({"rule": "no-empty-block"}));
    assert_eq!(reply["result"]["isError"], false, "{reply}");
    let text = reply["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("no-empty-block\n"), "{text}");
    assert!(text.contains("Example:"), "{text}");
}
