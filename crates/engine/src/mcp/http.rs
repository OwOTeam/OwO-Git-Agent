//! Messages over HTTP: each one is a request of its own.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::{Client, Response, StatusCode};
use serde_json::Value;

use super::{Extra, Wire};
use crate::ai::{EventReader, check_url, directly_if_local};
use crate::error::{EngineError, Result};

const CONNECT: Duration = Duration::from_secs(15);
const SESSION: &str = "Mcp-Session-Id";
const MOST_BYTES: usize = 8_000_000;

pub struct Post {
    client: Client,
    url: String,
    /// What the user has filled in, such as a token.
    own: HeaderMap,
    /// Older servers give the conversation a name.
    session: Mutex<Option<String>>,
}

impl Post {
    pub fn new(url: &str, headers: &[(String, String)]) -> Result<Self> {
        check_url(url).map_err(|error| EngineError::new("mcp_bad_address", error.detail))?;
        let client = directly_if_local(Client::builder(), url)
            .connect_timeout(CONNECT)
            // A redirect could carry the token to another host.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(unreachable)?;
        Ok(Post {
            client,
            url: url.to_owned(),
            own: own(headers)?,
            session: Mutex::default(),
        })
    }

    async fn post(&self, message: &Value, extra: Extra) -> Result<Response> {
        let mut request = self
            .client
            .post(&self.url)
            .headers(self.own.clone())
            .header("Accept", "application/json, text/event-stream")
            .json(message);
        // The first message of the older way does not have a version yet.
        if message["method"] != "initialize"
            && let Some(version) = extra.version
        {
            request = request.header("MCP-Protocol-Version", version);
        }
        for (name, value) in extra.headers {
            request = request.header(name, value);
        }
        if let Some(session) = self.session() {
            request = request.header(SESSION, session);
        }
        let response = request.send().await.map_err(unreachable)?;
        if let Some(name) = response.headers().get(SESSION)
            && let Ok(name) = name.to_str()
        {
            let mut session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
            *session = Some(name.to_owned());
        }
        Ok(response)
    }

    fn session(&self) -> Option<String> {
        let session = self.session.lock();
        session.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

#[async_trait]
impl Wire for Post {
    async fn send(&self, message: Value, extra: Extra) -> Result<Value> {
        let id = message["id"].clone();
        let mut response = self.post(&message, extra).await?;
        let status = response.status();
        if status == StatusCode::UNAUTHORIZED && self.own.is_empty() {
            return Err(EngineError::new("mcp_sign_in", status.to_string()));
        }
        if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
            return Err(EngineError::new("mcp_refused", status.to_string()));
        }
        if status == StatusCode::NOT_FOUND && self.session().is_some() {
            // The caller begins a new conversation.
            return Err(EngineError::new("mcp_unreachable", status.to_string()));
        }
        let kind = response.headers().get(reqwest::header::CONTENT_TYPE);
        let kind = kind.and_then(|kind| kind.to_str().ok()).unwrap_or_default();
        if !kind.starts_with("text/event-stream") {
            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(unreachable)? {
                bytes.extend_from_slice(&chunk);
                if bytes.len() > MOST_BYTES {
                    return Err(EngineError::new("mcp_failed", "The answer is too long."));
                }
            }
            return match serde_json::from_slice::<Value>(&bytes) {
                Ok(answer) if answer.is_object() => Ok(answer),
                _ => Err(EngineError::new("mcp_failed", status.to_string())),
            };
        }
        let mut reader = EventReader::default();
        let mut length = 0;
        loop {
            let chunk = response.chunk().await.map_err(unreachable)?;
            let Some(chunk) = chunk else {
                let last = reader.finish();
                let last = last.and_then(|event| answer_to(&id, &event));
                return last.ok_or_else(|| EngineError::new("mcp_failed", "no answer"));
            };
            length += chunk.len();
            if length > MOST_BYTES {
                return Err(EngineError::new("mcp_failed", "The answer is too long."));
            }
            for event in reader.push(&chunk) {
                if let Some(answer) = answer_to(&id, &event) {
                    return Ok(answer);
                }
            }
        }
    }

    async fn notify(&self, message: Value, extra: Extra) -> Result<()> {
        self.post(&message, extra).await.map(drop)
    }
}

/// Only the name of a wrong one is said, never what is in it.
fn own(headers: &[(String, String)]) -> Result<HeaderMap> {
    let mut own = HeaderMap::new();
    for (name, value) in headers {
        let wrong = || EngineError::new("mcp_setting_invalid", name.clone());
        let key = HeaderName::from_bytes(name.as_bytes()).map_err(|_| wrong())?;
        let mut value = HeaderValue::from_str(value).map_err(|_| wrong())?;
        value.set_sensitive(true);
        own.insert(key, value);
    }
    Ok(own)
}

/// Reports about the progress come on the same way.
fn answer_to(id: &Value, event: &str) -> Option<Value> {
    let message: Value = serde_json::from_str(event).ok()?;
    let is_answer = message.get("result").is_some() || message.get("error").is_some();
    (is_answer && message["id"] == *id).then_some(message)
}

/// The address is removed: it may contain something private.
fn unreachable(error: reqwest::Error) -> EngineError {
    EngineError::new("mcp_unreachable", error.without_url().to_string())
}
