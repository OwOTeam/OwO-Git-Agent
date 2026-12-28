//! Read metadata only at the configured provider, never from a model catalog.
use super::{Connection, Http};
use crate::ai::{PATIENCE, is_this_computer};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::time::timeout;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Context {
    pub tokens: u64,
    pub known: bool,
}

impl Default for Context {
    fn default() -> Self {
        Self {
            tokens: 32_768,
            known: false,
        }
    }
}

pub(crate) enum Location {
    Tags(Value),
    Gateway,
    Unverified,
}

impl Location {
    pub(crate) fn local(&self, target: &Connection) -> Option<bool> {
        if !target.is_local() {
            return Some(false);
        }
        match self {
            Self::Tags(list) => target.ollama_is_local(list),
            _ => None,
        }
    }

    pub(crate) fn permitted(&self, target: &Connection) -> bool {
        self.local(target) == Some(true) || (target.is_local() && matches!(self, Self::Gateway))
    }
}

impl Connection {
    fn metadata_client(&self) -> crate::Result<Http> {
        let base = self.base_url.trim_end_matches('/');
        let http = Http::new(base.strip_suffix("/v1").unwrap_or(base), self.key.clone())?;
        Ok(if self.spec.protocol == super::Protocol::Anthropic {
            http.anthropic()
        } else {
            http
        })
    }

    /// Even a custom loopback address can be an Ollama cloud alias.
    pub(crate) async fn location(&self) -> Location {
        if !self.is_local() || !is_this_computer(&self.base_url) {
            return Location::Unverified;
        }
        let Ok(http) = self.metadata_client() else {
            return Location::Unverified;
        };
        match timeout(PATIENCE, http.metadata("/api/tags", None)).await {
            Ok(Ok(list)) => Location::Tags(list),
            Ok(Err(error)) if error.code == "ai_not_found" && self.spec.id != "ollama" => {
                Location::Gateway
            }
            _ => Location::Unverified,
        }
    }

    pub(crate) async fn verified_local(&self) -> bool {
        self.location().await.local(self) == Some(true)
    }

    pub(crate) async fn context(&self) -> Context {
        match self.context_length().await {
            Some(tokens) => Context {
                tokens,
                known: true,
            },
            None => Context::default(),
        }
    }

    async fn context_length(&self) -> Option<u64> {
        let http = self.metadata_client().ok()?;
        let show = http.metadata("/api/show", Some(json!({"model":self.model})));
        if let Ok(Ok(reply)) = timeout(PATIENCE, show).await
            && let Some(n) = ollama(&reply)
        {
            return Some(n);
        }
        for (path, fields) in [
            (
                "/api/v0/models",
                &["loaded_context_length", "max_context_length"][..],
            ),
            (
                "/v1/models",
                &["context_length", "context_window", "max_input_tokens"][..],
            ),
        ] {
            if let Ok(Ok(reply)) = timeout(PATIENCE, http.metadata(path, None)).await
                && let Some(n) = listed(&reply, &self.model, fields)
            {
                return Some(n);
            }
        }
        None
    }
}

fn length(value: &Value) -> Option<u64> {
    let n = value.as_u64().or_else(|| value.as_str()?.parse().ok())?;
    (n > 0 && n <= u32::MAX as u64).then_some(n)
}

fn ollama(reply: &Value) -> Option<u64> {
    let parameters = &reply["parameters"];
    if let Some(n) = length(&parameters["num_ctx"]) {
        return Some(n);
    }
    for line in parameters.as_str().unwrap_or_default().lines() {
        let mut words = line.split_whitespace();
        if words.next() == Some("num_ctx")
            && let Some(word) = words.next()
            && let Some(n) = length(&json!(word))
        {
            return Some(n);
        }
    }
    let info = reply["model_info"].as_object()?;
    info.iter()
        .filter(|(k, _)| k.ends_with(".context_length"))
        .filter_map(|(_, v)| length(v))
        .min()
}

fn listed(reply: &Value, model: &str, fields: &[&str]) -> Option<u64> {
    let item = reply["data"]
        .as_array()?
        .iter()
        .find(|item| item["id"] == model)?;
    fields.iter().find_map(|field| length(&item[*field]))
}
