//! Everything that talks to GitHub for a change, apart from reading the old text.

use std::time::Duration;

use owo_git_domain::branch_rules::Surroundings;
use serde_json::{Value, json};

use super::super::Workspace;
use super::{Prepared, Send, is_for};
use crate::error::{EngineError, Result};
use crate::github::{GitHub, Place, Said, holds};

/// GitHub usually knows at once what counts for a branch.
const LOOKS: usize = 3;
const BETWEEN: Duration = Duration::from_millis(700);

impl Workspace {
    /// Sends it once and never again by itself. If the connection breaks,
    /// GitHub is asked whether it has arrived.
    pub(super) async fn send_rules(
        &self,
        github: &GitHub,
        place: &Place,
        prepared: &Prepared,
    ) -> Result<(u64, Value)> {
        let lost = |error: &EngineError| error.code == "github_unreachable";
        match &prepared.send {
            Send::Create(body) => {
                let name = body["name"].as_str().unwrap_or_default();
                let answer = match github.create_ruleset(place, body).await {
                    Err(error) if lost(&error) => {
                        let all = github
                            .ruleset_names(place)
                            .await
                            .map_err(|_| error.clone())?;
                        let found = all.into_iter().find(|(_, known)| known == name);
                        let (set, _) = found.ok_or(error)?;
                        github.ruleset(place, set).await?
                    }
                    answer => answer?,
                };
                Ok((answer["id"].as_u64().unwrap_or_default(), answer))
            }
            Send::Change(set, body) => {
                if *body == json!({}) {
                    return Ok((*set, prepared.old.clone()));
                }
                let sent = github.change_ruleset(place, *set, body).await;
                let failed = match sent {
                    Err(error) if !lost(&error) => return Err(error),
                    Err(error) => Some(error),
                    Ok(_) => None,
                };
                // What it says now, and not what it answered.
                let text = github.ruleset(place, *set).await;
                match (failed, text) {
                    (Some(error), Ok(text)) if !holds(&text, body) => Err(error),
                    (Some(error), Err(_)) => Err(error),
                    (_, text) => Ok((*set, text?)),
                }
            }
            Send::Delete(set) => {
                if let Err(error) = github.delete_ruleset(place, *set).await {
                    let gone = lost(&error)
                        && matches!(github.ruleset(place, *set).await,
                            Err(now) if now.code == "branch_rules_changed");
                    if !gone {
                        return Err(error);
                    }
                }
                Ok((*set, Value::Null))
            }
        }
    }

    /// For a private repository without a paid plan, GitHub may keep a ruleset
    /// and not follow it.
    pub(super) async fn is_at_work(
        &self,
        github: &GitHub,
        place: &Place,
        branch: &str,
        set: u64,
        said: &Said,
    ) -> bool {
        let usual = github.repository(place).await.ok();
        let usual = usual.map(|repository| repository.default_branch);
        if !is_for(said, branch, usual.as_deref()) {
            return true;
        }
        for look in 0..LOOKS {
            if look > 0 {
                tokio::time::sleep(BETWEEN).await;
            }
            match github.sets_at_work(place, branch).await {
                Ok(sets) if sets.contains(&set) => return true,
                _ => {}
            }
        }
        // A ruleset without rules is at work and does nothing.
        said.wish.is_empty() && said.others.is_empty()
    }

    /// Also the default branch, if GitHub says it. What nobody knows is not
    /// worth an error: it is only for warnings.
    pub(super) async fn surroundings(
        &self,
        id: &str,
        github: &GitHub,
        place: &Place,
        branch: &str,
    ) -> (Surroundings, Option<String>) {
        let (people, signing, ran, repository) = tokio::join!(
            github.people_who_push(place),
            self.signing(Some(id)),
            github.check_names(place, branch),
            github.repository(place)
        );
        let repository = repository.ok();
        let around = Surroundings {
            people: people.ok().filter(|people| *people > 0),
            signs: signing.ok().map(|signing| signing.sign_commits),
            ran: ran.ok(),
            private: repository.as_ref().is_some_and(|it| it.private),
        };
        (around, repository.map(|it| it.default_branch))
    }
}
