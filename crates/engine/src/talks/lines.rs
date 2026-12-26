//! The lines Claude Code writes, reduced to what the board needs.

use std::path::PathBuf;

use owo_git_domain::board::trash::Cause;
use owo_git_domain::diff::fingerprint;
use owo_git_domain::work::changes::may_change;
use serde::Deserialize;
use serde_json::Value;

/// The parts of a line the board needs. Everything else is skipped.
#[derive(Deserialize)]
pub(super) struct Line {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(default)]
    pub timestamp: String,
    #[serde(default)]
    pub cwd: Option<PathBuf>,
    #[serde(default, rename = "isSidechain")]
    pub side: bool,
    #[serde(default, rename = "isMeta")]
    pub meta: bool,
    #[serde(default, rename = "isCompactSummary")]
    pub compact: bool,
    #[serde(default)]
    pub origin: Value,
    #[serde(default)]
    pub message: Option<Message>,
    #[serde(default, rename = "customTitle")]
    pub custom_title: Option<String>,
    #[serde(default, rename = "aiTitle")]
    pub ai_title: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    /// Written by the program instead of an answer, with the kind of error.
    #[serde(default, rename = "isApiErrorMessage")]
    pub failed: bool,
    #[serde(default)]
    pub error: Value,
}

#[derive(Deserialize)]
pub(super) struct Message {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub content: Content,
    #[serde(default)]
    pub stop_reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Content {
    Text(String),
    Blocks(Vec<Block>),
}

impl Content {
    /// Everything that was written, without the results of tools.
    pub fn text(&self) -> String {
        match self {
            Content::Text(text) => text.clone(),
            Content::Blocks(blocks) => {
                let texts = blocks.iter().filter_map(|block| block.text.as_deref());
                texts.collect::<Vec<_>>().join("\n")
            }
        }
    }
}

impl Default for Content {
    fn default() -> Self {
        Content::Blocks(Vec::new())
    }
}

#[derive(Deserialize)]
pub(super) struct Block {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub input: Option<Value>,
}

/// Whether a line can be of interest, without parsing it: copies of requests
/// alone can be most of a file.
pub(super) fn is_useful(line: &str) -> bool {
    match line.strip_prefix("{\"type\":\"") {
        Some(rest) => matches!(
            rest.split('"').next(),
            Some("user" | "assistant" | "custom-title" | "ai-title" | "summary")
        ),
        None => !line.contains("\"type\":\"tool_result\""),
    }
}

impl Line {
    pub fn trouble(&self) -> Cause {
        trouble(&self.error)
    }
}

/// The id of an error in place of an answer. Nobody says that its own is there
/// only once, but together with its time, only a copy has the same.
pub(super) fn id_of_error(id: &str, at: &str) -> String {
    format!("{id} {at}")
}

/// The names of errors as the Agent SDK documents them.
pub(super) fn trouble(error: &Value) -> Cause {
    match error.as_str() {
        Some("rate_limit" | "billing_error") => Cause::Limit,
        Some("authentication_failed" | "oauth_org_not_allowed") => Cause::Login,
        _ => Cause::Failed,
    }
}

impl Message {
    /// Words that the program put in place of an answer.
    pub fn is_synthetic(&self) -> bool {
        self.model.as_deref() == Some("<synthetic>")
    }

    /// Whether a tool in it may have changed a file or made a commit.
    pub fn may_change(&self) -> bool {
        let Content::Blocks(blocks) = &self.content else {
            return false;
        };
        blocks.iter().any(|block| {
            let command = block
                .input
                .as_ref()
                .and_then(|input| input["command"].as_str());
            let tool = block.name.as_deref().unwrap_or_default();
            block.kind == "tool_use" && may_change(tool, command.unwrap_or_default())
        })
    }

    /// What a message has in common with its copy in another conversation. Nothing
    /// if the agent only thought. `request` is what it answers.
    pub fn sign(&self, request: &str) -> Option<String> {
        let own = |words: &str| self.id.clone().unwrap_or_else(|| signed(request, words));
        let blocks = match &self.content {
            Content::Text(text) => return (!text.is_empty()).then(|| own(text)),
            Content::Blocks(blocks) => blocks,
        };
        blocks.iter().find_map(|block| {
            let text = block.text.as_deref().unwrap_or_default().trim();
            match block.kind.as_str() {
                "text" if !text.is_empty() => Some(own(text)),
                "tool_use" => {
                    let input = block.input.as_ref().map(ToString::to_string);
                    Some(own(&input.unwrap_or_default()))
                }
                _ => None,
            }
        })
    }
}

/// Tells an answer without an id from others. "Done." alone would be the same in
/// two conversations that have nothing to do with each other.
pub(super) fn signed(request: &str, words: &str) -> String {
    fingerprint(format!("{request}\n{}", words.trim()).as_bytes())
}
