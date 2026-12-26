//! What a project has on GitHub besides its commits. Most of it needs only
//! the account and the repository; here is what also needs the project itself.

use owo_git_domain::address::{github_repository, remote_host};
use owo_git_domain::transfer::Kind;
use owo_git_domain::workflow::starts_by_hand;
use serde::{Deserialize, Serialize};

use super::{Before, Workspace};
use crate::error::{EngineError, Result};
use crate::git::{Git, Place as GitPlace, PushMode};
use crate::github::{GitHub, NewPull, NewRepository, Place, Workflow};

const REMOTE: &str = "origin";

#[derive(Debug, Clone, Deserialize)]
pub struct NewRemote {
    #[serde(flatten)]
    pub repository: NewRepository,
    /// Pushes go through SSH instead of HTTPS.
    #[serde(default)]
    pub ssh: bool,
    /// Otherwise the repository stays empty until the user pushes.
    #[serde(default = "yes")]
    pub push: bool,
    /// Findings the user has seen and wants to push anyway.
    #[serde(default)]
    pub accepted: Vec<String>,
}

fn yes() -> bool {
    true
}

/// The repository exists in any case. Pushing can fail on its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Published {
    pub url: String,
    pub pushed: bool,
    /// Why the commits are not there yet.
    pub error: Option<&'static str>,
    pub detail: String,
}

impl Workspace {
    /// The account and the repository of a project.
    pub async fn on_github(&self, id: &str) -> Result<(GitHub, Place)> {
        let url = match self.git(id)?.remote_url().await {
            // Then nobody knows. A new repository would be the wrong advice.
            Err(error) if error.code == "folder_missing" => return Err(error),
            found => found.unwrap_or_default(),
        };
        // The interface offers a new repository only where there is no remote.
        let elsewhere = || EngineError::new("not_on_github", remote_host(&url));
        let place = github_repository(&url).ok_or_else(elsewhere)?;
        Ok((self.github_client().await?, place))
    }

    /// Creates a repository on GitHub, makes it the remote and pushes if wanted.
    pub async fn publish(&self, id: &str, new: &NewRemote) -> Result<Published> {
        let _remote = self.lock_remote(id).await;
        let (git, guard) = self.git_exclusive(id).await?;
        // Checked first, so that no empty repository is left behind.
        if git.has_remote(REMOTE).await? {
            return Err(EngineError::code("git_remote_exists"));
        }
        if new.push {
            self.stop_secrets(id, &Before::Push, &new.accepted).await?;
        }
        let client = self.github_client().await?;
        let repository = client.create_repository(&new.repository).await?;
        let address = if new.ssh {
            &repository.ssh
        } else {
            &repository.https
        };
        git.create_remote(REMOTE, address).await?;
        // Committing may go on while the server is slow.
        drop(guard);
        let mut published = Published {
            url: repository.url,
            pushed: false,
            error: None,
            detail: String::new(),
        };
        if !new.push {
            return Ok(published);
        }
        let status = git.status().await?;
        if status.head.is_none() || status.branch.is_none() {
            return Ok(published);
        }
        let underway = self.transfers.begin(id, Kind::Publish, false);
        let git = git.reporting_to(underway.handle());
        match underway.finish(git.push(PushMode::Normal).await) {
            Ok(()) => published.pushed = true,
            Err(error) => {
                published.error = Some(error.code);
                published.detail = error.detail;
            }
        }
        Ok(published)
    }

    pub async fn workflows(&self, id: &str) -> Result<Vec<Workflow>> {
        let (client, place) = self.on_github(id).await?;
        let git = self.git(id)?;
        let mut workflows = client.workflows(&place).await?;
        for workflow in &mut workflows {
            let text = workflow_text(&git, &workflow.path).await;
            workflow.by_hand = text.is_some_and(|text| starts_by_hand(&text));
        }
        Ok(workflows)
    }

    pub async fn create_pull(&self, id: &str, new: &NewPull) -> Result<u64> {
        let (client, place) = self.on_github(id).await?;
        let status = self.git(id)?.status().await?;
        let current = status.branch.as_deref() == Some(new.head.as_str());
        // Otherwise the newest commits would silently be missing.
        if current && (status.upstream.is_none() || status.upstream_gone || status.ahead > 0) {
            return Err(EngineError::code("branch_not_pushed"));
        }
        client.create_pull(&place, new).await
    }
}

/// GitHub uses the file on the default branch. If that is not known here, the
/// one in the folder is the best guess.
async fn workflow_text(git: &Git, path: &str) -> Option<String> {
    let main = GitPlace::Commit(format!("refs/remotes/{REMOTE}/HEAD"));
    let content = match git.content(path, &main).await {
        Ok(content) => Ok(content),
        Err(_) => git.content(path, &GitPlace::Folder).await,
    };
    String::from_utf8(content.ok()?).ok()
}
