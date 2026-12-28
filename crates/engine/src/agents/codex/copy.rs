//! One in-memory fork of the exact file checked by the workspace.
//! All messages pass through the same guard, including replies during setup.

mod config;
mod protocol;

use crate::agents::TurnState;
use crate::talks::Library;
use owo_git_domain::usage::Paid;
use serde_json::{Value, json};

use super::super::copy::{CopyTurn, failed, tool};
use super::super::{Talking, Used};
use super::count::Counter;
use crate::error::Result;

pub(in crate::agents) use config::configure;

use protocol::Protocol;

pub(in crate::agents) async fn answer(
    copy: &CopyTurn<'_>,
    process: &mut Talking,
    used: &mut Vec<Used>,
    started: &mut TurnState,
) -> Result<String> {
    let mut rpc = Protocol::new(process, copy.update);
    let client = json!({
        "clientInfo": {"name":"owo_git_agent", "version":env!("CARGO_PKG_VERSION")},
        "capabilities":{"experimentalApi":true}
    });
    rpc.call(1, "initialize", client).await?;
    rpc.send(&json!({"method":"initialized"})).await?;
    let folder = copy.folder.to_str().ok_or_else(failed)?;
    let record = copy.record.to_str().ok_or_else(failed)?;
    let wanted = json!({"includeLayers":true, "cwd":folder});
    let settings = rpc.call(3, "config/read", wanted).await?;
    let mut config = config::overrides(&settings)?;
    config::prepare(&mut rpc, folder, &mut config).await?;
    let params = json!({
        "threadId": copy.id, "path":record, "cwd":folder,
        "ephemeral":true, "excludeTurns":true,
        "sandbox":"read-only", "approvalPolicy":"never", "config":config
    });
    let fork = rpc.call(7, "thread/fork", params).await?;
    let thread = &fork["thread"];
    let id = thread["id"].as_str().ok_or_else(failed)?;
    if id.is_empty()
        || id == copy.id
        || thread["ephemeral"] != true
        || thread["forkedFromId"]
            .as_str()
            .is_some_and(|from| from != copy.id)
        || fork["approvalPolicy"] != "never"
        || fork["sandbox"]["type"] != "readOnly"
        || fork["sandbox"]["networkAccess"] == true
    {
        return Err(failed());
    }
    config::check_features(&mut rpc, Some(id)).await?;
    // The fork response does not itself contain cumulative token usage.
    // Prefer a live report, falling back to the source file the fork used.
    let baseline = Library::codex_baseline(copy.record.to_owned()).await;
    let account = rpc.account(&settings["config"], &fork).await?;
    let credits = account.credits.is_some();
    let paid = (copy.verify)(account)?;
    let beyond = paid.map(|who| who == Paid::Credits);
    let mut counter = Counter::new(
        id,
        &fork,
        paid,
        rpc.baseline(id).or(baseline),
        beyond,
        credits,
    );
    let input = json!([{"type":"text", "text":copy.prompt}]);
    let params = json!({"threadId":id, "input":input});
    rpc.send(&json!({"id":9, "method":"turn/start", "params":params}))
        .await?;
    *started = TurnState::Sent;
    let mut turn: Option<String> = None;
    let mut answer = None;
    loop {
        let message = rpc.next().await?;
        if message["id"] == 9 {
            if !message["error"].is_null() {
                *started = TurnState::Reserved;
                return Err(protocol::error(&message));
            }
            let begun = &message["result"]["turn"];
            let name = begun["id"].as_str().ok_or_else(failed)?;
            turn = Some(name.to_owned());
            *started = TurnState::Accepted;
            continue;
        }
        let params = &message["params"];
        if params["threadId"].as_str().is_some_and(|name| name != id)
            || params["turnId"]
                .as_str()
                .zip(turn.as_deref())
                .is_some_and(|(a, b)| a != b)
        {
            continue;
        }
        match message["method"].as_str().unwrap_or_default() {
            "account/rateLimits/updated" => counter.see_limits(&params["rateLimits"]),
            "thread/tokenUsage/updated" | "model/rerouted" => {
                if let Some(one) = counter.count(params) {
                    used.push(one);
                }
            }
            "item/completed" if params["item"]["type"] == "agentMessage" => {
                let item = &params["item"];
                if item["phase"] != "commentary" {
                    answer = item["text"].as_str().map(str::to_owned);
                }
            }
            "turn/completed" => {
                if params["turn"]["status"] != "completed"
                    || turn.is_none()
                    || params["turn"]["id"].as_str() != turn.as_deref()
                {
                    return Err(failed());
                }
                return answer
                    .filter(|text| !text.trim().is_empty())
                    .ok_or_else(failed);
            }
            _ => {}
        }
    }
}

fn tried_tool(message: &Value) -> bool {
    let method = message["method"].as_str().unwrap_or_default();
    if !method.is_empty() && !message["id"].is_null() {
        // Any server request, including approval, user input and dynamic tools.
        return true;
    }
    let params = &message["params"];
    // A namespace can surface as a dynamicToolCall or a server request.
    // Never accept a tool-bearing item even if its outer type looks familiar.
    let unexpected = |item: &Value| {
        item["namespace"].is_string()
            || item["tool"].is_string()
            || !matches!(
                item["type"].as_str(),
                Some("userMessage" | "agentMessage" | "reasoning" | "contextCompaction")
            )
    };
    if matches!(method, "item/started" | "item/completed") || !params["item"].is_null() {
        return unexpected(&params["item"]);
    }
    if method.starts_with("item/") {
        return !method.starts_with("item/agentMessage/") && !method.starts_with("item/reasoning/");
    }
    [
        "hook/",
        "mcpServer/",
        "command/",
        "process/",
        "autoApprovalReview/",
        "turn/diff/",
        "turn/plan/",
    ]
    .iter()
    .any(|prefix| method.starts_with(prefix))
        || message["result"]["turn"]["items"]
            .as_array()
            .is_some_and(|all| all.iter().any(unexpected))
        || params["turn"]["items"]
            .as_array()
            .is_some_and(|all| all.iter().any(unexpected))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_any_server_request_and_unfamiliar_item_types() {
        assert!(tried_tool(
            &json!({"id":42,"method":"item/fileChange/requestApproval"})
        ));
        assert!(tried_tool(&json!({"method":"hook/started"})));
        assert!(tried_tool(
            &json!({"id":43, "method":"item/tool/requestUserInput"})
        ));
        for kind in [
            "webSearch",
            "mcpToolCall",
            "commandExecution",
            "fileChange",
            "dynamicToolCall",
            "collabAgentToolCall",
            "messageUser",
            "anotherTool",
        ] {
            let item = json!({"type":kind});
            assert!(tried_tool(
                &json!({"method":"item/started","params":{"item":item}})
            ));
            assert!(tried_tool(
                &json!({"method":"turn/completed","params":{"turn":{"items":[item]}}})
            ));
        }
        assert!(!tried_tool(
            &json!({"method":"item/completed","params":{"item":{"type":"agentMessage"}}})
        ));
    }
}
