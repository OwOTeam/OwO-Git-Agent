//! Shared HTTP code of the two OpenAI formats.

use std::time::Duration;

use reqwest::{Client, ClientBuilder, RequestBuilder, Response, StatusCode, Url};
use serde_json::Value;

use super::Bill;
use super::catalog::is_local_url;
use super::sse::EventReader;
use crate::error::{EngineError, Result};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Longest silence. Models may think for minutes, and local models first load.
const READ_TIMEOUT: Duration = Duration::from_secs(600);

/// A key must not travel unencrypted across the internet.
pub fn check_url(url: &str) -> Result<()> {
    let parsed = Url::parse(url).map_err(|_| EngineError::new("ai_bad_url", url))?;
    match parsed.scheme() {
        "https" => Ok(()),
        "http" if is_local_url(url) => Ok(()),
        "http" => Err(EngineError::new("ai_insecure_url", url)),
        _ => Err(EngineError::new("ai_bad_url", url)),
    }
}

/// A proxy in the settings of the system would read everything that is meant to
/// stay on this computer or in the own network, and often cannot reach it.
pub fn directly_if_local(client: ClientBuilder, url: &str) -> ClientBuilder {
    match is_local_url(url) {
        true => client.no_proxy(),
        false => client,
    }
}

pub struct Http {
    client: Client,
    base_url: String,
    key: Option<String>,
}

impl Http {
    pub fn new(base_url: &str, key: Option<String>) -> Result<Self> {
        let client = directly_if_local(Client::builder(), base_url)
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT)
            // A redirect could carry the key to another host.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(connection_error)?;
        Ok(Http {
            client,
            base_url: base_url.trim_end_matches('/').to_owned(),
            key,
        })
    }

    /// Posts the request and passes on each event of the answer. The bill says
    /// whether the model may have worked.
    pub async fn stream(&self, path: &str, body: &Value, bill: &mut Bill) -> Result<EventStream> {
        let request = self.client.post(self.url(path)).json(body);
        let answer = self.answer(request).await;
        bill.reached = answer.as_ref().err().is_none_or(|failed| failed.worked);
        Ok(EventStream {
            response: answer.map_err(|failed| failed.error)?,
            reader: Some(EventReader::default()),
            waiting: Vec::new().into_iter(),
        })
    }

    /// Model names from the list every OpenAI-compatible server offers.
    pub async fn models(&self) -> Result<Vec<String>> {
        let response = self.send(self.client.get(self.url("/models"))).await?;
        let list: Value = response.json().await.map_err(connection_error)?;
        let items = list["data"].as_array().cloned().unwrap_or_default();
        let mut names: Vec<String> = items
            .iter()
            .filter_map(|item| item["id"].as_str())
            .map(str::to_owned)
            .collect();
        names.sort();
        Ok(names)
    }

    pub async fn read(&self, path: &str) -> Result<Value> {
        let response = self.send(self.client.get(self.url(path))).await?;
        response.json().await.map_err(connection_error)
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    async fn send(&self, request: RequestBuilder) -> Result<Response> {
        self.answer(request).await.map_err(|failed| failed.error)
    }

    async fn answer(&self, mut request: RequestBuilder) -> std::result::Result<Response, Failed> {
        if let Some(key) = &self.key {
            request = request.bearer_auth(key);
        }
        let response = request.send().await.map_err(|error| Failed {
            worked: !error.is_connect(),
            error: connection_error(error),
        })?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        let body = response.text().await.unwrap_or_default();
        let parsed: Value = serde_json::from_str(&body).unwrap_or_default();
        let of_plan = plan_error(parsed["error"]["code"].as_str().unwrap_or_default());
        let usual = || status_error(status.as_u16(), &error_text(&body, status));
        Err(Failed {
            worked: status.is_server_error(),
            error: of_plan.unwrap_or_else(usual),
        })
    }
}

/// A request without an answer.
struct Failed {
    error: EngineError,
    /// The model may have begun: the server broke off, or was silent for too
    /// long. Not if nobody was there, or if the request was refused.
    worked: bool,
}

pub struct EventStream {
    response: Response,
    /// `None` once the server closed the connection.
    reader: Option<EventReader>,
    waiting: std::vec::IntoIter<String>,
}

impl EventStream {
    /// The next event, or `None` at the end.
    pub async fn next(&mut self) -> Result<Option<Value>> {
        loop {
            if let Some(data) = self.waiting.next() {
                // The end marker of Chat Completions, and keep-alive lines.
                let Ok(event) = serde_json::from_str(&data) else {
                    continue;
                };
                return Ok(Some(event));
            }
            let Some(reader) = &mut self.reader else {
                return Ok(None);
            };
            let events = match self.response.chunk().await.map_err(connection_error)? {
                Some(chunk) => reader.push(&chunk),
                None => {
                    let last = self.reader.take().and_then(EventReader::finish);
                    last.into_iter().collect()
                }
            };
            self.waiting = events.into_iter();
        }
    }
}

/// Problems with a plan of ChatGPT have names of their own.
pub fn plan_error(code: &str) -> Option<EngineError> {
    let known = match code {
        "subscription_sharing_usage_limit_exceeded" => "chatgpt_limit",
        "subscription_sharing_user_not_eligible"
        | "subscription_sharing_route_not_supported"
        | "chatpass_v2_scope_not_authorized"
        | "chatpass_v2_invalid_authorization_context" => "chatgpt_not_eligible",
        "subscription_sharing_invalid_user" => "chatgpt_signed_out",
        "subscription_sharing_usage_unavailable" | "subscription_sharing_user_unavailable" => {
            "ai_unavailable"
        }
        "subscription_sharing_unsupported_capability" => "ai_bad_request",
        _ => return None,
    };
    Some(EngineError::new(known, code))
}

/// One code per situation the user can do something about.
pub fn status_error(status: u16, text: &str) -> EngineError {
    let code = match status {
        401 | 403 => "ai_key_rejected",
        402 => "ai_no_credit",
        404 => "ai_not_found",
        413 => "ai_too_long",
        429 => "ai_rate_limited",
        500.. => "ai_unavailable",
        _ => "ai_bad_request",
    };
    EngineError::new(code, text)
}

/// Finds the message in the usual shapes of an error body.
fn error_text(body: &str, status: StatusCode) -> String {
    let parsed: Value = serde_json::from_str(body).unwrap_or_default();
    let message = parsed["error"]["message"]
        .as_str()
        .or(parsed["error"].as_str())
        .or(parsed["message"].as_str())
        .or(parsed["detail"].as_str());
    match message {
        Some(message) => message.to_owned(),
        None if body.is_empty() => status.to_string(),
        None => body.chars().take(500).collect(),
    }
}

/// The address is removed: it may contain something private.
fn connection_error(error: reqwest::Error) -> EngineError {
    let code = if error.is_timeout() {
        "ai_timeout"
    } else {
        "ai_unreachable"
    };
    EngineError::new(code, error.without_url().to_string())
}
