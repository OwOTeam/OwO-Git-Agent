//! `owo-git-agent mcp`: carries the messages of an agent of the user to the
//! service. So neither a key nor a port has to be in the settings of the
//! agent, and the service learns who asks and in which folder it works.

use std::path::Path;
use std::time::Duration;

use owo_git_engine::store::Home;
use owo_git_engine::{EngineError, Result};
use serde_json::{Map, Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::access::{random_hex, read_token};
use crate::api::{CLIENT, CONNECTION, general, said};
use crate::guard;

/// Reading a log from GitHub can take a while.
const TIMEOUT: Duration = Duration::from_secs(120);

/// Who is at the other end, for the list of agents in the window.
struct Introduction {
    connection: String,
    /// What the agent said when it began. Newer ones say it with each request.
    client: Value,
}

/// Where the messages go.
struct Service {
    client: reqwest::Client,
    url: String,
    /// Set in a task that was started from the program. It is on the page of
    /// the task already, and not somebody from outside.
    task: Option<String>,
}

pub async fn carry(port: u16) -> Result<()> {
    let folder = std::env::current_dir()?;
    let failed = |error: reqwest::Error| EngineError::new("request_failed", error.to_string());
    let client = reqwest::Client::builder().timeout(TIMEOUT).no_proxy();
    let service = Service::new(client.build().map_err(failed)?, port);
    let mut introduction = Introduction {
        connection: random_hex()?,
        client: Value::Null,
    };
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut output = tokio::io::stdout();
    while let Some(line) = lines.next_line().await? {
        let Ok(mut message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if message.get("id").is_none() {
            continue;
        }
        if message["method"] == "initialize" {
            introduction.client = message["params"]["clientInfo"].clone();
        }
        // The introduction works without the service, so that an agent does
        // not report a broken server whenever the window is closed.
        let answer = match general(&message, false) {
            Some(answer) => answer,
            None => {
                let id = message["id"].clone();
                introduction.sign(&mut message, &folder);
                match service.ask(&message).await {
                    Some(answer) => answer,
                    None => {
                        let text = "OwO! Git Agent is not running. Ask the user to open it.";
                        json!({ "jsonrpc": "2.0", "id": id, "result": said(text, true) })
                    }
                }
            }
        };
        output.write_all(format!("{answer}\n").as_bytes()).await?;
        output.flush().await?;
    }
    Ok(())
}

impl Introduction {
    fn sign(&self, message: &mut Value, folder: &Path) {
        let params = object(&mut message["params"]);
        let meta = object(params.entry("_meta").or_insert(Value::Null));
        meta.entry(CLIENT).or_insert_with(|| self.client.clone());
        meta.insert(CONNECTION.into(), json!(self.connection));
        let arguments = object(params.entry("arguments").or_insert(Value::Null));
        arguments.insert("folder".into(), json!(folder));
    }
}

/// An agent can send anything. What should be an object becomes one.
fn object(value: &mut Value) -> &mut Map<String, Value> {
    if !value.is_object() {
        *value = Value::Object(Map::new());
    }
    match value {
        Value::Object(fields) => fields,
        _ => unreachable!("it was made an object above"),
    }
}

impl Service {
    fn new(client: reqwest::Client, port: u16) -> Self {
        let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        let task = set(guard::URL).zip(set(guard::TOKEN));
        let (url, task) = match task {
            Some((url, token)) => (url, Some(token)),
            None => (format!("http://127.0.0.1:{port}/api/v1/mcp"), None),
        };
        Service { client, url, task }
    }

    async fn ask(&self, message: &Value) -> Option<Value> {
        let token = match &self.task {
            Some(token) => token.clone(),
            // Read every time: the service may have been started since.
            None => read_token(&Home::locate().ok()?).ok()??,
        };
        let request = self.client.post(&self.url).bearer_auth(token).json(message);
        let answer: Value = request.send().await.ok()?.json().await.ok()?;
        answer["result"].is_object().then_some(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signed(mut message: Value) -> Value {
        let introduction = Introduction {
            connection: "abc".into(),
            client: json!({ "name": "claude-code" }),
        };
        introduction.sign(&mut message, Path::new("/shop"));
        message["params"].clone()
    }

    #[test]
    fn says_who_asks_and_where() {
        let params =
            signed(json!({ "params": { "name": "board", "arguments": { "folder": "/" } } }));
        assert_eq!(params["name"], "board");
        assert_eq!(params["arguments"]["folder"], "/shop");
        assert_eq!(params["_meta"][CLIENT]["name"], "claude-code");
        assert_eq!(params["_meta"][CONNECTION], "abc");
        // A newer agent says it itself.
        let meta = json!({ CLIENT: { "name": "other" }, CONNECTION: "made up" });
        let params = signed(json!({ "params": { "_meta": meta } }));
        assert_eq!(params["_meta"][CLIENT]["name"], "other");
        assert_eq!(params["_meta"][CONNECTION], "abc");
    }

    #[test]
    fn a_strange_message_does_no_harm() {
        for params in [
            json!(null),
            json!([1]),
            json!("x"),
            json!({ "arguments": 1, "_meta": [] }),
        ] {
            let params = signed(json!({ "params": params }));
            assert_eq!(params["arguments"]["folder"], "/shop");
        }
    }
}
