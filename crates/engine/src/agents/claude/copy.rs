//! Claude Code 2.1.358. Fork without saving, and keep the question on stdin.

use owo_git_domain::release::Version;
use owo_git_domain::usage::Paid;
use serde_json::{Value, json};
use tokio::process::Command;

use super::super::copy::{CopyTurn, failed, tool};
use super::super::{Account, Event, Talking, TurnState, Used};
use super::count::Counter;
use super::turn::words;
use crate::error::{EngineError, Result};

pub(in crate::agents) fn configure(command: &mut Command, id: &str) {
    command.args([
        "-p",
        "--resume",
        id,
        "--fork-session",
        "--no-session-persistence",
    ]);
    command.args(["--tools", "", "--strict-mcp-config", "--safe-mode"]);
    command.args(["--disable-slash-commands", "--disallowedTools", "mcp__*"]);
    command.args(["--permission-mode", "dontAsk", "--max-turns", "1"]);
    command.args([
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
    ]);
    command.args([
        "--verbose",
        "--include-partial-messages",
        "--include-hook-events",
    ]);
    command.env("CLAUDE_CODE_ENABLE_TELEMETRY", "0");
    command.env("DISABLE_NONESSENTIAL_TRAFFIC", "1");
}

pub(in crate::agents) async fn answer(
    copy: &CopyTurn<'_>,
    process: &mut Talking,
    used: &mut Vec<Used>,
    started: &mut TurnState,
) -> Result<String> {
    let init = control(process, "init", "initialize").await?;
    let installed = init["claude_code_version"]
        .as_str()
        .and_then(Version::parse);
    if installed < Version::parse("2.1.358") {
        return Err(EngineError::code("ask_version"));
    }
    if init["current_permission_mode"] != "dontAsk" {
        return Err(failed());
    }
    let status = control(process, "servers", "mcp_status").await?;
    if !status["mcpServers"].as_array().is_some_and(Vec::is_empty) {
        return Err(failed());
    }

    // get_usage includes both the session baseline and the account limits.
    let mut counter = Counter::for_copy(None);
    process
        .send(&counter.question())
        .await
        .map_err(|_| failed())?;
    let message = response(process, "before").await?;
    let before = &message["response"]["response"];
    let account = payment(&init["account"], before)?;
    let paid = (copy.verify)(account)?;
    counter = Counter::for_copy(paid);
    if !counter.begins_at(&message) {
        return Err(failed());
    }
    process
        .send(&words(copy.prompt))
        .await
        .map_err(|_| failed())?;
    *started = TurnState::Sent;
    let mut ready = false;
    loop {
        let message = process.checked().await.ok_or_else(failed)?;
        let kind = message["type"].as_str().ok_or_else(failed)?;
        let limits = &message["usage_report"]["rate_limits"];
        if limits.is_object() {
            (copy.update)(&super::windows(limits), Some(&super::credits(limits)));
        }
        if kind == "result" {
            for event in counter.count(&message["modelUsage"]) {
                if let Event::Used(one) = event {
                    used.push(one);
                }
            }
        }
        if tried_tool(&message) {
            return Err(tool());
        }
        match kind {
            "system" if message["subtype"] == "init" => {
                let id = message["session_id"].as_str().ok_or_else(failed)?;
                if id.is_empty()
                    || id == copy.id
                    || !message["tools"].is_array()
                    || !message["mcp_servers"].is_array()
                    || message["permissionMode"] != "dontAsk"
                {
                    return Err(failed());
                }
                if message["apiKeySource"] != init["account"]["apiKeySource"] {
                    return Err(EngineError::code("ask_denied"));
                }
                *started = TurnState::Accepted;
                ready = true;
            }
            "assistant" | "rate_limit_event" => counter.see_who_pays(&message).await,
            "result" => {
                if ready && message["subtype"] == "success" && message["is_error"] != true {
                    return message["result"]
                        .as_str()
                        .filter(|text| !text.trim().is_empty())
                        .map(str::to_owned)
                        .ok_or_else(failed);
                }
                return Err(failed());
            }
            _ => {}
        }
    }
}

async fn control(process: &mut Talking, id: &str, name: &str) -> Result<Value> {
    let request = json!({"type":"control_request","request_id":id,"request":{"subtype":name}});
    process.send(&request).await.map_err(|_| failed())?;
    let mut reply = response(process, id).await?;
    Ok(reply["response"]["response"].take())
}

async fn response(process: &mut Talking, id: &str) -> Result<Value> {
    loop {
        let reply = process.checked().await.ok_or_else(failed)?;
        if tried_tool(&reply) {
            return Err(tool());
        }
        if reply["type"] == "control_response" && reply["response"]["request_id"] == id {
            if reply["response"]["subtype"] != "success"
                || !reply["response"]["response"].is_object()
            {
                return Err(failed());
            }
            return Ok(reply);
        }
        if reply["type"] != "system" || reply["subtype"] == "init" {
            return Err(failed());
        }
    }
}

fn payment(account: &Value, usage: &Value) -> Result<Account> {
    let denied = || EngineError::code("ask_denied");
    let provider = account["apiProvider"].as_str().ok_or_else(denied)?;
    let key = account["apiKeySource"].as_str().ok_or_else(denied)?;
    let token = account["tokenSource"].as_str().ok_or_else(denied)?;
    if provider.is_empty() || token.is_empty() || key.is_empty() {
        return Err(denied());
    }
    let mut actual = Account {
        signed_in: true,
        gateway: provider != "firstParty",
        email: account["email"].as_str().map(str::to_owned),
        ..Account::default()
    };
    if actual.gateway {
        return Ok(actual);
    }
    if matches!(
        key,
        "ANTHROPIC_API_KEY" | "apiKeyHelper" | "/login managed key"
    ) && token == "none"
    {
        actual.login = Some(Paid::Key);
        return Ok(actual);
    }
    if key != "none"
        || !matches!(
            token,
            "claude.ai" | "/login managed token" | "CLAUDE_CODE_OAUTH_TOKEN" | "oauth"
        )
    {
        return Err(denied());
    }
    let kind = usage["subscription_type"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(denied)?;
    if usage["rate_limits_available"] != true {
        return Err(denied());
    }
    actual.kind = Some(kind.to_owned());
    actual.subscription = true;
    actual.login = Some(Paid::Plan);
    actual.windows = super::windows(&usage["rate_limits"]);
    actual.credits = super::credits(&usage["rate_limits"]);
    Ok(actual)
}

fn tried_tool(message: &Value) -> bool {
    let has = |field: &str| message[field].as_array().is_some_and(|all| !all.is_empty());
    let unexpected = |block: &Value| {
        !matches!(
            block["type"].as_str(),
            Some("text" | "thinking" | "redacted_thinking")
        )
    };
    let kind = message["type"].as_str().unwrap_or_default();
    let subtype = message["subtype"].as_str().unwrap_or_default();
    let event = &message["event"];
    matches!(
        kind,
        "control_request"
            | "permission_request"
            | "tool_use"
            | "tool_progress"
            | "tool_use_summary"
    ) || subtype.starts_with("hook_")
        || message["parent_tool_use_id"].is_string()
        || has("permission_denials")
        || has("tools")
        || has("mcp_servers")
        || (event["type"] == "content_block_start" && unexpected(&event["content_block"]))
        || event["delta"]["type"] == "input_json_delta"
        || message["message"]["content"]
            .as_array()
            .is_some_and(|blocks| blocks.iter().any(unexpected))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn refuses_even_an_unfinished_tool_or_a_request_before_the_result() {
        let start = json!({"type":"content_block_start","content_block":{"type":"tool_use"}});
        assert!(tried_tool(&json!({"type":"stream_event", "event":start})));
        assert!(tried_tool(&json!({"type":"control_request"})));
        assert!(tried_tool(
            &json!({"type":"result","permission_denials":[{}]})
        ));
        assert!(tried_tool(
            &json!({"type":"system","subtype":"init","tools":["Read"]})
        ));
        assert!(!tried_tool(
            &json!({"type":"assistant","message":{"content":[{"type":"text","text":"tool_use"}]}})
        ));
    }
}
