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
use owo_git_engine::workspace::{Caller, REQUEST, TOOLS, Tool, Verdict, explain};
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
        bearer(&headers).and_then(|token| {
            app.workspace
                .task_caller(token)
                .map(|task| task.in_bridge(visitor(&message)))
                .or_else(|| app.workspace.bridge_caller(token, visitor(&message)))
        })
    };
    let caller = caller.ok_or_else(|| EngineError::code("signed_out"))?;
    let Some(id) = message.get("id") else {
        if message["method"] == "notifications/owo/connected" && !caller.connection().is_empty() {
            app.workspace.watch_sharing(caller.connection()).await;
        }
        // A notice, such as "initialized". There is nothing to say to it.
        return Ok(StatusCode::ACCEPTED.into_response());
    };
    let audience = match caller {
        Caller::Task(_) if caller.is_bridge() => Audience::InTask,
        Caller::Task(_) => Audience::Task,
        Caller::Outside(_) => Audience::Outside,
    };
    if let Some(answer) = general(&message, audience) {
        return Ok(axum::Json(answer).into_response());
    }
    let params = &message["params"];
    let name = params["name"].as_str().unwrap_or_default();
    let result = if audience == Audience::Task && name == "approve" {
        // This question belongs to the task even if its HTTP client goes.
        let input = params["arguments"].clone();
        let workspace = app.workspace;
        app.work
            .spawn(async move { workspace.use_tool(&caller, "approve", &input).await })
            .await
            .map_err(|error| EngineError::broken("io_failed", &error))?
    } else {
        app.workspace
            .use_tool(&caller, name, &params["arguments"])
            .await
    };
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
    let mut answer = match app.workspace.git_wish(token, wish).await? {
        Verdict::Go { checked } => json!({ "verdict": "go", "checked": checked }),
        Verdict::Wait => json!({ "verdict": "wait" }),
        Verdict::No(reason) => json!({ "verdict": "no", "reason": reason }),
    };
    answer["proof"] = json!(app.workspace.git_proof(token)?);
    reply(answer)
}

pub(super) fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?;
    value.to_str().ok()?.strip_prefix("Bearer ")
}

pub fn said(text: &str, failed: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": failed })
}

/// Who gets to know which tools there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    /// The agent of a task. It asks for its permissions here.
    Task,
    /// A program that the agent of a task has started.
    InTask,
    /// An agent the user started elsewhere.
    Outside,
}

/// Answers what does not depend on a project. `None` for the use of a tool.
pub fn general(message: &Value, audience: Audience) -> Option<Value> {
    let id = &message["id"];
    let result = match message["method"].as_str().unwrap_or_default() {
        "tools/call" => return None,
        "initialize" => json!({
            "protocolVersion": message["params"]["protocolVersion"].as_str().unwrap_or(VERSION),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "owo", "title": "OwO! Git Agent", "version": env!("CARGO_PKG_VERSION") },
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools(audience) }),
        _ => {
            let error = json!({ "code": -32601, "message": "Unknown method" });
            return Some(json!({ "jsonrpc": "2.0", "id": id, "error": error }));
        }
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn tools(audience: Audience) -> Vec<Value> {
    // A copy can spend quota, even when nobody changes a project file.
    let ask = json!({ "readOnlyHint": false, "destructiveHint": false,
        "idempotentHint": false, "openWorldHint": true });
    let read = json!({ "readOnlyHint": true });
    let mut tools: Vec<Value> = TOOLS
        .iter()
        .map(|tool| described(tool, if tool.name == "ask_talk" { &ask } else { &read }))
        .collect();
    if audience == Audience::Outside {
        // Tasks have their own way: this program looks at every command there.
        let hints = json!({ "readOnlyHint": false, "destructiveHint": true,
            "idempotentHint": false, "openWorldHint": true });
        tools.push(described(&REQUEST, &hints));
    }
    if audience == Audience::Task {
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

fn described(tool: &Tool, hints: &Value) -> Value {
    json!({
        "name": tool.name,
        "description": tool.about,
        "inputSchema": tool.schema(),
        "annotations": hints,
    })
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
        let general = |method: &str, audience| general(&ask(method), audience);
        let hello = general("initialize", Audience::Outside).unwrap();
        assert_eq!(hello["result"]["protocolVersion"], VERSION);
        let tools = |audience| {
            let answer = general("tools/list", audience).unwrap();
            let tools = answer["result"]["tools"].as_array().unwrap().clone();
            let name = |tool: &Value| tool["name"].as_str().unwrap().to_owned();
            // Whether it says of itself that it only reads.
            let reads = |tool: &Value| tool["annotations"]["readOnlyHint"] == true;
            let of = |reading: bool| {
                let tools = tools.iter().filter(|tool| reads(tool) == reading);
                tools.map(name).collect::<Vec<_>>()
            };
            assert_eq!(of(true).len(), TOOLS.len() - 1);
            of(false)
        };
        // All three can ask a copy. Tasks and outside agents ask for
        // approval of their own commands in different ways.
        assert_eq!(tools(Audience::Task), ["ask_talk", "approve"]);
        assert_eq!(tools(Audience::Outside), ["ask_talk", "request_git"]);
        assert_eq!(tools(Audience::InTask), ["ask_talk"]);
        let unknown = general("x", Audience::Outside).unwrap();
        assert_eq!(unknown["error"]["code"], -32601);
        assert_eq!(general("tools/call", Audience::Outside), None);
    }

    #[test]
    fn listing_conversation_tools_never_echoes_a_request() {
        let message = json!({"method":"tools/list","id":9,"params":{
            "arguments":{"id":"private-id","folder":"private-project","title":"private-title","question":"private-question"}
        }});
        for audience in [Audience::Outside, Audience::Task, Audience::InTask] {
            let answer = general(&message, audience).unwrap();
            assert!(!answer.to_string().contains("private-"));
            let tools = answer["result"]["tools"].as_array().unwrap();
            for name in ["talks", "talk", "ask_talk"] {
                let tool = tools.iter().find(|t| t["name"] == name).unwrap();
                assert_eq!(tool["annotations"]["readOnlyHint"], name != "ask_talk");
                assert!(tool["inputSchema"]["properties"].get("folder").is_none());
                assert_eq!(
                    tool["inputSchema"]["properties"]["project"]["type"],
                    "string"
                );
                if name == "ask_talk" {
                    assert_eq!(tool["annotations"]["idempotentHint"], false);
                    assert_eq!(tool["annotations"]["openWorldHint"], true);
                    assert_eq!(
                        tool["inputSchema"]["required"],
                        json!(["agent", "id", "question"])
                    );
                    let fields = &tool["inputSchema"]["properties"];
                    assert_eq!(fields["agent"]["enum"], json!(["claude", "codex"]));
                    assert_eq!(fields["question"]["minLength"], 1);
                    assert_eq!(fields["question"]["maxLength"], 4000);
                }
            }
        }
    }

    #[test]
    fn a_request_is_a_list_of_words() {
        let answer = general(
            &json!({ "id": 1, "method": "tools/list" }),
            Audience::Outside,
        );
        let answer = answer.unwrap();
        let tools = answer["result"]["tools"].as_array().unwrap();
        let schema = &tools.last().unwrap()["inputSchema"];
        assert_eq!(schema["properties"]["args"]["items"]["type"], "string");
        assert_eq!(schema["required"], json!(["args"]));
    }
}
