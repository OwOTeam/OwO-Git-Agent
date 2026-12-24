//! Repositories: who can own one, creating one, and what it allows.

use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::pulls::MergeMethod;
use super::{GitHub, Place, body, list, maybe, text};
use crate::error::{EngineError, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Owner {
    pub login: String,
    pub organization: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewRepository {
    pub owner: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub private: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Repository {
    pub owner: String,
    pub name: String,
    pub url: String,
    pub description: Option<String>,
    pub private: bool,
    /// `None` for private repositories, where they say nothing.
    pub stars: Option<u64>,
    pub forks: Option<u64>,
    pub default_branch: String,
    /// The account may push, merge and publish.
    pub can_write: bool,
    pub has_issues: bool,
    pub has_wiki: bool,
    /// Ways to merge that the owner allows.
    pub merge_methods: Vec<MergeMethod>,
    #[serde(skip)]
    pub https: String,
    #[serde(skip)]
    pub ssh: String,
}

impl GitHub {
    /// The account first, then its organizations.
    pub async fn owners(&self) -> Result<Vec<Owner>> {
        let user = self.read(self.request(Method::GET, "/user")).await?;
        let mut owners = vec![Owner {
            login: text(&user["login"]),
            organization: false,
        }];
        let request = self.request(Method::GET, "/user/orgs?per_page=100");
        match self.read(request).await {
            Ok(found) => owners.extend(list(&found, |item| Owner {
                login: text(&item["login"]),
                organization: true,
            })),
            // Tokens for a single account may not see them.
            Err(error) if matches!(error.code, "github_refused" | "github_not_found") => {}
            Err(error) => return Err(error),
        }
        Ok(owners)
    }

    pub async fn repository(&self, place: &Place) -> Result<Repository> {
        let answer = self.read(self.at(Method::GET, place, "")).await?;
        Ok(repository(&answer))
    }

    pub async fn create_repository(&self, new: &NewRepository) -> Result<Repository> {
        // GitHub would silently use another name.
        let fits = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
        if matches!(new.name.as_str(), "" | "." | "..") || !new.name.chars().all(fits) {
            return Err(EngineError::new("github_invalid", new.name.as_str()));
        }
        let account = self.read(self.request(Method::GET, "/user")).await?;
        let own = text(&account["login"]).eq_ignore_ascii_case(&new.owner);
        let path = match own {
            true => "/user/repos".to_owned(),
            false => format!("/orgs/{}/repos", super::in_path(&new.owner)),
        };
        let request = self.request(Method::POST, &path).json(&json!({
            "name": new.name,
            "description": new.description,
            "private": new.private,
        }));
        match self.send(request).await {
            Ok(response) => Ok(repository(&body(response).await?)),
            // MATCHED: "name already exists on this account"
            Err(error) if error.detail.contains("already exists") => {
                Err(EngineError::new("github_name_taken", error.detail))
            }
            Err(error) => Err(error),
        }
    }
}

fn repository(value: &Value) -> Repository {
    // Missing if the token may not see the settings.
    let allows = |name: &str| value[name].as_bool().unwrap_or(true);
    let methods = [
        (MergeMethod::Merge, "allow_merge_commit"),
        (MergeMethod::Squash, "allow_squash_merge"),
        (MergeMethod::Rebase, "allow_rebase_merge"),
    ];
    let private = value["private"] == true;
    let count = |name: &str| value[name].as_u64().filter(|_| !private);
    Repository {
        owner: text(&value["owner"]["login"]),
        name: text(&value["name"]),
        url: text(&value["html_url"]),
        description: maybe(&value["description"]),
        private,
        stars: count("stargazers_count"),
        forks: count("forks_count"),
        default_branch: text(&value["default_branch"]),
        can_write: value["permissions"]["push"] == true,
        has_issues: value["has_issues"] == true,
        has_wiki: value["has_wiki"] == true,
        merge_methods: methods
            .into_iter()
            .filter(|(_, name)| allows(name))
            .map(|(method, _)| method)
            .collect(),
        https: text(&value["clone_url"]),
        ssh: text(&value["ssh_url"]),
    }
}
