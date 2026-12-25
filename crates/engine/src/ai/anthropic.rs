//! Claude through the official SDK.

use anthropic::types::beta::messages::{
    BetaCacheControl, BetaContentBlock, BetaContentBlockParam, BetaEffortLevel, BetaFallbacksParam,
    BetaJsonOutputFormat, BetaMessageParam, BetaMessageStreamEvent, BetaOutputConfig,
    BetaStopReason, BetaTool, BetaToolInputSchema, BetaToolResultBlockParam, BetaUsage,
    MessageCreateParams,
};
use anthropic::types::models::ModelListParams;
use anthropic::{ApiErrorKind, CallError, Client, StreamError};
use async_trait::async_trait;
use owo_git_domain::prices::is_model;
use owo_git_domain::usage::Tokens;

use super::catalog::is_local_url;
use super::http::status_error;
use super::{
    Bill, Call, Connection, Effort, LanguageModel, Progress, ProgressSender, Reply, Request,
    Speaker, not_empty, report,
};
use crate::error::{EngineError, Result};

const OFFICIAL: &str = "https://api.anthropic.com";
/// Only a limit. Unused tokens cost nothing.
const MAX_TOKENS: i64 = 64_000;

pub struct Anthropic {
    client: Client,
    model: String,
    /// Talks to Anthropic itself and not to a compatible gateway, which may
    /// not know the newer fields.
    official: bool,
}

impl Anthropic {
    pub fn new(connection: Connection) -> Result<Self> {
        let base_url = connection.base_url.trim_end_matches('/').to_owned();
        let official = base_url == OFFICIAL;
        let mut client = Client::builder()
            .api_key(connection.key.unwrap_or_default())
            .base_url(base_url);
        if is_local_url(&connection.base_url) {
            // See `http::directly_if_local`.
            client = client.no_proxy();
        }
        let client = client
            .build()
            .map_err(|error| EngineError::new("ai_bad_request", error.to_string()))?;
        Ok(Anthropic {
            client,
            model: connection.model,
            official,
        })
    }

    fn params(&self, request: &Request) -> MessageCreateParams {
        let mut messages: Vec<BetaMessageParam> = request
            .messages
            .iter()
            .map(|message| match message.speaker {
                Speaker::User => BetaMessageParam::user(message.text.as_str()),
                Speaker::Assistant => BetaMessageParam::assistant(message.text.as_str()),
            })
            .collect();
        for round in &request.rounds {
            messages.push(BetaMessageParam::from_raw(round.said.clone()));
            let results = round.outcomes.iter().map(|outcome| {
                let result = BetaToolResultBlockParam::new(outcome.id.as_str());
                let result = result
                    .content(outcome.text.as_str())
                    .is_error(outcome.failed);
                BetaContentBlockParam::from(result)
            });
            // All in one message, or the model stops asking for several at once.
            messages.push(BetaMessageParam::user(results.collect::<Vec<_>>()));
        }
        let mut params = MessageCreateParams::new(self.model.as_str(), messages, MAX_TOKENS);
        for tool in &request.tools {
            let schema = BetaToolInputSchema::from_raw(tool.schema.clone());
            let tool = BetaTool::new(tool.name.as_str(), schema).description(tool.about.as_str());
            params = params.add_tool(tool);
        }
        let mut system = request.system.clone();
        if !self.official {
            if let Some(schema) = &request.schema {
                system.push_str(&format!(
                    "\nReply with one JSON object that matches this JSON schema, and nothing else:\n{schema}"
                ));
            }
            return params.system(system);
        }
        let mut output = BetaOutputConfig::new();
        if knows_effort(&self.model) {
            output = output.effort(match request.effort {
                Effort::Low => BetaEffortLevel::Low,
                Effort::Medium => BetaEffortLevel::Medium,
                Effort::High => BetaEffortLevel::High,
            });
        }
        if let Some(schema) = &request.schema {
            output = output.format(BetaJsonOutputFormat::new(schema.clone()));
        }
        params = params.system(system).output_config(output);
        if !request.tools.is_empty() {
            // Every round sends everything before it again, which is much
            // cheaper from the cache.
            params = params.cache_control(BetaCacheControl::ephemeral());
        }
        if has_fallback(&self.model) {
            // If a safety filter declines harmless code, another Claude model
            // answers instead of nobody.
            params = params
                .add_beta("server-side-fallback-2026-07-01")
                .fallbacks(BetaFallbacksParam::Default);
        }
        params
    }
}

fn knows_effort(model: &str) -> bool {
    !(model.contains("haiku-4") || model.contains("sonnet-4-5") || model.contains("claude-3"))
}

fn has_fallback(model: &str) -> bool {
    [
        "claude-opus-5",
        "claude-sonnet-5-5",
        "claude-sonnet-5-6",
        "claude-fable-5",
    ]
    .iter()
    .any(|name| model.starts_with(name))
}

#[async_trait]
impl LanguageModel for Anthropic {
    async fn ask(
        &self,
        request: &Request,
        progress: &ProgressSender,
        bill: &mut Bill,
    ) -> Result<Reply> {
        let messages = self.client.beta().messages();
        let call = messages.create_stream(self.params(request)).accumulate();
        let answer = call.await;
        bill.reached = answer.as_ref().err().is_none_or(may_have_worked);
        let mut stream = answer.map_err(call_error)?;
        report(progress, Progress::Thinking).await?;
        while let Some(event) = stream.try_next().await.map_err(stream_error)? {
            if matches!(event, BetaMessageStreamEvent::ContentBlockStart(_)) {
                bill.begin();
            }
            if let Some(text) = event.text_delta() {
                let text = text.to_owned();
                report(progress, Progress::Text { text }).await?;
            }
        }
        let mut message = stream.final_message().await.map_err(stream_error)?;
        bill.tokens = Some(tokens(&message.usage));
        // The one that was asked may have declined, see `has_fallback`.
        let answered: &str = message.model.as_ref();
        if !is_model(answered, &self.model) {
            bill.model = Some(answered.to_owned());
        }
        // Another model has taken over: what came before belongs to the first
        // one. It can neither be carried out nor sent back.
        if let Some(at) = message
            .content
            .iter()
            .rposition(|block| block.kind() == "fallback")
        {
            let mut index = 0;
            message.content.retain(|block| {
                index += 1;
                index > at || !matches!(block.kind(), "thinking" | "redacted_thinking" | "tool_use")
            });
        }
        // Empty texts are refused when they are sent back.
        message
            .content
            .retain(|block| !matches!(block, BetaContentBlock::Text(text) if text.text.is_empty()));
        match message.stop_reason {
            Some(BetaStopReason::Refusal) => Err(EngineError::code("ai_refused")),
            Some(BetaStopReason::MaxTokens) => Err(EngineError::code("ai_reply_cut")),
            Some(BetaStopReason::EndTurn | BetaStopReason::StopSequence) => not_empty(Reply {
                text: message.text(),
                ..Reply::default()
            }),
            Some(BetaStopReason::ToolUse) => {
                let calls = message.tool_uses().map(|call| Call {
                    id: call.id.clone(),
                    name: call.name.clone(),
                    input: call.input.is_object().then(|| call.input.clone()),
                });
                let calls = calls.collect();
                let text = message.text();
                let said = serde_json::to_value(BetaMessageParam::from(message));
                not_empty(Reply {
                    text,
                    calls,
                    said: said.unwrap_or_default(),
                })
            }
            other => Err(EngineError::new("ai_interrupted", format!("{other:?}"))),
        }
    }

    async fn models(&self) -> Result<Vec<String>> {
        let mut pager = self
            .client
            .models()
            .list(ModelListParams::new())
            .auto_pager();
        let mut names = Vec::new();
        while let Some(model) = pager.try_next().await.map_err(call_error)? {
            names.push(model.id);
        }
        Ok(names)
    }
}

/// `input_tokens` is only what did not come from the cache.
fn tokens(usage: &BetaUsage) -> Tokens {
    let count = |number: Option<i64>| u64::try_from(number.unwrap_or(0)).unwrap_or(0);
    Tokens {
        input: count(Some(usage.input_tokens)),
        cached: count(usage.cache_read_input_tokens),
        cache_write: count(usage.cache_creation_input_tokens),
        output: count(Some(usage.output_tokens)),
    }
}

/// As in `http::Failed`.
fn may_have_worked(error: &CallError) -> bool {
    match error {
        CallError::Api(api) => !api.status().is_client_error(),
        CallError::Timeout(timeout) => !timeout.is_connect(),
        CallError::Connection(lost) => !lost.is_connect(),
        CallError::Request(_) => false,
        _ => true,
    }
}

fn call_error(error: CallError) -> EngineError {
    match &error {
        CallError::Api(api) => {
            let text = api.message().unwrap_or_default();
            status_error(api.status().as_u16(), text)
        }
        CallError::Timeout(_) => EngineError::new("ai_timeout", error.to_string()),
        CallError::Connection(_) => EngineError::new("ai_unreachable", error.to_string()),
        _ => EngineError::new("ai_bad_request", error.to_string()),
    }
}

fn stream_error(error: StreamError) -> EngineError {
    let code = match &error {
        StreamError::Event(event) if event.kind() == ApiErrorKind::RateLimit => "ai_rate_limited",
        StreamError::Event(_) => "ai_unavailable",
        StreamError::Timeout(_) => "ai_timeout",
        _ => "ai_interrupted",
    };
    EngineError::new(code, error.to_string())
}
