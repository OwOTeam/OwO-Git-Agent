//! Fetch, pull and push.

use serde::Deserialize;

use super::Git;
use super::run::Network;
use crate::error::{EngineError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PushMode {
    Normal,
    /// Replaces the remote branch, but only if nobody else pushed meanwhile.
    ForceWithLease,
}

impl Git {
    /// Gets new commits from every remote. Local branches and files stay as
    /// they are.
    pub async fn fetch(&self, background: bool) -> Result<()> {
        if self.line(&["remote"]).await?.is_empty() {
            return Ok(());
        }
        let network = if background {
            Network::Background
        } else {
            Network::Foreground
        };
        self.run_network(&["fetch", "--all", "--quiet"], network)
            .await?;
        Ok(())
    }

    /// Gets new commits and moves the current branch forward. When both sides
    /// have new commits nothing is changed: the interface then shows the
    /// merge-or-rebase preview.
    pub async fn pull(&self) -> Result<()> {
        let status = self.status().await?;
        if status.upstream.is_none() || status.upstream_gone {
            return Err(EngineError::code("git_no_upstream"));
        }
        self.fetch(false).await?;
        let status = self.status().await?;
        if status.behind == 0 {
            return Ok(());
        }
        if status.ahead > 0 {
            return Err(EngineError::code("git_diverged"));
        }
        self.backup("pull").await?;
        self.run(&["merge", "--ff-only", "--quiet", "@{upstream}"])
            .await?;
        Ok(())
    }

    /// Fills the folder of this repository, which must not exist yet, from
    /// another place. Nothing is left behind if it fails.
    pub async fn clone_from(&self, url: &str) -> Result<()> {
        let missing = || EngineError::code("bad_path");
        let parent = self.path().parent().ok_or_else(missing)?;
        std::fs::create_dir_all(parent)?;
        let waiting = tempfile::Builder::new()
            .prefix(".new-")
            .tempdir_in(parent)?;
        let folder = waiting.path().join("clone");
        let target = folder.to_str().ok_or_else(missing)?;
        let args = ["clone", "--quiet", "--", url, target];
        Git::new(parent)
            .run_network(&args, Network::Foreground)
            .await?;
        std::fs::rename(&folder, self.path())?;
        Ok(())
    }

    /// Pushes the current branch, and sets its upstream the first time.
    pub async fn push(&self, mode: PushMode) -> Result<()> {
        let status = self.status().await?;
        let branch = status
            .branch
            .ok_or_else(|| EngineError::code("git_detached"))?;
        let mut args = vec!["push", "--quiet"];
        if mode == PushMode::ForceWithLease {
            args.extend(["--force-with-lease", "--force-if-includes"]);
        }
        let remote;
        let target = format!("refs/heads/{branch}");
        if status.upstream.is_none() || status.upstream_gone {
            remote = self.default_remote().await?;
            args.extend(["--set-upstream", &remote, &target]);
        }
        self.run_network(&args, Network::Foreground).await?;
        Ok(())
    }

    /// Connects the repository with a place it can push to.
    pub async fn add_remote(&self, name: &str, url: &str) -> Result<()> {
        self.run(&["remote", "add", "--", name, url]).await?;
        Ok(())
    }

    pub async fn has_remote(&self, name: &str) -> Result<bool> {
        let remotes = self.line(&["remote"]).await?;
        Ok(remotes.lines().any(|known| known == name))
    }

    /// `origin`, or the only remote there is.
    pub(super) async fn default_remote(&self) -> Result<String> {
        let remotes = self.line(&["remote"]).await?;
        let mut names = remotes.lines();
        if remotes.lines().any(|name| name == "origin") {
            return Ok("origin".to_owned());
        }
        match (names.next(), names.next()) {
            (Some(name), None) => Ok(name.to_owned()),
            (None, _) => Err(EngineError::code("git_no_remote")),
            _ => Err(EngineError::new("git_no_upstream", remotes)),
        }
    }
}
