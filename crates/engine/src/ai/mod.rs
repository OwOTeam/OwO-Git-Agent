//! Language models behind one interface.
//!
//! Three wire formats cover every provider: Anthropic Messages, OpenAI
//! Responses, and Chat Completions for everybody else (ADR-0003).

mod anthropic;
mod catalog;
mod chat;
mod http;
mod openai;
pub mod reply;
mod sse;

use std::time::Instant;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::mpsc;

pub use catalog::{JsonSupport, PROVIDERS, Protocol, ProviderSpec, find_provider, is_local_url};
pub use http::check_url;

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
}

/// What happens while a reply arrives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Progress {
    /// The model is thinking and has not written anything yet.
    Thinking,
    Text {
        text: String,
    },
}

/// Receives progress. For Go readers: this is the sending end of a channel.
pub type ProgressSender = mpsc::Sender<Progress>;

/// Everything needed to reach one provider.
#[derive(Clone)]
pub struct Connection {
    pub base_url: String,
    pub model: String,
    pub key: Option<String>,
    pub spec: &'static ProviderSpec,
}

/// A model that answers. For Go readers: a trait is an interface that a type
/// implements explicitly.
#[async_trait]
pub trait LanguageModel: Send + Sync {
    /// Sends the request, reports progress, and returns the whole reply.
    async fn ask(&self, request: &Request, progress: &ProgressSender) -> Result<String>;

    /// Names of the models this account can use.
    async fn models(&self) -> Result<Vec<String>>;
}

/// A model that is ready to answer.
pub struct Connected {
    model: Box<dyn LanguageModel>,
    provider: &'static str,
    name: String,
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
    let name = connection.model.clone();
    let model: Box<dyn LanguageModel> = match connection.spec.protocol {
        Protocol::Anthropic => Box::new(anthropic::Anthropic::new(connection)?),
        Protocol::OpenAiResponses => Box::new(openai::OpenAi::new(connection)?),
        Protocol::ChatCompletions => Box::new(chat::ChatCompletions::new(connection)?),
    };
    Ok(Connected {
        model,
        provider,
        name,
    })
}

/// Asks a model and records how it went, without the content.
pub async fn ask(
    model: &Connected,
    request: &Request,
    progress: &ProgressSender,
) -> Result<String> {
    let started = Instant::now();
    let result = model.model.ask(request, progress).await;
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
fn not_empty(text: String) -> Result<String> {
    if text.trim().is_empty() {
        return Err(EngineError::code("ai_empty_reply"));
    }
    Ok(text)
}
