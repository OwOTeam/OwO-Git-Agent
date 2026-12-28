//! A tool has three audiences. Only the model gets the whole result, the user
//! gets an explanation and the log gets only names from a fixed vocabulary.

use std::time::Instant;

use owo_git_domain::hidden::revealed;
use owo_git_domain::redact::Masked;
use owo_git_domain::task::Outcome as Ending;

use super::super::tools::{TOOLS, explain};
use super::looks::LOOKS;
use crate::ai::ToolReason;
use crate::error::{EngineError, Result};

pub(super) const PROPOSE: &str = "propose_git";

pub(super) struct Finished {
    pub text: String,
    pub about: Option<String>,
    pub outcome: Ending,
    pub reason: Option<ToolReason>,
}

pub(super) fn finish(
    tool: &'static str,
    start: Instant,
    result: Result<(String, Option<String>)>,
) -> Result<Finished> {
    let code = result.as_ref().err().map_or("", |error| error.code);
    let outcome = match code {
        "" => Ending::Done,
        "ai_sensitive_file" | "ai_user_declined" => Ending::Refused,
        _ => Ending::Failed,
    };
    let ms = start.elapsed().as_millis() as u64;
    tracing::info!(tool, ?outcome, code, ms, "chat tool");
    let (text, about, reason) = match result {
        Err(error) if error.code == "cancelled" => return Err(error),
        Err(error) => {
            let text = for_model(&error, tool);
            let detail =
                (tool == "mcp" && matches!(code, "ai_tool_failed" | "mcp_failed")).then(|| {
                    revealed(&Masked::default().mask(&error.detail))
                        .chars()
                        .take(300)
                        .collect()
                });
            let reason = ToolReason {
                error: code.to_owned(),
                choices: error.choices,
                detail,
            };
            (text, None, Some(reason))
        }
        Ok((text, about)) => (text, about, None),
    };
    Ok(Finished {
        text,
        about,
        outcome,
        reason,
    })
}

/// Never trust a model-supplied name in a log.
pub(super) fn logged_tool(name: &str, server: bool) -> &'static str {
    if server || name.starts_with("mcp_") {
        return "mcp";
    }
    if name == PROPOSE {
        return PROPOSE;
    }
    TOOLS
        .iter()
        .chain(LOOKS)
        .find(|tool| tool.name == name)
        .map_or("unknown", |tool| tool.name)
}

fn for_model(error: &EngineError, tool: &str) -> String {
    let masked = || Masked::default().mask(&error.detail);
    match error.code {
        "ai_command_denied" => format!(
            "This program does not allow this command, the user was not asked: {}",
            masked()
        ),
        "ai_user_declined" | "ai_tool_failed" => masked(),
        _ if tool == "read_file"
            && !matches!(error.code, "ai_sensitive_file" | "ai_ignored_path") =>
        {
            format!(
                "{} Do not repeat this call. Change the path or use find_files first.",
                explain(error)
            )
        }
        _ => explain(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_names_reach_the_log() {
        for name in ["read_file", "project_status", "propose_git"] {
            assert_eq!(logged_tool(name, false), name);
            assert_eq!(logged_tool(name, true), "mcp");
        }
        assert_eq!(logged_tool("mcp_private_server_name", false), "mcp");
        assert_eq!(logged_tool("an argument or path", false), "unknown");
    }
}
