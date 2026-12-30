//! Reads what Codex reports: what a step is about, and why a turn ended.

use owo_git_domain::agent_model::is_named;
use owo_git_domain::task::Outcome;
use owo_git_domain::task::command::CommandOutput;
use serde_json::Value;

use super::super::{End, Event, brief};
use super::limits::text;

/// Name and subject of what the agent does. `None` for what is not a tool.
pub fn describe(item: &Value) -> Option<(String, String)> {
    let (name, about) = match item["type"].as_str()? {
        "commandExecution" => return Some(("command".to_owned(), text(&item["command"]))),
        "fileChange" => {
            let changes = item["changes"].as_array()?;
            let paths: Vec<_> = changes.iter().filter_map(|c| c["path"].as_str()).collect();
            ("edit".to_owned(), paths.join(", "))
        }
        "mcpToolCall" => (text(&item["server"]), text(&item["tool"])),
        "webSearch" => ("web".to_owned(), text(&item["query"])),
        _ => return None,
    };
    Some((name, brief(&about)))
}

pub fn completed_tool(item: &Value, routed: bool) -> Option<Event> {
    let kind = item["type"].as_str()?;
    if kind != "commandExecution" {
        describe(item)?;
    }
    let outcome = match item["status"].as_str() {
        Some("failed" | "cancelled" | "interrupted") => Outcome::Failed,
        _ if item["exitCode"].as_i64().is_some_and(|n| n != 0)
            || item["result"]["isError"] == true =>
        {
            Outcome::Failed
        }
        Some("declined") => Outcome::Refused,
        Some("completed") => Outcome::Done,
        _ if routed && kind != "webSearch" => Outcome::Failed,
        _ => Outcome::Done,
    };
    // App-server v2 exposes merged output, without a way to identify stderr.
    let output = if kind == "commandExecution" && outcome == Outcome::Failed {
        item["aggregatedOutput"]
            .as_str()
            .and_then(CommandOutput::failed)
    } else {
        None
    };
    Some(Event::ToolEnded {
        id: text(&item["id"]),
        outcome,
        output,
    })
}

/// `model` is the one it works with. Codex can refuse it as a "bad request", and
/// only the words tell that this was the reason.
pub fn ended(turn: &Value, model: Option<&str>) -> End {
    let error = &turn["error"];
    match turn["status"].as_str() {
        Some("completed") => End::Done,
        Some("interrupted") => End::Stopped,
        _ => {
            let code = match error["codexErrorInfo"].as_str() {
                Some("usageLimitExceeded" | "rateLimitExceeded" | "sessionBudgetExceeded") => {
                    "agent_limit_reached"
                }
                Some("unauthorized") => "agent_signed_out",
                Some("modelNotFound") => "agent_model_refused",
                Some("badRequest" | "other")
                    if model.is_some_and(|model| is_named(&text(&error["message"]), model)) =>
                {
                    "agent_model_refused"
                }
                _ if error["codexErrorInfo"]["httpConnectionFailed"].is_object() => {
                    "agent_unreachable"
                }
                _ => "agent_failed",
            };
            End::failed(code, text(&error["message"]))
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn says_why_it_failed() {
        let turn = |info: Value| json!({ "status": "failed", "error": { "message": "The 'x-1' model is not supported", "codexErrorInfo": info } });
        let code = |info: Value| match ended(&turn(info), Some("x-1")) {
            End::Failed { code, .. } => code,
            _ => "",
        };
        assert_eq!(code(json!("usageLimitExceeded")), "agent_limit_reached");
        assert_eq!(code(json!("unauthorized")), "agent_signed_out");
        assert_eq!(
            code(json!({ "httpConnectionFailed": {} })),
            "agent_unreachable"
        );
        assert_eq!(code(json!("modelNotFound")), "agent_model_refused");
        assert_eq!(code(json!("badRequest")), "agent_model_refused");
        assert_eq!(code(json!("serverOverloaded")), "agent_failed");
    }
}
