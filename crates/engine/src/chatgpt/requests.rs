//! The requests of the sign-in, and what a refusal means.

use reqwest::{Client, Url};
use serde_json::Value;

use super::{broken, failed};
use crate::error::{EngineError, Result};

const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

pub(super) fn client() -> Result<Client> {
    let client = Client::builder().timeout(TIMEOUT);
    // A redirect could carry a token to another host.
    let client = client.redirect(reqwest::redirect::Policy::none());
    client.build().map_err(unreachable)
}

pub(super) async fn read(http: &Client, url: &str) -> Result<Value> {
    let response = http.get(url).send().await.map_err(unreachable)?;
    if !response.status().is_success() {
        return Err(failed(&response.status().to_string()));
    }
    response.json().await.map_err(unreachable)
}

pub(super) async fn send(
    http: &Client,
    url: &str,
    fields: &[(&str, &str)],
) -> Result<reqwest::Response> {
    // Only to write the fields in the form of a web page.
    let mut form = Url::parse("form:/").map_err(broken)?;
    form.query_pairs_mut().extend_pairs(fields);
    let request = http
        .post(url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form.query().unwrap_or_default().to_owned());
    request.send().await.map_err(unreachable)
}

pub(super) async fn post(http: &Client, url: &str, fields: &[(&str, &str)]) -> Result<Value> {
    let response = send(http, url, fields).await?;
    let status = response.status();
    // With this number OpenAI can find the request.
    let number = response.headers().get("x-request-id");
    let number = number.and_then(|value| value.to_str().ok());
    let number = number.unwrap_or_default().to_owned();
    let answer: Value = response.json().await.unwrap_or_default();
    if status.is_success() {
        return Ok(answer);
    }
    if status.is_server_error() {
        return Err(EngineError::new("ai_unavailable", status.to_string()));
    }
    // Two shapes are in use.
    let error = &answer["error"];
    let code = error.as_str().or(error["code"].as_str());
    let code = code.unwrap_or_default();
    let about = answer["error_description"]
        .as_str()
        .or(error["message"].as_str());
    let reason = harmless(answer["error_reason"].as_str(), fields);
    let about = harmless(about, fields);
    let number = harmless(Some(&number), fields);
    let detail = format!("{status} {code} {reason} {about} {number}");
    let detail = detail.split_whitespace().collect::<Vec<_>>().join(" ");
    let is_over = matches!(
        code,
        "invalid_grant"
            | "invalid_refresh_token"
            | "token_expired"
            | "refresh_token_expired"
            | "refresh_token_invalidated"
            | "refresh_token_reused"
    );
    Err(if is_over {
        EngineError::new("chatgpt_signed_out", detail)
    } else {
        failed(&detail)
    })
}

/// What the other side says about a refusal, for the log: short, and without the
/// code or a token of the request, in case it repeats them.
fn harmless(about: Option<&str>, fields: &[(&str, &str)]) -> String {
    let mut text = about.unwrap_or_default().to_owned();
    for (name, value) in fields {
        let is_secret = matches!(*name, "code" | "code_verifier" | "refresh_token" | "token");
        if is_secret && !value.is_empty() {
            text = text.replace(value, "…");
        }
    }
    text.chars().take(200).collect()
}

/// Without the address, which can contain a token.
fn unreachable(error: reqwest::Error) -> EngineError {
    EngineError::new("ai_unreachable", error.without_url().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_for_the_log_contains_nothing_secret() {
        let fields = [
            ("client_id", "app"),
            ("code", "c-123"),
            ("refresh_token", ""),
        ];
        let about = harmless(Some("Code c-123 of app was used before."), &fields);
        assert_eq!(about, "Code … of app was used before.");
        assert_eq!(harmless(Some(&"x".repeat(900)), &fields).len(), 200);
        assert_eq!(harmless(None, &fields), "");
    }
}
