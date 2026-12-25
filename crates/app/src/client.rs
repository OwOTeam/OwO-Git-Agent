//! Talks to a service that is already running.

use std::path::Path;
use std::time::Duration;

use owo_git_domain::codes;
use owo_git_engine::store::Home;
use owo_git_engine::{EngineError, Result};
use reqwest::{RequestBuilder, Response, StatusCode};
use serde_json::{Value, json};

use crate::access::read_token;

pub const APP_NAME: &str = "owo-git-agent";

pub enum Running {
    Yes,
    No,
}

/// Finds out who listens on the port. Another program there is an error.
pub async fn find(port: u16) -> Result<Running> {
    let version = version(port).await?;
    Ok(version.map_or(Running::No, |_| Running::Yes))
}

/// Version of the service, if it runs.
pub async fn version(port: u16) -> Result<Option<String>> {
    let request = client()?.get(format!("http://127.0.0.1:{port}/api/v1/health"));
    let response = match request.send().await {
        Ok(response) => response,
        Err(error) if error.is_connect() => return Ok(None),
        Err(error) => return Err(port_in_use(port, &error.to_string())),
    };
    let body: Value = response.json().await.unwrap_or_default();
    if body["app"] == APP_NAME {
        Ok(Some(
            body["version"].as_str().unwrap_or_default().to_owned(),
        ))
    } else {
        Err(port_in_use(port, "It does not answer like this program."))
    }
}

fn port_in_use(port: u16, why: &str) -> EngineError {
    let text = format!(
        "Port {port}: {why}\nEnd the program that uses it, or set the variable \
         OWO_GIT_AGENT_PORT to another number, for example {}.",
        if port == u16::MAX { port - 1 } else { port + 1 }
    );
    EngineError::new("port_in_use", text)
}

/// Asks the service to end. It finishes what it is doing first. No answer is
/// fine: it may be ending already. Whoever calls this waits until it is gone.
pub async fn quit(port: u16, home: &Home) -> Result<()> {
    let request = client()?.post(format!("http://127.0.0.1:{port}/api/v1/quit"));
    match send(request, home).await {
        Err(error) if error.code == "not_running" => Ok(()),
        sent => sent.map(|_| ()),
    }
}

/// What ending the service would break off. `None` if it is too old to know.
/// `signed_out` means that it belongs to other settings than ours.
pub async fn unfinished(port: u16, home: &Home) -> Result<Option<Vec<String>>> {
    let request = client()?.get(format!("http://127.0.0.1:{port}/api/v1/unfinished"));
    let response = send(request, home).await?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let body: Value = response.json().await.unwrap_or_default();
    let reasons = body["reasons"].as_array().into_iter().flatten();
    let reasons = reasons.filter_map(Value::as_str).map(str::to_owned);
    Ok(Some(reasons.collect()))
}

async fn send(request: RequestBuilder, home: &Home) -> Result<Response> {
    let token = read_token(home)?.ok_or_else(|| EngineError::code("signed_out"))?;
    let response = request.bearer_auth(token).send().await;
    let response = response.map_err(|error| EngineError::new("not_running", error.to_string()))?;
    if response.status() == StatusCode::UNAUTHORIZED {
        return Err(EngineError::code("signed_out"));
    }
    Ok(response)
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
        // Windows asks a port on which nobody listens again and again, for two
        // seconds. Whoever listens on this computer accepts at once.
        .connect_timeout(Duration::from_millis(500))
        // The address is this computer; a proxy could not reach it.
        .no_proxy()
        .build()
        .map_err(|error| EngineError::new("request_failed", error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_service_that_is_just_ending_counts_as_asked() {
        let folder = tempfile::tempdir().unwrap();
        let home = Home::isolated_in(folder.path());
        std::fs::create_dir_all(&home.data).unwrap();
        std::fs::write(home.data.join("token"), "a".repeat(64)).unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        // It takes the question and is gone without an answer.
        let dying = std::thread::spawn(move || drop(listener.accept().unwrap()));
        assert!(quit(port, &home).await.is_ok());
        dying.join().unwrap();
        // And now nobody listens any more.
        assert!(quit(port, &home).await.is_ok());
    }
}
