//! Uses tools of other programs over the Model Context Protocol (ADR-0026).
//!
//! There are two generations. Since 2026-07-28 every request stands for itself.
//! Before that, both sides first introduced themselves. Many servers still only
//! know the older way, so it is tried when the newer one is not understood.

#[cfg(all(test, windows))]
mod batch_tests;
mod entry;
mod http;
pub mod market;
mod names;
mod process;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use serde::Serialize;
use serde_json::{Value, json};

use crate::error::{EngineError, Result};
pub use names::free_name;

const MODERN: &str = "2026-07-28";
const LEGACY: &str = "2025-11-25";
/// Starting a program can mean that it is downloaded first.
pub const START: Duration = Duration::from_secs(60);
/// The very first time everything is downloaded, such as a whole container.
pub const FIRST_START: Duration = Duration::from_secs(600);
/// Old servers may stay silent instead of saying no.
const PROBE: Duration = Duration::from_secs(10);
const CALL: Duration = Duration::from_secs(300);
const MOST_PAGES: usize = 20;
/// Each tool is described to the model with every question.
const MOST_TOOLS: usize = 128;

/// How a server is reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Way {
    Program {
        words: Vec<String>,
        variables: Vec<(String, String)>,
        /// A program of a stranger does not get the environment of the user.
        stranger: bool,
    },
    Address {
        url: String,
        headers: Vec<(String, String)>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RemoteTool {
    pub name: String,
    pub about: String,
    #[serde(skip)]
    pub schema: Value,
}

/// What the message itself does not say.
#[derive(Debug, Clone, Default)]
struct Extra {
    version: Option<&'static str>,
    /// Headers with values of arguments, see `headers`.
    headers: Vec<(String, String)>,
}

/// Carries a message to the server and brings the answer with the same id.
#[async_trait]
trait Wire: Send + Sync {
    async fn send(&self, message: Value, extra: Extra) -> Result<Value>;
    /// Without an answer.
    async fn notify(&self, message: Value, extra: Extra) -> Result<()>;
}

pub struct Client {
    wire: Box<dyn Wire>,
    modern: bool,
    next: AtomicU64,
    /// Headers are only a matter of HTTP.
    over_http: bool,
    pub tools: Vec<RemoteTool>,
}

impl Client {
    /// `most` is how long it may take until the server is ready.
    pub async fn connect(way: &Way, most: Duration) -> Result<Self> {
        let connecting = Client::introduce(way);
        let timeout = || EngineError::new("mcp_unreachable", "no answer");
        tokio::time::timeout(most, connecting)
            .await
            .map_err(|_| timeout())?
    }

    async fn introduce(way: &Way) -> Result<Self> {
        let wire: Box<dyn Wire> = match way {
            Way::Program {
                words,
                variables,
                stranger,
            } => Box::new(process::Pipe::start(words, variables, *stranger)?),
            Way::Address { url, headers } => Box::new(http::Post::new(url, headers)?),
        };
        let mut client = Client {
            wire,
            modern: true,
            next: AtomicU64::new(1),
            over_http: matches!(way, Way::Address { .. }),
            tools: Vec::new(),
        };
        let probe = tokio::time::timeout(PROBE, client.request("server/discover", json!({})));
        let probe = probe.await;
        // It may be an old one, or one that is still being downloaded.
        let silent = probe.is_err();
        client.modern = match probe {
            Ok(Ok(found)) => {
                let versions = found["supportedVersions"].as_array();
                versions.is_none_or(|all| all.iter().any(|version| version == MODERN))
            }
            // Nobody is there, so a second try would only take time.
            Ok(Err(error)) if is_final(&error) => return Err(error),
            _ => false,
        };
        if !client.modern {
            match client.shake_hands().await {
                Err(error) if silent && error.code == "mcp_failed" => {
                    client.modern = true;
                    client.request("server/discover", json!({})).await?;
                }
                done => done?,
            }
        }
        client.tools = client.list().await?;
        Ok(client)
    }

    /// The older way to begin.
    async fn shake_hands(&self) -> Result<()> {
        let hello = json!({
            "protocolVersion": LEGACY,
            "capabilities": {},
            "clientInfo": who(),
        });
        self.request("initialize", hello).await?;
        let ready = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        self.wire.notify(ready, self.extra()).await
    }

    async fn list(&self) -> Result<Vec<RemoteTool>> {
        let mut tools = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..MOST_PAGES {
            let params = match &cursor {
                Some(cursor) => json!({ "cursor": cursor }),
                None => json!({}),
            };
            let page = self.request("tools/list", params).await?;
            for tool in page["tools"].as_array().into_iter().flatten() {
                let (Some(name), true) = (tool["name"].as_str(), tool["inputSchema"].is_object())
                else {
                    continue;
                };
                if self.over_http && marks(&tool["inputSchema"]).is_none() {
                    tracing::warn!("tool with an invalid header left out");
                    continue;
                }
                let about = tool["description"].as_str().or(tool["title"].as_str());
                tools.push(RemoteTool {
                    name: name.to_owned(),
                    about: about.unwrap_or_default().chars().take(2_000).collect(),
                    schema: tool["inputSchema"].clone(),
                });
            }
            cursor = page["nextCursor"].as_str().map(str::to_owned);
            if cursor.is_none() || tools.len() >= MOST_TOOLS {
                break;
            }
        }
        tools.truncate(MOST_TOOLS);
        Ok(tools)
    }

    /// The answer as text, and whether the tool failed.
    pub async fn call(&self, name: &str, input: &Value) -> Result<(String, bool)> {
        let params = json!({ "name": name, "arguments": input });
        let result = tokio::time::timeout(CALL, self.request("tools/call", params)).await;
        let result = result.map_err(|_| EngineError::new("mcp_failed", "no answer"))??;
        if result["resultType"] == "input_required" {
            return Err(EngineError::new(
                "mcp_failed",
                "The tool needs an answer of a person, which is not possible here.",
            ));
        }
        let mut parts: Vec<String> = Vec::new();
        for part in result["content"].as_array().into_iter().flatten() {
            let kind = part["type"].as_str().unwrap_or_default();
            parts.push(match kind {
                "text" => part["text"].as_str().unwrap_or_default().to_owned(),
                "resource" if part["resource"]["text"].is_string() => {
                    let text = part["resource"]["text"].as_str();
                    text.unwrap_or_default().to_owned()
                }
                "resource_link" => part["uri"].as_str().unwrap_or_default().to_owned(),
                _ => format!("[{kind}]"),
            });
        }
        if parts.is_empty() && !result["structuredContent"].is_null() {
            parts.push(result["structuredContent"].to_string());
        }
        Ok((parts.join("\n"), result["isError"] == true))
    }

    async fn request(&self, method: &str, mut params: Value) -> Result<Value> {
        let mut extra = self.extra();
        if self.modern {
            params["_meta"] = json!({
                "io.modelcontextprotocol/protocolVersion": MODERN,
                "io.modelcontextprotocol/clientInfo": who(),
                "io.modelcontextprotocol/clientCapabilities": {},
            });
            if self.over_http {
                extra.headers = self.headers(method, &params);
            }
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let message = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let answer = self.wire.send(message, extra).await?;
        if let Some(error) = answer.get("error") {
            let text = error["message"].as_str().unwrap_or("unknown problem");
            return Err(EngineError::new("mcp_failed", text));
        }
        Ok(answer["result"].clone())
    }

    fn extra(&self) -> Extra {
        Extra {
            version: Some(if self.modern { MODERN } else { LEGACY }),
            headers: Vec::new(),
        }
    }

    /// Gateways read these without looking into the message.
    fn headers(&self, method: &str, params: &Value) -> Vec<(String, String)> {
        let mut headers = vec![("Mcp-Method".to_owned(), method.to_owned())];
        let Some(name) = params["name"].as_str() else {
            return headers;
        };
        headers.push(("Mcp-Name".to_owned(), header_value(name)));
        let tool = self.tools.iter().find(|tool| tool.name == name);
        for (header, path) in tool
            .and_then(|tool| marks(&tool.schema))
            .unwrap_or_default()
        {
            let value = path
                .iter()
                .fold(&params["arguments"], |value, key| &value[key.as_str()]);
            let text = match value {
                Value::String(text) => text.clone(),
                Value::Bool(_) | Value::Number(_) => value.to_string(),
                _ => continue,
            };
            headers.push((format!("Mcp-Param-{header}"), header_value(&text)));
        }
        headers
    }
}

/// Asking in another way would lead to the same.
fn is_final(error: &EngineError) -> bool {
    matches!(
        error.code,
        "mcp_unreachable" | "mcp_refused" | "mcp_sign_in"
    )
}

fn who() -> Value {
    json!({ "name": "owo-git-agent", "title": "OwO! Git Agent", "version": env!("CARGO_PKG_VERSION") })
}

/// Arguments that also travel as a header: its name, and the way to the value.
/// `None` if the tool breaks the rules for it and must not be used.
fn marks(schema: &Value) -> Option<Vec<(String, Vec<String>)>> {
    fn walk(
        schema: &Value,
        path: &mut Vec<String>,
        found: &mut Vec<(String, Vec<String>)>,
    ) -> bool {
        for (key, part) in schema["properties"].as_object().into_iter().flatten() {
            path.push(key.clone());
            if let Some(name) = part.get("x-mcp-header") {
                let name = name.as_str().unwrap_or_default();
                let token = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c);
                let simple = matches!(
                    part["type"].as_str(),
                    Some("string" | "integer" | "boolean")
                );
                if name.is_empty() || !name.chars().all(token) || !simple {
                    return false;
                }
                found.push((name.to_owned(), path.clone()));
            }
            if path.len() < 10 && !walk(part, path, found) {
                return false;
            }
            path.pop();
        }
        true
    }
    let mut found = Vec::new();
    if !walk(schema, &mut Vec::new(), &mut found) {
        return None;
    }
    let names: BTreeSet<String> = found.iter().map(|(name, _)| name.to_lowercase()).collect();
    // Marks in other places, such as inside a list, are not allowed.
    let all = schema.to_string().matches("\"x-mcp-header\":").count();
    (names.len() == found.len() && all == found.len()).then_some(found)
}

fn header_value(text: &str) -> String {
    use base64::Engine;
    let plain = text.chars().all(|c| c == '\t' || (' '..='~').contains(&c));
    let marked = text.starts_with("=?base64?") && text.ends_with("?=");
    if plain && !marked && text.trim() == text {
        return text.to_owned();
    }
    let code = base64::engine::general_purpose::STANDARD.encode(text);
    format!("=?base64?{code}?=")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_header_values_the_way_the_standard_shows() {
        for (text, header) in [
            ("us-west1", "us-west1"),
            ("Hello, 世界", "=?base64?SGVsbG8sIOS4lueVjA==?="),
            (" padded ", "=?base64?IHBhZGRlZCA=?="),
            ("line1\nline2", "=?base64?bGluZTEKbGluZTI=?="),
            ("=?base64?literal?=", "=?base64?PT9iYXNlNjQ/bGl0ZXJhbD89?="),
        ] {
            assert_eq!(header_value(text), header);
        }
    }

    #[test]
    fn finds_marked_arguments_and_refuses_wrong_marks() {
        let good = json!({ "type": "object", "properties": {
            "where": { "type": "object", "properties": {
                "region": { "type": "string", "x-mcp-header": "Region" } } },
            "query": { "type": "string" } } });
        let found = marks(&good).unwrap();
        assert_eq!(
            found,
            [(
                "Region".to_owned(),
                vec!["where".to_owned(), "region".to_owned()]
            )]
        );
        for wrong in [
            json!({ "properties": { "a": { "type": "string", "x-mcp-header": "a b" } } }),
            json!({ "properties": { "a": { "type": "number", "x-mcp-header": "A" } } }),
            json!({ "properties": { "a": { "type": "string", "x-mcp-header": "A" },
                "b": { "type": "string", "x-mcp-header": "a" } } }),
            json!({ "properties": { "a": { "type": "array", "items": {
                "type": "string", "x-mcp-header": "A" } } } }),
        ] {
            assert_eq!(marks(&wrong), None, "{wrong}");
        }
        assert_eq!(marks(&json!({ "type": "object" })), Some(Vec::new()));
    }
}
