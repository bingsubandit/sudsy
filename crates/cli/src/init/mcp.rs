//! The MCP server entry `sudsy init` adds with the agent block: `sudsy mcp` under `mcpServers` of
//! `.mcp.json` (Claude Code's project file), the same program as the hooks (`hooks::program`).
//! Merged as text like the hooks: other servers stay, a Sudsy server already there is left as it
//! is, a file that is not plain JSON is left alone with a note.

use super::editor;
use super::json_edit;
use super::plan::Plan;
use serde_json::{Map, Value, json};
use std::path::Path;

pub const FILE: &str = ".mcp.json";

/// The server entry for `program` (`sudsy`, or `npx -y @sudsylint/sudsy@<version>`).
fn server(program: &str) -> Value {
    let mut words = program.split_whitespace();
    let command = words.next().unwrap_or("sudsy");
    let mut args: Vec<&str> = words.collect();
    args.push("mcp");
    json!({"command": command, "args": args})
}

/// Whether `servers` has a Sudsy server: one named `sudsy`, or one that runs `sudsy ... mcp`.
fn has_sudsy(servers: &Map<String, Value>) -> bool {
    servers.iter().any(|(name, s)| {
        let words: Vec<&str> = s
            .get("command")
            .and_then(Value::as_str)
            .into_iter()
            .chain(
                s.get("args")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str),
            )
            .collect();
        name == "sudsy" || (words.iter().any(|w| w.contains("sudsy")) && words.contains(&"mcp"))
    })
}

/// `text` (its root object `map`) with the server; `Ok(None)` when it has one, `Err` when its
/// `mcpServers` is not an object.
pub fn merged(
    text: &str,
    map: &Map<String, Value>,
    program: &str,
) -> Result<Option<String>, String> {
    let root = json_edit::root(text);
    match map.get("mcpServers") {
        None => Ok(Some(json_edit::add_member(
            text,
            root,
            "mcpServers",
            &json!({"sudsy": server(program)}),
        ))),
        Some(Value::Object(servers)) if has_sudsy(servers) => Ok(None),
        Some(Value::Object(_)) => {
            let at = json_edit::member(text, root, "mcpServers").expect("member");
            Ok(Some(json_edit::add_member(
                text,
                at,
                "sudsy",
                &server(program),
            )))
        }
        Some(_) => Err("`mcpServers` is not an object".into()),
    }
}

/// Adds `.mcp.json` with the server to `plan`, or a note on why not.
pub fn add(dir: &Path, plan: &mut Plan) {
    let manual = "add the server `sudsy mcp` by hand";
    let Some((text, map)) = editor::read(dir, FILE) else {
        plan.notes
            .push(format!("{FILE} is not plain JSON; {manual}"));
        return;
    };
    match merged(&text, &map, &super::hooks::program()) {
        Ok(Some(text)) => editor::push(
            dir,
            plan,
            FILE,
            text,
            "MCP server: check, fix, explain, search as tools",
        ),
        Ok(None) => plan
            .notes
            .push(format!("{FILE} already has the Sudsy server")),
        Err(why) => plan.notes.push(format!("{FILE}: {why}; {manual}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn merge(text: &str, program: &str) -> Result<Option<String>, String> {
        let map = serde_json::from_str(text).unwrap();
        merged(text, &map, program)
    }

    #[test]
    fn a_new_file_gets_the_server_once() {
        let out = merge("{}\n", "sudsy").unwrap().unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            v,
            json!({"mcpServers": {"sudsy": {"command": "sudsy", "args": ["mcp"]}}})
        );
        assert_eq!(
            merge(&out, "sudsy").unwrap(),
            None,
            "a second run adds nothing"
        );
    }

    #[test]
    fn npx_is_pinned_and_other_servers_stay() {
        let text = "{\n  \"mcpServers\": {\n    \"db\": {\"command\": \"db-mcp\"}\n  }\n}\n";
        let out = merge(text, "npx -y @sudsylint/sudsy@1.2.3")
            .unwrap()
            .unwrap();
        assert!(
            out.starts_with("{\n  \"mcpServers\": {\n    \"db\": {\"command\": \"db-mcp\"},"),
            "{out}"
        );
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            v["mcpServers"]["sudsy"]["args"],
            json!(["-y", "@sudsylint/sudsy@1.2.3", "mcp"])
        );
        assert_eq!(merge(&out, "sudsy").unwrap(), None);
    }

    #[test]
    fn a_sudsy_server_of_another_name_is_left_and_odd_shapes_are_not_touched() {
        let text =
            r#"{"mcpServers": {"lint": {"command": "npx", "args": ["@sudsylint/sudsy", "mcp"]}}}"#;
        assert_eq!(merge(text, "sudsy").unwrap(), None);
        assert!(merge(r#"{"mcpServers": []}"#, "sudsy").is_err());
    }
}
