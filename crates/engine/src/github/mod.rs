//! The few things needed from GitHub: who is signed in, which signing keys the
//! account has, and what GitHub thinks about a signature.

mod login;

use std::time::Duration;

use owo_git_domain::signing_key::SigningKey;
use reqwest::{Client, Method, RequestBuilder, Response};
use serde::Serialize;
use serde_json::{Value, json};

pub use login::{Gh, LoginCode};

use crate::error::{EngineError, Result};

pub const API: &str = "https://api.github.com";
const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Account {
    pub login: String,
    /// `None` if the kind of token does not tell. Then only trying helps.
    pub manages_keys: Option<bool>,
}

/// A signing key stored in the account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AccountKey {
    /// End of the fingerprint.
    pub key_id: String,
    /// Addresses of the key that GitHub has confirmed for the account. Without
    /// one, signatures stay "Unverified".
    pub verified_emails: Vec<String>,
}

impl AccountKey {
    pub fn is(&self, key: &SigningKey) -> bool {
        let id = self.key_id.to_uppercase();
        id.len() >= 16 && key.parts.iter().any(|part| part.ends_with(&id))
    }
}

/// What GitHub shows next to a commit or tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Verdict {
    pub id: String,
    pub verified: bool,
    /// Such as `valid`, `unsigned`, `unknown_key` or `unverified_email`.
    pub reason: String,
}

pub struct GitHub {
    client: Client,
    base_url: String,
    token: String,
}

impl GitHub {
    pub fn new(base_url: &str, token: String) -> Result<Self> {
        let client = Client::builder()
            .timeout(TIMEOUT)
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

    pub async fn account(&self) -> Result<Account> {
        let response = self.send(self.request(Method::GET, "/user")).await?;
        // Classic tokens list their permissions; fine-grained ones do not.
        let scopes = response
            .headers()
            .get("x-oauth-scopes")
            .and_then(|value| value.to_str().ok())
            .filter(|scopes| !scopes.is_empty())
            .map(|scopes| {
                scopes
                    .split(',')
                    .any(|scope| matches!(scope.trim(), "write:gpg_key" | "admin:gpg_key"))
            });
        let user = body(response).await?;
        Ok(Account {
            login: text(&user["login"]),
            manages_keys: scopes,
        })
    }

    pub async fn keys(&self) -> Result<Vec<AccountKey>> {
        let request = self.request(Method::GET, "/user/gpg_keys?per_page=100");
        let list = body(self.send(request).await.map_err(for_keys)?).await?;
        let keys = list.as_array().cloned().unwrap_or_default();
        Ok(keys.iter().map(account_key).collect())
    }

    /// Adding a key that is already there is not an error.
    pub async fn add_key(&self, name: &str, public_key: &str) -> Result<()> {
        let request = self
            .request(Method::POST, "/user/gpg_keys")
            .json(&json!({ "name": name, "armored_public_key": public_key }));
        match self.send(request).await.map_err(for_keys) {
            Ok(_) => Ok(()),
            // MATCHED: `key_id already exists`.
            Err(error) if error.detail.contains("already exists") => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Verdicts on commits. Commits GitHub does not have are left out.
    pub async fn commit_verdicts(
        &self,
        (owner, name): &(String, String),
        ids: &[String],
    ) -> Result<Vec<Verdict>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let fields: String = ids
            .iter()
            .enumerate()
            .map(|(index, id)| {
                format!(
                    "c{index}: object(oid: \"{id}\") {{ ... on Commit {{ signature {{ isValid state }} }} }} "
                )
            })
            .collect();
        let query = format!(
            "query($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ {fields} }} }}"
        );
        let request = self.request(Method::POST, "/graphql").json(&json!({
            "query": query,
            "variables": { "owner": owner, "name": name },
        }));
        let answer = body(self.send(request).await?).await?;
        let repository = &answer["data"]["repository"];
        if repository.is_null() {
            let reason = text(&answer["errors"][0]["message"]);
            return Err(EngineError::new("github_failed", reason));
        }
        let verdicts = ids.iter().enumerate().filter_map(|(index, id)| {
            let commit = repository.get(format!("c{index}"))?.as_object()?;
            let signature = commit.get("signature")?;
            Some(Verdict {
                id: id.clone(),
                verified: signature["isValid"] == true,
                reason: match signature["state"].as_str() {
                    Some(state) => state.to_lowercase(),
                    None => "unsigned".to_owned(),
                },
            })
        });
        Ok(verdicts.collect())
    }

    /// `None` if GitHub does not have the tag.
    pub async fn tag_verdict(
        &self,
        (owner, name): &(String, String),
        id: &str,
    ) -> Result<Option<Verdict>> {
        let request = self.request(Method::GET, &format!("/repos/{owner}/{name}/git/tags/{id}"));
        let answer = match self.send(request).await {
            Ok(response) => body(response).await?,
            Err(error) if error.detail.starts_with("404") => return Ok(None),
            Err(error) => return Err(error),
        };
        let verification = &answer["verification"];
        Ok(Some(Verdict {
            id: id.to_owned(),
            verified: verification["verified"] == true,
            reason: text(&verification["reason"]),
        }))
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.client
            .request(method, format!("{}{path}", self.base_url))
            .bearer_auth(&self.token)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
    }

    async fn send(&self, request: RequestBuilder) -> Result<Response> {
        let started = std::time::Instant::now();
        let response = request.send().await.map_err(connection_error)?;
        let status = response.status().as_u16();
        let milliseconds = started.elapsed().as_millis() as u64;
        tracing::info!(status, milliseconds, "github");
        if response.status().is_success() {
            return Ok(response);
        }
        let limited = response
            .headers()
            .get("x-ratelimit-remaining")
            .is_some_and(|left| left == "0");
        let code = match status {
            401 => "github_token_rejected",
            403 if limited => "github_rate_limited",
            429 => "github_rate_limited",
            _ => "github_failed",
        };
        let answer: Value = response.json().await.unwrap_or_default();
        let mut reasons = vec![format!("{status} {}", text(&answer["message"]))];
        for error in answer["errors"].as_array().into_iter().flatten() {
            reasons.push(text(&error["message"]));
        }
        Err(EngineError::new(code, reasons.join("\n").trim().to_owned()))
    }
}

/// GitHub hides the list of keys (404) from tokens that may not see it.
fn for_keys(error: EngineError) -> EngineError {
    let hidden = error.code == "github_failed"
        && (error.detail.starts_with("404") || error.detail.starts_with("403"));
    if hidden {
        EngineError::new("github_permission_missing", error.detail)
    } else {
        error
    }
}

fn account_key(key: &Value) -> AccountKey {
    let emails = key["emails"].as_array().into_iter().flatten();
    AccountKey {
        key_id: text(&key["key_id"]),
        verified_emails: emails
            .filter(|email| email["verified"] == true)
            .map(|email| text(&email["email"]))
            .collect(),
    }
}

async fn body(response: Response) -> Result<Value> {
    response.json().await.map_err(connection_error)
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn connection_error(error: reqwest::Error) -> EngineError {
    EngineError::new("github_unreachable", error.without_url().to_string())
}
