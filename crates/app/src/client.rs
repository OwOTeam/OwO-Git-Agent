//! Talks to a service that is already running.

use std::path::Path;
use std::time::Duration;

use owo_git_domain::codes;
use owo_git_engine::store::Home;
use owo_git_engine::{EngineError, Result};
use serde_json::{Value, json};

use crate::access::read_token;

pub const APP_NAME: &str = "owo-git-agent";

pub enum Running {
    Yes,
    No,
}

/// Finds out who listens on the port. Another program there is an error.
pub async fn find(port: u16) -> Result<Running> {
    let request = client()?.get(format!("http://127.0.0.1:{port}/api/v1/health"));
    let response = match request.send().await {
        Ok(response) => response,
        Err(error) if error.is_connect() => return Ok(Running::No),
        Err(error) => return Err(EngineError::new("port_in_use", error.to_string())),
    };
    let body: Value = response.json().await.unwrap_or_default();
    if body["app"] == APP_NAME {
        Ok(Running::Yes)
    } else {
        Err(EngineError::new("port_in_use", port.to_string()))
    }
}

pub async fn link(port: u16, home: &Home, path: Option<&Path>) -> Result<String> {
    let token = read_token(home)?.ok_or_else(|| EngineError::code("signed_out"))?;
    let failed = |error: reqwest::Error| EngineError::new("not_running", error.to_string());
    let response = client()?
        .post(format!("http://127.0.0.1:{port}/api/v1/links"))
        .bearer_auth(token)
        .json(&json!({ "path": path }))
        .send()
        .await
        .map_err(failed)?;
    let body: Value = response.json().await.map_err(failed)?;
    match body["url"].as_str() {
        Some(url) => Ok(url.to_owned()),
        None => {
            // The answer already says what is wrong, for example with a folder.
            let code = body["code"].as_str().and_then(|code| code.split_once('_'));
            let known = code.map(|(_, name)| codes::find(name).name);
            let detail = body["details"][0]["text"].as_str().unwrap_or_default();
            Err(EngineError::new(known.unwrap_or("request_failed"), detail))
        }
    }
}

fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        // The address is this computer; a proxy could not reach it.
        .no_proxy()
        .build()
        .map_err(|error| EngineError::new("request_failed", error.to_string()))
}
