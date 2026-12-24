//! Remotes, and what a branch has to do with them.

use owo_git_domain::remote::{Remote, parse_remotes};

use super::run::Network;
use super::{Git, check_revision};
use crate::error::{EngineError, Result};

impl Git {
    pub async fn remotes(&self) -> Result<Vec<Remote>> {
        let args = [
            "config",
            "-z",
            "--get-regexp",
            r"^remote\..*\.(url|pushurl)$",
        ];
        // Git answers "no" with an error when nothing matches.
        let output = self.execute(&args, None, &[], Network::None).await?;
        Ok(parse_remotes(&output.stdout))
    }

    /// Addresses of all remotes as they are written in the settings, and those
    /// only for pushing. They can contain passwords, so they are never shown.
    pub async fn raw_addresses(&self) -> Result<(Vec<String>, Vec<String>)> {
        let mut found = (Vec::new(), Vec::new());
        for (name, into) in [("url", &mut found.0), ("pushurl", &mut found.1)] {
            let pattern = format!(r"^remote\..*\.{name}$");
            let args = ["config", "-z", "--get-regexp", &pattern];
            // Git answers "no" with an error when nothing matches.
            let output = self.execute(&args, None, &[], Network::None).await?;
            let text = String::from_utf8_lossy(&output.stdout);
            let entries = text.split('\0').filter_map(|entry| entry.split_once('\n'));
            into.extend(entries.map(|(_, address)| address.to_owned()));
        }
        Ok(found)
    }

    pub async fn create_remote(&self, name: &str, url: &str) -> Result<()> {
        self.check_remote_name(name).await?;
        check_url(url)?;
        self.run(&["remote", "add", "--", name, url]).await?;
        Ok(())
    }

    pub async fn change_remote(&self, name: &str, new_name: &str, url: Option<&str>) -> Result<()> {
        if let Some(url) = url {
            check_url(url)?;
            self.run(&["remote", "set-url", "--", name, url]).await?;
        }
        if new_name != name {
            self.check_remote_name(new_name).await?;
            self.run(&["remote", "rename", "--", name, new_name])
                .await?;
        }
        Ok(())
    }

    /// Its branches disappear from the list here. Nothing changes there.
    pub async fn remove_remote(&self, name: &str) -> Result<()> {
        self.run(&["remote", "remove", "--", name]).await?;
        Ok(())
    }

    /// Forgets branches that were deleted on the remote.
    pub async fn prune_remote(&self, name: &str) -> Result<()> {
        check_revision(name)?;
        let before = self.moment().await?;
        self.run_network(&["fetch", "--prune", "--quiet", name], Network::Foreground)
            .await?;
        let after = self.moment().await?;
        let start = format!("refs/remotes/{name}/");
        for old in before.pointers {
            let Some(branch) = old.name.strip_prefix(&start) else {
                continue;
            };
            if after.pointers.iter().any(|now| now.name == old.name) {
                continue;
            }
            // Commits that nobody else has would be lost with it.
            let only_there = [
                "rev-list",
                "-1",
                &old.commit,
                "--not",
                "--branches",
                "--remotes",
                "--tags",
            ];
            if !self.line(&only_there).await?.is_empty() {
                self.store_backup("delete", branch, &old.commit).await?;
            }
        }
        Ok(())
    }

    async fn check_remote_name(&self, name: &str) -> Result<()> {
        let bad = || EngineError::new("git_bad_name", name);
        check_revision(name).map_err(|_| bad())?;
        let reference = format!("refs/remotes/{name}/x");
        self.run(&["check-ref-format", &reference])
            .await
            .map_err(|_| bad())?;
        Ok(())
    }

    pub async fn rename_branch(&self, name: &str, new_name: &str) -> Result<()> {
        check_revision(name)?;
        self.check_new_name(new_name).await?;
        self.run(&["branch", "--move", "--", name, new_name])
            .await?;
        Ok(())
    }

    /// The remote branch that pull and push use. `None` cuts the connection.
    pub async fn set_upstream(&self, name: &str, upstream: Option<&str>) -> Result<()> {
        check_revision(name)?;
        match upstream {
            Some(upstream) => {
                self.resolve(&format!("refs/remotes/{upstream}")).await?;
                let flag = format!("--set-upstream-to={upstream}");
                self.run(&["branch", "--quiet", &flag, "--", name]).await?;
            }
            None => {
                self.run(&["branch", "--unset-upstream", "--", name])
                    .await?;
            }
        }
        Ok(())
    }

    /// Deletes a branch on the remote. A backup here keeps its commits.
    pub async fn delete_remote_branch(&self, name: &str) -> Result<()> {
        let (words, branch, id) = self.words_to_delete(name).await?;
        self.store_backup("delete", &branch, &id).await?;
        self.send(&words).await
    }

    /// For `git push`. Also the name of the branch there, and its commit.
    pub async fn words_to_delete(&self, name: &str) -> Result<(Vec<String>, String, String)> {
        let unknown = || EngineError::new("git_unknown_revision", name);
        let id = self
            .resolve(&format!("refs/remotes/{name}"))
            .await
            .map_err(|_| unknown())?;
        // A remote can be called `a/b`, so the longest name that fits counts.
        let remotes = self.remotes().await?;
        let (remote, branch) = remotes
            .iter()
            .filter_map(|remote| {
                let rest = name.strip_prefix(&remote.name)?.strip_prefix('/')?;
                Some((remote.name.as_str(), rest))
            })
            .max_by_key(|(remote, _)| remote.len())
            .ok_or_else(unknown)?;
        let target = format!("refs/heads/{branch}");
        let words = ["--delete", remote, &target].map(str::to_owned);
        Ok((words.to_vec(), branch.to_owned(), id))
    }
}

/// Git would read a leading `-` as an option.
fn check_url(url: &str) -> Result<()> {
    if url.trim().is_empty() || url.starts_with('-') || url.chars().any(char::is_control) {
        return Err(EngineError::new("bad_request", "not an address"));
    }
    Ok(())
}
