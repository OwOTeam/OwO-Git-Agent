//! Shared HTTP code of the two OpenAI formats.

use std::time::Duration;

use reqwest::{Client, ClientBuilder, RequestBuilder, Response, StatusCode, Url};
use serde_json::Value;

use super::Bill;
use super::catalog::{is_local_url, is_this_computer};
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
    anthropic: bool,
}

impl Http {
    pub fn new(base_url: &str, key: Option<String>) -> Result<Self> {
        let mut builder = directly_if_local(Client::builder(), base_url);
        // Keep loopback names on this machine even with a custom DNS resolver.
        if is_this_computer(base_url)
            && let Ok(url) = Url::parse(base_url)
            && let Some(name) = url.domain()
        {
            builder = builder.resolve_to_addrs(
                name,
                &[
                    std::net::SocketAddr::from(([127, 0, 0, 1], 0)),
                    std::net::SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, 0)),
                ],
            );
        }
        let client = builder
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
            anthropic: false,
        })
    }

    /// Posts the request and passes on each event of the answer. The bill says
    /// whether the model may have worked.
    pub async fn stream(&self, path: &str, body: &Value, bill: &mut Bill) -> Result<EventStream> {
        let request = self.client.post(self.url(path)).json(body);
        self.open(request, bill, false).await
    }

    pub(super) async fn relay(
        &self,
        path: &str,
        body: &Value,
        bill: &mut Bill,
    ) -> Result<EventStream> {
        let request = self.client.post(self.url(path)).json(body);
        self.open(request, bill, true).await
    }

    /// Only these two incoming headers can reach the provider. The caller
    /// authenticated to us with a bearer word, never with the provider's key.
    pub(super) async fn messages(
        &self,
        count: bool,
        headers: &reqwest::header::HeaderMap,
        body: Vec<u8>,
        bill: &mut Bill,
    ) -> Result<Response> {
        let path = if count {
            "/v1/messages/count_tokens"
        } else {
            "/v1/messages"
        };
        let mut request = self
            .client
            .post(self.url(path))
            .header("content-type", "application/json")
            .body(body);
        for name in ["anthropic-version", "anthropic-beta"] {
            for value in headers.get_all(name) {
                request = request.header(name, value);
            }
        }
        if !headers.contains_key("anthropic-version") {
            request = request.header("anthropic-version", "2023-06-01");
        }
        bill.reached = true;
        let result = self.answer(request, true).await;
        bill.reached = result.as_ref().err().is_none_or(|failed| failed.worked);
        result.map_err(|failed| failed.error)
    }

    pub(super) fn anthropic(mut self) -> Self {
        self.anthropic = true;
        self
    }

    async fn open(
        &self,
        request: RequestBuilder,
        bill: &mut Bill,
        private: bool,
    ) -> Result<EventStream> {
        let answer = self.answer(request, private).await;
        bill.reached = answer.as_ref().err().is_none_or(|failed| failed.worked);
        Ok(EventStream {
            response: answer.map_err(|failed| failed.error)?,
            remaining: private.then_some(64 * 1024 * 1024),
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

    pub(super) async fn metadata(&self, path: &str, body: Option<Value>) -> Result<Value> {
        let request = match body {
            Some(body) => self.client.post(self.url(path)).json(&body),
            None => self.client.get(self.url(path)),
        };
        self.metadata_reply(request).await
    }

    pub(super) async fn model_metadata(&self, model: &str) -> Option<Value> {
        let mut url = Url::parse(&self.url("/v1/models")).ok()?;
        url.path_segments_mut().ok()?.push(model);
        self.metadata_reply(self.client.get(url)).await.ok()
    }

    async fn metadata_reply(&self, request: RequestBuilder) -> Result<Value> {
        let request = if self.anthropic {
            request.header("anthropic-version", "2023-06-01")
        } else {
            request
        };
        let response = self
            .answer(request, true)
            .await
            .map_err(|failed| failed.error)?;
        response
            .json()
            .await
            .map_err(|_| EngineError::code("ai_bad_reply"))
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    async fn send(&self, request: RequestBuilder) -> Result<Response> {
        self.answer(request, false)
            .await
            .map_err(|failed| failed.error)
    }

    async fn answer(
        &self,
        mut request: RequestBuilder,
        private: bool,
    ) -> std::result::Result<Response, Failed> {
        if let Some(key) = &self.key {
            if self.anthropic {
                let mut value =
                    reqwest::header::HeaderValue::from_bytes(key.as_bytes()).map_err(|_| {
                        Failed {
                            worked: false,
                            error: EngineError::code("ai_key_rejected"),
                        }
                    })?;
                value.set_sensitive(true);
                request = request.header("x-api-key", value);
            } else {
                request = request.bearer_auth(key);
            }
        }
        let response = request.send().await.map_err(|error| Failed {
            worked: !error.is_connect(),
            error: connection_error(error),
        })?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        if private {
            // Error pages can echo the question, the headers and even the key.
            let delay = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok()?.parse::<u32>().ok());
            return Err(Failed {
                worked: status.is_server_error() && status.as_u16() != 503,
                error: status_error(
                    status.as_u16(),
                    &delay.map(|n| n.to_string()).unwrap_or_default(),
                ),
            });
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
    // A task provider cannot keep growing a partial event or tool input forever.
    remaining: Option<usize>,
    /// `None` once the server closed the connection.
    reader: Option<EventReader>,
    waiting: std::vec::IntoIter<String>,
}

impl EventStream {
    /// The next event, or `None` at the end.
    pub async fn next(&mut self) -> Result<Option<Value>> {
        while let Some(data) = self.data().await? {
            if let Ok(event) = serde_json::from_str(&data) {
                return Ok(Some(event));
            }
        }
        Ok(None)
    }

    // The relay must distinguish [DONE], invalid JSON and a closed socket.
    pub(super) async fn data(&mut self) -> Result<Option<String>> {
        loop {
            if let Some(data) = self.waiting.next() {
                return Ok(Some(data));
            }
            let Some(reader) = &mut self.reader else {
                return Ok(None);
            };
            let events = match self.response.chunk().await.map_err(connection_error)? {
                Some(chunk) => {
                    if let Some(remaining) = &mut self.remaining {
                        *remaining = remaining
                            .checked_sub(chunk.len())
                            .ok_or_else(|| EngineError::code("ai_reply_cut"))?;
                        reader.strict(&chunk)?
                    } else {
                        reader.push(&chunk)
                    }
                }
                // A partial event at EOF cannot terminate a task successfully.
                None if self.remaining.is_some() => return Ok(None),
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
