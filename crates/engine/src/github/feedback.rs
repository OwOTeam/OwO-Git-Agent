//! Creates a public issue with explicit handling of uncertain delivery.

use owo_git_domain::feedback::Issue;
use reqwest::{Method, Response, StatusCode};
use serde_json::{Value, json};

use super::{GitHub, Place};
use crate::error::{EngineError, Result};

impl GitHub {
    pub(crate) async fn create_feedback(&self, place: &Place, issue: &Issue) -> Result<u64> {
        let content = json!({ "title": issue.title, "body": issue.body, "labels": [issue.label] });
        let request = self.at(Method::POST, place, "/issues").json(&content);
        let response = request.send().await.map_err(|error| {
            if error.is_connect() && !error.is_timeout() {
                EngineError::code("github_unreachable")
            } else {
                unconfirmed()
            }
        })?;
        if response.status() != StatusCode::CREATED {
            return Err(feedback_refusal(response).await);
        }
        let answer: Value = response.json().await.map_err(|_| unconfirmed())?;
        answer["number"]
            .as_u64()
            .filter(|number| *number > 0)
            .ok_or_else(unconfirmed)
    }
}

fn unconfirmed() -> EngineError {
    EngineError::new("github_failed", "unconfirmed")
}

async fn feedback_refusal(response: Response) -> EngineError {
    // GitHub's error text can quote the submitted content. Keep fixed details.
    let status = response.status();
    let code = match status.as_u16() {
        401 => "github_token_rejected",
        403 | 422 => {
            if rate_limited(response).await {
                "github_rate_limited"
            } else if status == StatusCode::FORBIDDEN {
                "github_refused"
            } else {
                "github_invalid"
            }
        }
        404 => "github_not_found",
        410 => return EngineError::new("github_refused", "issues_disabled"),
        400 => "github_invalid",
        429 => "github_rate_limited",
        _ if status.is_server_error() || status.is_success() || status.is_redirection() => {
            return unconfirmed();
        }
        _ => "github_failed",
    };
    EngineError::code(code)
}

async fn rate_limited(response: Response) -> bool {
    let headers = response.headers();
    if headers.contains_key("retry-after")
        || headers
            .get("x-ratelimit-remaining")
            .is_some_and(|remaining| remaining == "0")
    {
        return true;
    }
    let spam = response.status() == StatusCode::UNPROCESSABLE_ENTITY;
    let answer: Value = response.json().await.unwrap_or_default();
    let message = answer["message"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_lowercase();
    message.contains("secondary rate limit")
        || (spam
            && (message.contains("spammed")
                || answer["errors"]
                    .as_array()
                    .is_some_and(|errors| errors.iter().any(|error| error["code"] == "spam"))))
}
