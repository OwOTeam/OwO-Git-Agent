//! Language models behind one interface.
//!
//! Three wire formats cover every provider: Anthropic Messages, OpenAI
//! Responses, and Chat Completions for everybody else (ADR-0003).

mod anthropic;
mod balance;
mod catalog;
mod chat;
pub(crate) mod context_limit;
mod http;
mod openai;
pub(crate) mod relay;
pub mod reply;
mod sse;
mod tools;

use std::time::{Duration, Instant};

use async_trait::async_trait;
use owo_git_domain::chat::{ContextBreakdown, Question, Used};
use owo_git_domain::model::is_passed_on;
use owo_git_domain::task::Outcome as Ending;
use owo_git_domain::usage::Tokens;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::mpsc;

pub use balance::balances;
pub use catalog::{
    CUSTOM, JsonSupport, PROVIDERS, Protocol, ProviderSpec, find_provider, is_local_url,
    is_this_computer,
};
pub use http::{check_url, directly_if_local};
pub use sse::EventReader;
pub use tools::{Call, Outcome, Reply, Round, ToolSpec};

use crate::error::{EngineError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub speaker: Speaker,
    pub text: String,
}

/// How hard the model should think. Providers translate this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effort {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub system: String,
    pub messages: Vec<Message>,
    /// The reply has to match this JSON schema.
    pub schema: Option<Value>,
    pub effort: Effort,
    pub tools: Vec<ToolSpec>,
    /// What the model already did for this answer.
    pub rounds: Vec<Round>,
}

/// Only the explanation suitable for the interface, never the model's full result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolReason {
    pub error: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// One request in a conversation, as counted by the model that answered it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatContext {
    pub provider: String,
    pub model: String,
    pub total: u64,
    pub breakdown: ContextBreakdown,
    /// Messages in the saved conversation, including this answer.
    pub messages: usize,
    pub omitted: usize,
}

/// What happens while a reply arrives.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Progress {
    /// Where this chat actually runs, including models passed on by a local server.
    Model {
        local: bool,
    },
    /// The model is thinking and has not written anything yet.
    Thinking,
    Text {
        text: String,
    },
    /// The last request ended, with or without a count from the model.
    Context {
        context: Option<ChatContext>,
    },
    /// The model begins to use a tool.
    Tool {
        used: Used,
    },
    ToolEnded {
        outcome: Ending,
        #[serde(skip_serializing_if = "Option::is_none")]
        about: Option<String>,
        #[serde(flatten)]
        reason: Option<ToolReason>,
    },
    /// The model waits for the user, see `Workspace::answer_chat`.
    Asks {
        id: String,
        question: Question,
    },
    /// Git has changed something in the project.
    Changed,
}

/// Receives progress. For Go readers: this is the sending end of a channel.
pub type ProgressSender = mpsc::Sender<Progress>;

/// Everything needed to reach one provider.
#[derive(Clone)]
pub struct Connection {
    pub base_url: String,
    pub model: String,
    pub key: Option<String>,
    /// Which of the keys it is, for the records.
    pub key_id: String,
    pub spec: &'static ProviderSpec,
}

/// Nobody should wait for this before every question.
pub(crate) const PATIENCE: Duration = Duration::from_secs(3);

impl Connection {
    /// The model runs on this computer or in the own network. The address and
    /// the name say it without asking anybody.
    pub fn is_local(&self) -> bool {
        is_local_url(&self.base_url) && !is_passed_on(&self.model)
    }

    /// The same, but also asks Ollama. A copy of a model that runs on its
    /// servers can have any name, and the list says where the copy leads.
    pub async fn stays_here(&self) -> bool {
        if !self.is_local() || self.spec.id != "ollama" {
            return self.is_local();
        }
        self.ollama_local().await.unwrap_or(true)
    }

    async fn ollama_local(&self) -> Option<bool> {
        let root = self.base_url.trim_end_matches('/').trim_end_matches("/v1");
        let http = http::Http::new(root, self.key.clone()).ok()?;
        let list = tokio::time::timeout(PATIENCE, http.read("/api/tags"))
            .await
            .ok()?
            .ok()?;
        self.ollama_is_local(&list)
    }

    fn ollama_is_local(&self, list: &Value) -> Option<bool> {
        let whole = format!("{}:latest", self.model);
        let mut found = false;
        let mut malformed = false;
        for one in list["models"].as_array()? {
            if one["name"] == self.model || one["name"] == whole {
                if one["remote_host"]
                    .as_str()
                    .is_some_and(|host| !host.is_empty())
                {
                    return Some(false);
                }
                // Keep looking for a remote alias even after a malformed
                // duplicate. Chat treats an unknown result as local.
                malformed |= !one["remote_host"].is_null() && !one["remote_host"].is_string();
                found = true;
            }
        }
        (found && !malformed).then_some(true)
    }
}

/// What a request took.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bill {
    /// The model may have worked. Only what nobody received or somebody refused
    /// is certain to have cost nothing.
    pub reached: bool,
    /// When the first piece of the answer came.
    pub begun: Option<Instant>,
    /// Set if another model answered than the one that was asked.
    pub model: Option<String>,
    pub tokens: Option<Tokens>,
}

impl Bill {
    /// Something the model has written has arrived.
    fn begin(&mut self) {
        self.begun.get_or_insert_with(Instant::now);
    }
}

/// A model that answers. For Go readers: a trait is an interface that a type
/// implements explicitly.
#[async_trait]
pub trait LanguageModel: Send + Sync {
    /// Sends the request, reports progress, and returns the whole reply. The
    /// bill is filled in as soon as something is known, also if it fails later.
    async fn ask(
        &self,
        request: &Request,
        progress: &ProgressSender,
        bill: &mut Bill,
    ) -> Result<Reply>;

    /// Names of the models this account can use.
    async fn models(&self) -> Result<Vec<String>>;
}

/// A model that is ready to answer.
pub struct Connected {
    model: Box<dyn LanguageModel>,
    pub provider: &'static str,
    pub key_id: String,
    pub name: String,
    /// Runs on this computer or in the own network.
    pub local: bool,
    /// The provider itself, and not another service that speaks its language.
    pub official: bool,
    /// Paid by a plan, so a request costs nothing more.
    pub plan: bool,
}

impl Connected {
    pub async fn models(&self) -> Result<Vec<String>> {
        self.model.models().await
    }
}

pub fn connect(connection: Connection) -> Result<Connected> {
    check_url(&connection.base_url)?;
    if connection.key.is_none() && connection.spec.needs_key {
        return Err(EngineError::code("ai_key_missing"));
    }
    let provider = connection.spec.id;
    let plan = connection.spec.plan;
    let name = connection.model.clone();
    let key_id = connection.key_id.clone();
    let local = connection.is_local();
    let official = same_host(&connection.base_url, connection.spec.base_url);
    let model: Box<dyn LanguageModel> = match connection.spec.protocol {
        Protocol::Anthropic => Box::new(anthropic::Anthropic::new(connection)?),
        Protocol::OpenAiResponses => Box::new(openai::OpenAi::new(connection)?),
        Protocol::ChatCompletions => Box::new(chat::ChatCompletions::new(connection)?),
    };
    Ok(Connected {
        model,
        provider,
        key_id,
        name,
        local,
        official,
        plan,
    })
}

fn same_host(one: &str, other: &str) -> bool {
    let host = |url: &str| reqwest::Url::parse(url).ok()?.host_str().map(str::to_owned);
    host(one).is_some() && host(one) == host(other)
}

/// Asks a model and logs how it went, without the content.
pub async fn ask(
    model: &Connected,
    request: &Request,
    progress: &ProgressSender,
    bill: &mut Bill,
) -> Result<Reply> {
    let started = Instant::now();
    let result = model.model.ask(request, progress, bill).await;
    tracing::info!(
        provider = model.provider,
        model = %model.name,
        milliseconds = started.elapsed().as_millis() as u64,
        code = result.as_ref().err().map(|error| error.code),
        "model"
    );
    result
}

/// Reports progress. When nobody listens any more, the request is dropped,
/// which closes the connection and stops the cost.
async fn report(progress: &ProgressSender, event: Progress) -> Result<()> {
    progress
        .send(event)
        .await
        .map_err(|_| EngineError::code("cancelled"))
}

/// An empty reply would look like success in the interface.
fn not_empty(reply: Reply) -> Result<Reply> {
    if reply.text.trim().is_empty() && reply.calls.is_empty() {
        return Err(EngineError::code("ai_empty_reply"));
    }
    Ok(reply)
}
