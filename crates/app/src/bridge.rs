//! `owo-git-agent mcp`: carries the messages of an agent of the user to the
//! service. So neither a key nor a port has to be in the settings of the
//! agent, and the service learns in which folder it works.

use std::time::Duration;

use owo_git_engine::store::Home;
use owo_git_engine::{EngineError, Result};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::access::read_token;
use crate::api::{general, said};

/// Reading a log from GitHub can take a while.
const TIMEOUT: Duration = Duration::from_secs(120);

pub async fn carry(port: u16) -> Result<()> {
    let folder = std::env::current_dir()?;
    let failed = |error: reqwest::Error| EngineError::new("request_failed", error.to_string());
    let client = reqwest::Client::builder().timeout(TIMEOUT).no_proxy();
    let client = client.build().map_err(failed)?;
    let url = format!("http://127.0.0.1:{port}/api/v1/mcp");
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut output = tokio::io::stdout();
    while let Some(line) = lines.next_line().await? {
        let Ok(mut message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if message.get("id").is_none() {
            continue;
        }
        // The introduction works without the service, so that an agent does
        // not report a broken server whenever the window is closed.
        let answer = match general(&message, false) {
            Some(answer) => answer,
            None => {
                let id = message["id"].clone();
                message["params"]["arguments"]["folder"] = json!(folder);
                match ask(&client, &url, &message).await {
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

async fn ask(client: &reqwest::Client, url: &str, message: &Value) -> Option<Value> {
    // Read every time: the service may have been started since.
    let token = read_token(&Home::locate().ok()?).ok()??;
    let request = client.post(url).bearer_auth(token).json(message);
    let answer: Value = request.send().await.ok()?.json().await.ok()?;
    answer["result"].is_object().then_some(answer)
}
