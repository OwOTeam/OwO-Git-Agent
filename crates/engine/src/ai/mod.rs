//! Language models behind one interface.
//!
//! Three wire formats cover every provider: Anthropic Messages, OpenAI
//! Responses, and Chat Completions for everybody else (ADR-0003).

mod anthropic;
mod balance;
mod catalog;
mod chat;
mod http;
mod openai;
pub mod reply;
mod sse;
mod tools;

use std::time::Instant;

use async_trait::async_trait;
use owo_git_domain::chat::{Question, Used};
use owo_git_domain::task::Outcome as Ending;
use owo_git_domain::usage::Tokens;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::mpsc;

pub use balance::balances;
pub use catalog::{JsonSupport, PROVIDERS, Protocol, ProviderSpec, find_provider, is_local_url};
pub use http::check_url;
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

/// What happens while a reply arrives.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Progress {
    /// The model is thinking and has not written anything yet.
    Thinking,
    Text {
        text: String,
    },
    /// The model begins to use a tool.
    Tool {
        used: Used,
    },
    ToolEnded {
        outcome: Ending,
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

/// What a request took.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bill {
    /// The model began to work.
    pub reached: bool,
    /// Set if another model answered than the one that was asked.
    pub model: Option<String>,
    pub tokens: Option<Tokens>,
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
    let local = is_local_url(&connection.base_url);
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
