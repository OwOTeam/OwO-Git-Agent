//! `owo-git-agent mcp`: carries the messages of an agent of the user to the
//! service. So neither a key nor a port has to be in the settings of the
//! agent, and the service learns who asks and in which folder it works.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use owo_git_domain::requests::WANTED_LIMIT;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{REQUEST, reads_project};
use owo_git_engine::{EngineError, Result};
use serde_json::{Map, Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Stdout};
use tokio::sync::{Mutex, oneshot};
use tokio::task::JoinSet;

use crate::access::{random_hex, read_token};
use crate::api::{Audience, CLIENT, CONNECTION, general, said};
use crate::guard;

/// Reading a log from GitHub can take a while.
const TIMEOUT: Duration = Duration::from_secs(120);
/// The user can take ten minutes, and a hook or a push some more.
const LONG_TIMEOUT: Duration = Duration::from_secs(45 * 60);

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
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none());
    let service = Arc::new(Service::new(client.build().map_err(failed)?, port)?);
    let audience = match service.task {
        Some(_) => Audience::InTask,
        None => Audience::Outside,
    };
    let mut introduction = Introduction {
        connection: random_hex()?,
        client: Value::Null,
    };
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let output = Arc::new(Mutex::new(tokio::io::stdout()));
    // A tool can wait for the user. Meanwhile the agent may use others, or say
    // that it does not want to wait any more.
    let mut open: HashMap<String, Open> = HashMap::new();
    let mut work = JoinSet::new();
    // Its HTTP connection goes away even if the client kills the bridge.
    let mut sharing = JoinSet::new();
    while let Some(line) = lines.next_line().await? {
        let Ok(mut message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if message.get("id").is_none() {
            if message["method"] == "notifications/cancelled" {
                open.remove(&message["params"]["requestId"].to_string());
            }
            continue;
        }
        if message["method"] == "initialize" {
            introduction.client = message["params"]["clientInfo"].clone();
        }
        // The introduction works without the service, so that an agent does
        // not report a broken server whenever the window is closed.
        if let Some(answer) = general(&message, audience) {
            write(&output, &answer).await?;
            continue;
        }
        introduction.sign(&mut message, &folder);
        let (go_on, mut stopped) = oneshot::channel();
        let tool = message["params"]["name"].as_str().unwrap_or_default();
        if matches!(tool, "talk" | "ask_talk") {
            while sharing.try_join_next().is_some() {}
            if sharing.is_empty() {
                let mut begin = json!({"jsonrpc":"2.0","method":"notifications/owo/connected"});
                introduction.sign(&mut begin, &folder);
                let service = Arc::clone(&service);
                sharing.spawn(async move { service.ask(&begin, None).await });
            }
        }
        let asks = matches!(tool, "talks" | "talk" | "ask_talk")
            || service.task.is_none() && reads_project(tool);
        open.retain(|_, request| !request.go_on.is_closed());
        open.insert(message["id"].to_string(), Open { go_on, asks });
        let (service, output) = (Arc::clone(&service), Arc::clone(&output));
        work.spawn(async move {
            let answer = tokio::select! {
                biased;
                _ = &mut stopped => return Ok(()),
                answer = service.answer(&message, asks) => answer,
            };
            // Whoever stops it now gets the answer all the same.
            write(&output, &answer).await
        });
    }
    // The agent has gone. Nobody would hear what became of a request.
    drop(sharing);
    open.retain(|_, request| !request.asks);
    while work.join_next().await.is_some() {}
    Ok(())
}

/// A tool at work. It ends as soon as this is dropped.
struct Open {
    go_on: oneshot::Sender<()>,
    asks: bool,
}

async fn write(output: &Mutex<Stdout>, answer: &Value) -> Result<()> {
    let mut output = output.lock().await;
    output.write_all(format!("{answer}\n").as_bytes()).await?;
    output.flush().await?;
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
    fn new(client: reqwest::Client, port: u16) -> Result<Self> {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let turn = std::env::split_paths(&path).find_map(|dir| {
            let parent = dir.parent()?;
            (dir.is_absolute()
                && dir.ends_with("bin")
                && parent.file_name()?.to_str()?.starts_with("turn-"))
            .then(|| parent.to_owned())
        });
        let marked = [
            guard::URL,
            guard::TOKEN,
            "OWO_GIT_AGENT_TASK_TURN",
            "OWO_GIT_AGENT_TASK_APPROVAL",
        ]
        .iter()
        .any(|name| std::env::var_os(name).is_some());
        let (port, task) = if let Some(dir) = turn {
            let (port, key) =
                owo_git_engine::store::read_json::<(u16, String)>(&dir.join("bridge.json"))?
                    .ok_or_else(|| EngineError::code("signed_out"))?;
            (port, Some(key))
        } else if marked {
            return Err(EngineError::code("signed_out"));
        } else {
            (port, None)
        };
        Ok(Service {
            client,
            url: format!("http://127.0.0.1:{port}/api/v1/mcp"),
            task,
        })
    }

    async fn answer(&self, message: &Value, asks: bool) -> Value {
        let git = message["params"]["name"] == REQUEST.name;
        let timeout = if git {
            LONG_TIMEOUT
        } else if message["params"]["name"] == "talk" {
            // The project and the conversation are separate questions.
            TIMEOUT + Duration::from_secs(2 * WANTED_LIMIT)
        } else if asks {
            TIMEOUT + Duration::from_secs(WANTED_LIMIT)
        } else {
            TIMEOUT
        };
        if let Some(answer) = self.ask(message, Some(timeout)).await {
            return answer;
        }
        let text = if git {
            "The connection to OwO! Git Agent broke off, or it is not running. \
             Look at the project before you ask again: it may have been done."
        } else if message["params"]["name"] == "ask_talk" {
            "The connection to OwO! Git Agent failed. A question may already have used quota. \
             Check the project's questions with the user before asking again."
        } else {
            "OwO! Git Agent is not running. Ask the user to open it."
        };
        json!({ "jsonrpc": "2.0", "id": message["id"], "result": said(text, true) })
    }

    async fn ask(&self, message: &Value, timeout: Option<Duration>) -> Option<Value> {
        let token = match &self.task {
            Some(token) => token.clone(),
            // Read every time: the service may have been started since.
            None => read_token(&Home::locate().ok()?).ok()??,
        };
        let mut request = self.client.post(&self.url);
        if let Some(timeout) = timeout {
            request = request.timeout(timeout);
        }
        let request = request.bearer_auth(token).json(message);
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
