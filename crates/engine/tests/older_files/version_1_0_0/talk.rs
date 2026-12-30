//! Conversations with "Ask AI", and questions between agents.

use serde::{Deserialize, Serialize};

use super::services::Program;
use super::work::{Agent, Outcome, Tokens};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
    pub archived: bool,
    pub messages: Vec<Said>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Said {
    pub speaker: Speaker,
    pub text: String,
    #[serde(default)]
    pub source: Option<Source>,
    #[serde(default)]
    pub used: Vec<Used>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    User,
    Assistant,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolReason {
    pub error: String,
    #[serde(default)]
    pub choices: Vec<String>,
    pub detail: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub provider: String,
    pub model: String,
    pub local: bool,
    pub tokens: Option<Tokens>,
    pub cost: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Used {
    pub tool: String,
    pub about: String,
    pub server: Option<String>,
    pub outcome: Outcome,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForAnswer {
    pub tools: String,
    pub reasons: Vec<Option<ToolReason>>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct History {
    pub asks: Vec<Ask>,
    pub starts: Vec<i64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask {
    pub id: String,
    pub asker: Asker,
    pub agent: Agent,
    pub talk: String,
    pub title: String,
    pub question: String,
    #[serde(default)]
    pub talk_tokens: Option<u64>,
    pub answer: Option<String>,
    pub state: State,
    pub error: Option<String>,
    pub tokens: Option<Tokens>,
    pub payer: PayerView,
    pub cost: Option<u64>,
    pub started_at: String,
    pub ended_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Running,
    Done,
    Stopped,
    Failed,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asker {
    pub connection: String,
    pub name: Option<String>,
    pub agent: Option<Program>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PayerView {
    Subscription,
    Metered,
    Unknown,
}
