//! Pull and push.

use owo_git_domain::address::without_password;
use owo_git_domain::transfer::Step;
use serde::Deserialize;

use super::Git;
use super::run::{Network, success};
use crate::error::{EngineError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PushMode {
    Normal,
    /// Replaces the remote branch, but only if nobody else pushed meanwhile.
    ForceWithLease,
}

impl Git {
    /// Gets new commits and moves the current branch forward. When both sides
    /// have new commits nothing is changed: the interface then shows the
    /// merge-or-rebase preview.
    pub async fn pull(&self) -> Result<()> {
        if self.look_for_news().await? {
            self.forward().await?;
        }
        Ok(())
    }

    /// Asks the remote. False if there is nothing new for the current branch.
    pub async fn look_for_news(&self) -> Result<bool> {
        let status = self.status().await?;
        if status.upstream.is_none() || status.upstream_gone {
            return Err(EngineError::code("git_no_upstream"));
        }
        self.fetch(false).await?;
        let status = self.status().await?;
        if status.behind == 0 {
            return Ok(false);
        }
        if status.ahead > 0 {
            return Err(EngineError::code("git_diverged"));
        }
        Ok(true)
    }

    /// Moves the current branch to where its remote branch is known to be.
    pub async fn forward(&self) -> Result<()> {
        self.tell(Step::Saving);
        if let Ok(target) = self.resolve("@{upstream}").await {
            self.spare_moving_to(&target).await?;
        }
        self.backup("pull").await?;
        if let Some(transfer) = &self.transfer {
            transfer.settle(Step::Files)?;
        }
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
        let args = ["clone", "--progress", "--", url, target];
        let mut git = Git::new(parent);
        git.transfer.clone_from(&self.transfer);
        git.run_network(&args, Network::Foreground).await?;
        if let Some(transfer) = &self.transfer {
            transfer.settle(Step::Files)?;
        }
        std::fs::rename(&folder, self.path())?;
        Ok(())
    }

    /// Pushes the current branch, and sets its upstream the first time.
    pub async fn push(&self, mode: PushMode) -> Result<()> {
        let words = self.words_to_push(mode).await?;
        if mode == PushMode::ForceWithLease {
            self.tell(Step::Saving);
            self.backup_upstream().await?;
        }
        let mut goal = self.push_goal().await.ok();
        if let (Some(transfer), Some((remote, _))) = (&self.transfer, &goal) {
            transfer.meets(self.peer(remote).await);
        }
        // Nothing is known here about what is at a mere address.
        if let Some((remote, _)) = &goal
            && !self.has_remote(remote).await?
        {
            goal = None;
        }
        let remote = goal.as_ref().map(|(remote, _)| remote.as_str());
        let output = self.measuring(remote, self.deliver(&words)).await?;
        if let Some(output) = output {
            success(output)?;
        } else if let Some((remote, branch)) = &goal {
            let first = words.iter().any(|word| word == "--set-upstream");
            self.catch_up(remote, branch, first).await;
        }
        Ok(())
    }

    /// The options and names for `git push`, for a trial and for real.
    pub async fn words_to_push(&self, mode: PushMode) -> Result<Vec<String>> {
        let status = self.status().await?;
        let branch = status
            .branch
            .ok_or_else(|| EngineError::code("git_detached"))?;
        let mut words = Vec::new();
        if mode == PushMode::ForceWithLease {
            words.extend(["--force-with-lease", "--force-if-includes"].map(str::to_owned));
        }
        if status.upstream.is_none() || status.upstream_gone {
            words.push("--set-upstream".to_owned());
            words.push(self.default_remote().await?);
            words.push(format!("refs/heads/{branch}"));
        }
        Ok(words)
    }

    /// What every push of the program says, so that settings of the user cannot
    /// add anything that no preview shows: submodules, and with
    /// `push.followTags` all tags with a text that lead to the commits. Whoever
    /// asks for them in the command gets them, because the last word counts.
    pub async fn alone_on_push(&self) -> Result<[String; 2]> {
        let submodules = self.submodules_on_push().await?;
        Ok([
            format!("--recurse-submodules={submodules}"),
            "--no-follow-tags".to_owned(),
        ])
    }

    /// The value of `--recurse-submodules` for every push. A setting of the
    /// user can make Git push submodules along, and no preview would say so.
    /// With `check`, Git only makes sure that they were pushed before. That
    /// protects the user, so it stays.
    pub async fn submodules_on_push(&self) -> Result<&'static str> {
        let own = self.config("push.recurseSubmodules").await?;
        Ok(match own.as_deref() {
            Some("check") => "check",
            _ => "no",
        })
    }

    /// The remote and the branch that a push of the branch in use goes to, as
    /// far as that can be said without asking the server. With some settings,
    /// other branches go along. Only a trial tells.
    ///
    /// `branch.<name>.pushRemote` and `remote.pushDefault` can also be an
    /// address. It is shown, so it comes without its password.
    pub async fn push_goal(&self) -> Result<(String, String)> {
        let status = self.status().await?;
        let branch = status
            .branch
            .ok_or_else(|| EngineError::code("git_detached"))?;
        if status.upstream.is_none() || status.upstream_gone {
            return Ok((self.default_remote().await?, branch));
        }
        let format = "--format=%(push:remotename)%00%(push:remoteref)%00%(push)";
        let name = format!("refs/heads/{branch}");
        let found = self.line(&["for-each-ref", format, &name]).await?;
        let mut fields = found.split('\0');
        let mut next = || fields.next().unwrap_or_default().to_owned();
        let (remote, mapped, follows) = (next(), next(), next());
        let remote = match remote.is_empty() {
            true => self.default_remote().await?,
            false => without_password(&remote).0,
        };
        let start = format!("refs/remotes/{remote}/");
        let there = mapped.strip_prefix("refs/heads/");
        let there = there.or_else(|| follows.strip_prefix(&start));
        let there = there.unwrap_or(&branch).to_owned();
        Ok((remote, there))
    }

    pub(super) async fn send(&self, words: &[String]) -> Result<()> {
        match self.deliver(words).await? {
            Some(output) => success(output).map(drop),
            None => Ok(()),
        }
    }

    pub async fn has_remote(&self, name: &str) -> Result<bool> {
        let remotes = self.line(&["remote"]).await?;
        Ok(remotes.lines().any(|known| known == name))
    }

    /// `origin`, or the only remote there is.
    pub async fn default_remote(&self) -> Result<String> {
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
