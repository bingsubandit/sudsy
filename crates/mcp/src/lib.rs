//! `sudsy mcp`: a Model Context Protocol server on stdio, so an agent can call Sudsy as tools
//! (`tools.rs`). JSON-RPC 2.0, one message per line; the lifecycle of MCP 2025-11-25 and the
//! older revisions it negotiates down to (`initialize`, `notifications/initialized`, `ping`,
//! `tools/list`, `tools/call`). Hand-written: an SDK (rmcp) added 2.4 MB and 68 crates to a probe
//! binary for the same four methods (docs/ai/performance/numbers.md).
//!
//! Requests are answered in order, one at a time; notifications and responses from the client are
//! read and dropped. Every call opens its own session in the working directory, so it sees the
//! files and the config as they are on disk now.

mod tools;

use serde_json::{Value, json};
use std::io::{BufRead, Write};

/// The revisions answered, newest first. A client asking for another one gets the newest, and
/// may then disconnect (the spec's negotiation). 2026-07-28 drops `initialize` for
/// `server/discover`; a client of it that asks `server/discover` gets "method not found" and
/// falls back to `initialize`.
pub const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

/// What the server tells the agent once, at `initialize`.
const INSTRUCTIONS: &str = "Sudsy formats and lints this repository with its config (sudsy.yaml). \
Call `check` on the files you changed before you finish; `fix` applies the fixes it lists and \
formats, so never fix formatting by hand. `explain` tells what a rule wants, `search` finds code \
by its syntax (a structural grep), and `test_rule` tries a pattern rule before it is saved.";

/// Serves the MCP on stdin and stdout until stdin ends.
pub fn run_stdio() -> anyhow::Result<()> {
    serve(std::io::stdin().lock(), &mut std::io::stdout().lock())
}

/// Serves the MCP on `input` and `output` until `input` ends.
pub fn serve(input: impl BufRead, output: &mut impl Write) -> anyhow::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = answer(&line) {
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
    Ok(())
}

fn error(id: &Value, code: i64, message: impl Into<String>) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message.into()}})
}

/// The reply to one line; `None` for a notification or a response.
pub fn answer(line: &str) -> Option<Value> {
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return Some(error(&Value::Null, PARSE_ERROR, "the line is not JSON"));
    };
    let Value::Object(message) = message else {
        return Some(error(
            &Value::Null,
            INVALID_REQUEST,
            "expected one JSON-RPC message object (batches are not supported)",
        ));
    };
    let id = message.get("id")?.clone();
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        // A response (the server sends no requests) needs no reply.
        if message.contains_key("result") || message.contains_key("error") {
            return None;
        }
        return Some(error(&id, INVALID_REQUEST, "the request has no `method`"));
    };
    let params = message.get("params").cloned().unwrap_or(json!({}));
    let result = match method {
        "initialize" => initialize(&params),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools::list()})),
        "tools/call" => tools::call(&params),
        _ => Err((METHOD_NOT_FOUND, format!("no method `{method}`"))),
    };
    Some(match result {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err((code, message)) => error(&id, code, message),
    })
}

type Answer = Result<Value, (i64, String)>;

fn initialize(params: &Value) -> Answer {
    let Some(asked) = params.get("protocolVersion").and_then(Value::as_str) else {
        return Err((INVALID_PARAMS, "`protocolVersion` is missing".into()));
    };
    let version = VERSIONS
        .iter()
        .find(|v| **v == asked)
        .unwrap_or(&VERSIONS[0]);
    Ok(json!({
        "protocolVersion": version,
        "capabilities": {"tools": {"listChanged": false}},
        "serverInfo": {"name": "sudsy", "version": env!("CARGO_PKG_VERSION")},
        "instructions": INSTRUCTIONS,
    }))
}

#[cfg(test)]
mod tests;
