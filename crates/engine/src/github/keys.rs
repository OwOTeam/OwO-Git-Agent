//! The account, its signing keys and what GitHub thinks about signatures.

use owo_git_domain::signing_key::SigningKey;
use reqwest::Method;
use serde::Serialize;
use serde_json::{Value, json};

use super::{GitHub, body, text};
use crate::error::{EngineError, Result};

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

impl GitHub {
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
        let answer = self
            .graphql(&query, json!({ "owner": owner, "name": name }))
            .await?;
        let repository = &answer["repository"];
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
            Err(error) if error.code == "github_not_found" => return Ok(None),
            Err(error) => return Err(error),
        };
        let verification = &answer["verification"];
        Ok(Some(Verdict {
            id: id.to_owned(),
            verified: verification["verified"] == true,
            reason: text(&verification["reason"]),
        }))
    }
}

/// GitHub hides the list of keys (404) from tokens that may not see it.
fn for_keys(error: EngineError) -> EngineError {
    if matches!(error.code, "github_not_found" | "github_refused") {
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
