//! The interface of GitHub: the account, repositories, runs of GitHub Actions,
//! releases, issues and pull requests. See ADR-0013.

mod actions;
mod classic;
mod feedback;
mod issues;
mod keys;
mod login;
mod protection;
mod pulls;
mod readme;
mod releases;
mod repos;
mod ruleset_body;
mod ruleset_change;
mod rulesets;
mod standing;
mod star;
mod tag_rules;

use std::time::Duration;

use reqwest::{Client, Method, RequestBuilder, Response};
use serde_json::{Value, json};

pub use actions::{Job, JobLog, Run, RunDetail, RunPage, RunState, Step, Workflow};
pub use classic::Protected;
pub use issues::{
    Comment, IssueDetail, IssueEntry, IssuePage, IssueState, ListState, NewIssue, Verb,
};
pub use keys::{Account, AccountKey, Verdict};
pub use login::{Gh, LoginCode};
pub use protection::Protection;
pub use pulls::{
    Check, Merge, MergeMethod, MergeState, NewPull, PullDetail, PullEntry, PullPage, PullState,
    Review,
};
pub use readme::{Readme, ReadmeLanguage};
pub use releases::{Asset, Release, ReleaseNotes, ReleasePage, ReleaseText};
pub use repos::{NewRepository, Owner, Repository};
/// What an uploaded file is passed on as.
pub use reqwest::Body;
pub use ruleset_body::{
    Said, change, holds, new as new_ruleset, read as read_ruleset, whole, with,
};
pub use rulesets::{ActiveSet, Rest, RestingSet};
pub use standing::{Relation, Standing};

use crate::error::{EngineError, Result};

pub const API: &str = "https://api.github.com";
const VERSION: &str = "2026-03-10";
const TIMEOUT: Duration = Duration::from_secs(20);
/// Shorter than servers usually wait. A connection that rested for longer may
/// be closed just when it is used again, or belong to a network that is gone.
const IDLE: Duration = Duration::from_secs(4);
/// Entries on one page of a list.
const PAGE: u32 = 20;

/// Owner and name of a repository.
pub type Place = (String, String);

#[derive(Clone)]
pub struct GitHub {
    client: Client,
    base_url: String,
    token: String,
}

impl GitHub {
    pub fn new(base_url: &str, token: String) -> Result<Self> {
        Self::open(base_url, token, Client::builder())
    }

    pub(crate) fn for_feedback(base_url: &str, token: String) -> Result<Self> {
        // Creating an issue is a one-time request, even on a protocol error.
        Self::open(
            base_url,
            token,
            Client::builder().retry(reqwest::retry::never()),
        )
    }

    fn open(base_url: &str, token: String, builder: reqwest::ClientBuilder) -> Result<Self> {
        let client = builder
            .timeout(TIMEOUT)
            .pool_idle_timeout(IDLE)
            .user_agent("owo-git-agent")
            // A redirect could carry the token to another host.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(connection_error)?;
        Ok(GitHub {
            client,
            base_url: base_url.trim_end_matches('/').to_owned(),
            token,
        })
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.request_to(method, &format!("{}{path}", self.base_url))
    }

    /// Carries the token, so the address must belong to GitHub.
    fn request_to(&self, method: Method, url: &str) -> RequestBuilder {
        self.client
            .request(method, url)
            .bearer_auth(&self.token)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", VERSION)
    }

    fn at(&self, method: Method, (owner, name): &Place, path: &str) -> RequestBuilder {
        self.request(method, &format!("/repos/{owner}/{name}{path}"))
    }

    async fn read(&self, request: RequestBuilder) -> Result<Value> {
        body(self.send(request).await?).await
    }

    async fn send(&self, request: RequestBuilder) -> Result<Response> {
        let response = self.exchange(request).await?;
        if response.status().is_success() {
            return Ok(response);
        }
        Err(refusal(response).await)
    }

    /// Whatever GitHub answers, also redirects and errors.
    async fn exchange(&self, request: RequestBuilder) -> Result<Response> {
        let started = std::time::Instant::now();
        let response = request.send().await.map_err(connection_error)?;
        let status = response.status().as_u16();
        let milliseconds = started.elapsed().as_millis() as u64;
        tracing::info!(status, milliseconds, "github");
        Ok(response)
    }

    /// Returns `data`. Some parts can be missing because the token may not see
    /// them, so an error counts only if there is no repository at all.
    async fn graphql(&self, query: &str, variables: Value) -> Result<Value> {
        Ok(self.graphql_with_gaps(query, variables).await?.0)
    }

    /// Also whether something is missing in it.
    async fn graphql_with_gaps(&self, query: &str, variables: Value) -> Result<(Value, bool)> {
        let question = json!({ "query": query, "variables": variables });
        let request = self.request(Method::POST, "/graphql").json(&question);
        let mut answer = self.read(request).await?;
        let error = &answer["errors"][0];
        let empty = answer["data"]
            .as_object()
            .is_none_or(|data| data.values().all(Value::is_null));
        if empty {
            let code = match error["type"].as_str() {
                Some("NOT_FOUND") => "github_not_found",
                Some("FORBIDDEN" | "INSUFFICIENT_SCOPES") => "github_refused",
                Some("RATE_LIMITED" | "RATE_LIMIT") => "github_rate_limited",
                _ => "github_failed",
            };
            return Err(EngineError::new(code, text(&error["message"])));
        }
        let gaps = !error.is_null();
        Ok((answer["data"].take(), gaps))
    }
}

async fn refusal(response: Response) -> EngineError {
    let status = response.status().as_u16();
    let headers = response.headers();
    let none_left = headers
        .get("x-ratelimit-remaining")
        .is_some_and(|left| left == "0");
    let wait = headers.contains_key("retry-after");
    // What a token would have to be allowed.
    let needed = headers.get("x-accepted-github-permissions");
    let needed = needed
        .filter(|_| status == 403)
        .and_then(|it| it.to_str().ok());
    let needed = needed.map(str::to_owned);
    let answer: Value = response.json().await.unwrap_or_default();
    let message = text(&answer["message"]);
    // MATCHED: "You have exceeded a secondary rate limit."
    let limited = none_left || wait || message.contains("secondary rate limit");
    let code = match status {
        401 => "github_token_rejected",
        403 if limited => "github_rate_limited",
        429 => "github_rate_limited",
        403 | 410 => "github_refused",
        404 => "github_not_found",
        405 => "github_not_mergeable",
        409 => "github_outdated",
        422 => "github_invalid",
        _ => "github_failed",
    };
    let mut reasons = vec![format!("{status} {message}")];
    if let Some(needed) = needed {
        reasons.push(format!("needs {needed}"));
    }
    for error in answer["errors"].as_array().into_iter().flatten() {
        // Some are sentences, some name a field.
        let field = [&error["field"], &error["code"]].map(text).join(" ");
        let reason = error["message"].as_str().or(error.as_str());
        reasons.push(reason.map_or(field, str::to_owned));
    }
    EngineError::new(code, reasons.join("\n").trim().to_owned())
}

async fn body(response: Response) -> Result<Value> {
    response.json().await.map_err(connection_error)
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn maybe(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

fn number(value: &Value) -> u64 {
    value.as_u64().unwrap_or_default()
}

fn list<T>(value: &Value, read: impl Fn(&Value) -> T) -> Vec<T> {
    value.as_array().into_iter().flatten().map(read).collect()
}

/// Names of tags and branches may contain any character. `/` stays.
fn in_path(name: &str) -> String {
    let mut path = String::new();
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~/".contains(&byte) {
            path.push(char::from(byte));
        } else {
            path.push_str(&format!("%{byte:02X}"));
        }
    }
    path
}

/// GitHub counts pages; for callers it is just something to pass on.
fn page_of(cursor: Option<&str>) -> Result<u32> {
    match cursor {
        None => Ok(1),
        Some(cursor) => cursor
            .parse()
            .map_err(|_| EngineError::new("bad_request", "cursor")),
    }
}

fn connection_error(error: reqwest::Error) -> EngineError {
    EngineError::new("github_unreachable", error.without_url().to_string())
}
