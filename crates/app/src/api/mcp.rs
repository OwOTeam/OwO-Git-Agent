//! The tools of this program for agents, over the Model Context Protocol
//! (ADR-0024): one JSON-RPC message in, one out.
//!
//! An agent that works on a task has a token of its own, which opens nothing
//! else. Programs of the user come through `owo-git-agent mcp`.

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use owo_git_domain::visits::Visitor;
use owo_git_engine::EngineError;
use owo_git_engine::git::Wish;
use owo_git_engine::workspace::{Caller, TOOLS, Verdict, explain};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{ApiError, App, Json, Reply, reply};

/// Used if the caller does not name one.
const VERSION: &str = "2025-06-18";

async fn message(
    State(app): State<App>,
    headers: HeaderMap,
    Json(message): Json<Value>,
) -> Result<Response, ApiError> {
    let caller = if app.access.accepts(&headers) {
        Some(Caller::Outside(visitor(&message)))
    } else {
        bearer(&headers).and_then(|token| app.workspace.task_caller(token))
    };
    let caller = caller.ok_or_else(|| EngineError::code("signed_out"))?;
    let Some(id) = message.get("id") else {
        // A notice, such as "initialized". There is nothing to say to it.
        return Ok(StatusCode::ACCEPTED.into_response());
    };
    let asks = matches!(caller, Caller::Task(_));
    if let Some(answer) = general(&message, asks) {
        return Ok(axum::Json(answer).into_response());
    }
    let params = &message["params"];
    let name = params["name"].as_str().unwrap_or_default();
    let result = app
        .workspace
        .use_tool(&caller, name, &params["arguments"])
        .await;
    let (text, failed) = match result {
        Ok(text) => (text, false),
        Err(error) => (explain(&error), true),
    };
    let answer = json!({ "jsonrpc": "2.0", "id": id, "result": said(&text, failed) });
    Ok(axum::Json(answer).into_response())
}

/// Where a request says who asks, since revision 2026-07-28 of the protocol.
/// For older agents, `owo-git-agent mcp` adds it.
pub const CLIENT: &str = "io.modelcontextprotocol/clientInfo";
/// Tells the runs of `owo-git-agent mcp` apart.
pub const CONNECTION: &str = "owo-git-agent/connection";

fn visitor(message: &Value) -> Visitor {
    let meta = &message["params"]["_meta"];
    let said = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let client = &meta[CLIENT];
    Visitor::new(
        &said(&meta[CONNECTION]),
        &said(&client["name"]),
        &said(&client["title"]),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WishRequest {
    args: Vec<String>,
    folder: std::path::PathBuf,
    input: String,
    editor: bool,
}

/// An agent wants to change something with Git. Waits for the user, but not
/// for ever: the same request can come again.
async fn wish(
    State(app): State<App>,
    headers: HeaderMap,
    Json(body): Json<WishRequest>,
) -> Reply<Value> {
    let wish = Wish {
        args: body.args,
        folder: body.folder,
        input: body.input.into_bytes(),
        editor: body.editor,
    };
    let token = bearer(&headers).unwrap_or_default();
    reply(match app.workspace.git_wish(token, wish).await? {
        Verdict::Go { checked } => json!({ "verdict": "go", "checked": checked }),
        Verdict::Wait => json!({ "verdict": "wait" }),
        Verdict::No(reason) => json!({ "verdict": "no", "reason": reason }),
    })
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?;
    value.to_str().ok()?.strip_prefix("Bearer ")
}

pub fn said(text: &str, failed: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": failed })
}

/// Answers what does not depend on a project. `None` for the use of a tool.
pub fn general(message: &Value, asks: bool) -> Option<Value> {
    let id = &message["id"];
    let result = match message["method"].as_str().unwrap_or_default() {
        "tools/call" => return None,
        "initialize" => json!({
            "protocolVersion": message["params"]["protocolVersion"].as_str().unwrap_or(VERSION),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "owo", "title": "OwO! Git Agent", "version": env!("CARGO_PKG_VERSION") },
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools(asks) }),
        _ => {
            let error = json!({ "code": -32601, "message": "Unknown method" });
            return Some(json!({ "jsonrpc": "2.0", "id": id, "error": error }));
        }
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn tools(asks: bool) -> Vec<Value> {
    let mut tools: Vec<Value> = TOOLS
        .iter()
        .map(|tool| {
            json!({
                "name": tool.name,
                "description": tool.about,
                "inputSchema": tool.schema(),
                "annotations": { "readOnlyHint": true },
            })
        })
        .collect();
    if asks {
        tools.push(json!({
            "name": "approve",
            "description": "Asks the user for a permission. Used by the program and not by the model.",
            "inputSchema": { "type": "object", "properties": {
                "tool_name": { "type": "string" },
                "tool_use_id": { "type": "string" },
                "input": { "type": "object" },
            } },
        }));
    }
    tools
}

pub fn routes() -> Router<App> {
    Router::new()
        .route("/git-wishes", post(wish))
        .route("/mcp", post(message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn introduces_itself_and_lists_its_tools() {
        let ask = |method: &str| json!({ "id": 1, "method": method, "params": {} });
        let hello = general(&ask("initialize"), false).unwrap();
        assert_eq!(hello["result"]["protocolVersion"], VERSION);
        let names = |asks: bool| {
            let answer = general(&ask("tools/list"), asks).unwrap();
            let tools = answer["result"]["tools"].as_array().unwrap().clone();
            let names = tools
                .iter()
                .map(|tool| tool["name"].as_str().unwrap().to_owned());
            names.collect::<Vec<_>>()
        };
        assert_eq!(names(false).len(), TOOLS.len());
        // Only an agent with a task has somebody to ask.
        assert!(!names(false).contains(&"approve".to_owned()));
        assert!(names(true).contains(&"approve".to_owned()));
        assert_eq!(general(&ask("x"), false).unwrap()["error"]["code"], -32601);
        assert_eq!(general(&ask("tools/call"), false), None);
    }
}
