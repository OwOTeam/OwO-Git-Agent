//! Branches and stashes.

use std::collections::BTreeSet;

use owo_git_domain::history::{
    BRANCH_FORMAT, Branch, STASH_FORMAT, Stash, parse_branches, parse_stashes,
};

use super::spare::Writes;
use super::{Git, Integration};
use crate::error::{EngineError, Result};

/// Refuses names that Git would read as an option.
pub fn check_revision(revision: &str) -> Result<()> {
    let bad = revision.is_empty()
        || revision.starts_with('-')
        || revision.contains("..")
        || revision.chars().any(char::is_control);
    if bad {
        return Err(EngineError::new("git_unknown_revision", revision));
    }
    Ok(())
}

impl Git {
    pub async fn branches(&self) -> Result<Vec<Branch>> {
        let args = [
            "for-each-ref",
            "--sort=-committerdate",
            BRANCH_FORMAT,
            "refs/heads",
            "refs/remotes",
        ];
        Ok(parse_branches(&self.run(&args).await?))
    }

    /// Only the names of the branches that are here, which is fast.
    pub async fn branch_names(&self) -> Result<BTreeSet<String>> {
        let args = ["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"];
        let names = self.run(&args).await?;
        let names = String::from_utf8_lossy(&names);
        Ok(names.lines().map(str::to_owned).collect())
    }

    /// Creates a branch and switches to it.
    pub async fn create_branch(&self, name: &str, start: Option<&str>) -> Result<()> {
        self.check_new_name(name).await?;
        let start = self.resolve(start.unwrap_or("HEAD")).await;
        let mut args = vec!["switch", "--create", name];
        match &start {
            Ok(id) => args.push(id),
            // Before the first commit there is no start point to name.
            Err(_) if self.head().await.is_none() => {}
            Err(error) => return Err(error.clone()),
        }
        if let Ok(start) = &start {
            self.spare_moving_to(start).await?;
        }
        self.backup_loose(start.as_deref().ok()).await?;
        self.run(&args).await?;
        Ok(())
    }

    pub(super) async fn check_new_name(&self, name: &str) -> Result<()> {
        check_revision(name).map_err(|_| EngineError::new("git_bad_name", name))?;
        self.run(&["check-ref-format", "--branch", name])
            .await
            .map_err(|_| EngineError::new("git_bad_name", name))?;
        Ok(())
    }

    /// Switches to a branch. For `origin/x` a local branch that follows it is
    /// used, and created if it does not exist.
    pub async fn switch(&self, name: &str, remote: bool) -> Result<()> {
        check_revision(name)?;
        let mut args = vec!["switch", "--no-guess", name];
        let mut target = format!("refs/heads/{name}");
        if remote {
            let (_, local) = name
                .split_once('/')
                .ok_or_else(|| EngineError::new("git_unknown_revision", name))?;
            target = format!("refs/heads/{local}");
            if self.resolve(&target).await.is_ok() {
                args = vec!["switch", "--no-guess", local];
            } else {
                args = vec!["switch", "--track", name];
                target = format!("refs/remotes/{name}");
            }
        }
        // Git says it best if there is no such branch.
        if let Ok(target) = self.resolve(&target).await {
            self.spare_moving_to(&target).await?;
        }
        self.backup_loose(None).await?;
        self.run(&args).await?;
        Ok(())
    }

    /// Without `force`, Git refuses to delete commits that exist nowhere else.
    pub async fn delete_branch(&self, name: &str, force: bool) -> Result<()> {
        check_revision(name)?;
        if force {
            self.backup_branch(name).await?;
        }
        let flag = if force { "-D" } else { "-d" };
        self.run(&["branch", flag, "--", name]).await?;
        Ok(())
    }

    pub async fn stashes(&self) -> Result<Vec<Stash>> {
        let output = self.run(&["stash", "list", "-z", STASH_FORMAT]).await?;
        Ok(parse_stashes(&output))
    }

    pub async fn stash(&self, message: &str) -> Result<()> {
        // Git puts everything back to the last commit, also what is staged as
        // deleted and still here.
        if self.head().await.is_some() {
            self.spare(&[Writes::All("HEAD")]).await?;
        }
        let before = self.stashes().await?.len();
        let mut args = vec!["stash", "push", "--include-untracked"];
        if !message.trim().is_empty() {
            args.extend(["--message", message.trim()]);
        }
        self.run(&args).await?;
        // Git reports success when there was nothing to put away.
        if self.stashes().await?.len() == before {
            return Err(EngineError::code("git_nothing_to_commit"));
        }
        Ok(())
    }

    /// Brings a stash back. It is only removed when it applied cleanly.
    pub async fn unstash(&self, index: u32) -> Result<Integration> {
        let name = format!("stash@{{{index}}}");
        let id = self.resolve(&name).await?;
        self.spare(&[Writes::Commits(&[id])]).await?;
        let mut result = self.run(&["stash", "pop", "--index", &name]).await;
        if result.is_err() && self.status().await?.conflicts.is_empty() {
            // `--index` fails if the staged part no longer fits. The content
            // can still be restored without it.
            result = self.run(&["stash", "pop", &name]).await;
        }
        if !self.status().await?.conflicts.is_empty() {
            return Ok(Integration::Conflicts);
        }
        result.map(|_| Integration::Done)
    }

    pub async fn drop_stash(&self, index: u32) -> Result<()> {
        let name = format!("stash@{{{index}}}");
        let id = self.resolve(&name).await?;
        self.store_backup("stash", "", &id).await?;
        self.run(&["stash", "drop", &name]).await?;
        Ok(())
    }
}
