//! Remembers a commit before a command that could lose it.
//!
//! Backups are references under `refs/owo-backup/<time>/<action>/<branch>`.
//! They stay on this computer: `git push` does not send them.

use std::time::{SystemTime, UNIX_EPOCH};

use owo_git_domain::git_command::Operation;
use owo_git_domain::time::rfc3339;
use serde::Serialize;

use super::Git;
use crate::error::{EngineError, Result};

const PREFIX: &str = "refs/owo-backup/";
const KEEP: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Backup {
    /// Milliseconds since 1970, as text. Unique within the repository.
    pub id: String,
    pub time: String,
    /// What was about to happen: `merge`, `rebase`, `discard` and so on.
    pub action: String,
    pub branch: String,
    pub commit: String,
    pub subject: String,
}

pub(super) fn timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}

impl Git {
    /// Remembers where the current branch points.
    pub(super) async fn backup(&self, action: &str) -> Result<()> {
        let Some(head) = self.head().await else {
            return Ok(());
        };
        let branch = self
            .line(&["symbolic-ref", "--quiet", "--short", "HEAD"])
            .await
            .unwrap_or_default();
        self.store_backup(action, &branch, &head).await
    }

    /// Before an agent does something the user has agreed to, or did not want
    /// to be asked about. What only adds something needs no way back.
    pub async fn keep_before(&self, operation: Operation, args: &[String]) -> Result<()> {
        use Operation::{Branch, Commit, Fetch, Push, Stage, Tag};
        if matches!(operation, Stage | Fetch | Push | Tag) {
            return Ok(());
        }
        if operation == Branch {
            let named = |name: &String| args.contains(name);
            for branch in self.branches().await? {
                if !branch.remote && named(&branch.name) {
                    self.backup_branch(&branch.name).await?;
                }
            }
            return Ok(());
        }
        self.backup("task").await?;
        if operation != Commit && self.head().await.is_some() {
            self.keep_for_later().await?;
        }
        Ok(())
    }

    pub(super) async fn backup_branch(&self, branch: &str) -> Result<()> {
        let id = self.resolve(&format!("refs/heads/{branch}")).await?;
        self.store_backup("delete", branch, &id).await
    }

    /// Remembers the commits on the remote that are about to be replaced.
    pub(super) async fn backup_upstream(&self) -> Result<()> {
        let Ok(id) = self.resolve("@{upstream}").await else {
            return Ok(());
        };
        let branch = self.status().await?.branch.unwrap_or_default();
        self.store_backup("push", &branch, &id).await
    }

    /// Remembers uncommitted changes of tracked files.
    pub(super) async fn backup_changes(&self) -> Result<()> {
        let id = self.line(&["stash", "create", "owo-git-agent"]).await?;
        if id.is_empty() {
            return Ok(());
        }
        self.store_backup("discard", "", &id).await
    }

    pub(super) async fn store_backup(
        &self,
        action: &str,
        branch: &str,
        commit: &str,
    ) -> Result<()> {
        // A detached HEAD has no branch name; `@` cannot be one.
        let branch = if branch.is_empty() { "@/none" } else { branch };
        let mut time = timestamp();
        // Two backups in the same millisecond must not overwrite each other.
        while self
            .backups()
            .await?
            .iter()
            .any(|b| b.id == time.to_string())
        {
            time += 1;
        }
        let name = format!("{PREFIX}{time}/{action}/{branch}");
        self.run(&["update-ref", &name, commit]).await?;
        self.remove_old_backups().await
    }

    pub async fn backups(&self) -> Result<Vec<Backup>> {
        let output = self
            .run(&[
                "for-each-ref",
                "--sort=-refname",
                "--format=%(refname)%1f%(objectname)%1f%(subject)",
                PREFIX,
            ])
            .await?;
        let text = String::from_utf8_lossy(&output);
        Ok(text.lines().filter_map(parse_backup).collect())
    }

    async fn remove_old_backups(&self) -> Result<()> {
        for backup in self.backups().await?.iter().skip(KEEP) {
            let name = backup.reference();
            self.run(&["update-ref", "-d", &name]).await?;
        }
        Ok(())
    }

    /// Goes back to a backup. The state before going back is itself saved.
    pub async fn restore_backup(&self, id: &str) -> Result<()> {
        let backup = self
            .backups()
            .await?
            .into_iter()
            .find(|backup| backup.id == id)
            .ok_or_else(|| EngineError::code("backup_missing"))?;
        if self.operation().await?.is_some() {
            return Err(EngineError::code("operation_running"));
        }
        match backup.action.as_str() {
            "discard" | "stash" => {
                self.run(&["stash", "apply", &backup.commit]).await?;
            }
            "delete" => {
                self.run(&["branch", "--", &backup.branch, &backup.commit])
                    .await?;
            }
            // The branch here has its own commits, which must not move.
            "push" => {
                let known = self.branches().await?;
                let base = format!("{}-from-remote", backup.branch);
                let mut names = std::iter::once(base.clone())
                    .chain((2..).map(|number| format!("{base}-{number}")));
                let free = names.find(|name| known.iter().all(|branch| branch.name != *name));
                let name = free.unwrap_or(base);
                self.run(&["branch", "--", &name, &backup.commit]).await?;
            }
            _ => {
                let current = self.status().await?.branch.unwrap_or_default();
                if current != backup.branch {
                    return Err(EngineError::new("backup_other_branch", backup.branch));
                }
                self.backup("restore").await?;
                // `--keep` stops instead of overwriting uncommitted work.
                self.run(&["reset", "--keep", &backup.commit])
                    .await
                    .map_err(|error| EngineError::new("git_would_overwrite", error.detail))?;
            }
        }
        Ok(())
    }
}

impl Backup {
    fn reference(&self) -> String {
        let branch = if self.branch.is_empty() {
            "@/none"
        } else {
            &self.branch
        };
        format!("{PREFIX}{}/{}/{branch}", self.id, self.action)
    }
}

fn parse_backup(line: &str) -> Option<Backup> {
    let mut fields = line.splitn(3, '\x1f');
    let name = fields.next()?.strip_prefix(PREFIX)?;
    let commit = fields.next()?;
    let subject = fields.next().unwrap_or_default();
    let mut parts = name.splitn(3, '/');
    let id = parts.next()?;
    let milliseconds: i64 = id.parse().ok()?;
    Some(Backup {
        id: id.to_owned(),
        time: rfc3339(milliseconds / 1000),
        action: parts.next()?.to_owned(),
        branch: match parts.next()? {
            "@/none" => String::new(),
            branch => branch.to_owned(),
        },
        commit: commit.to_owned(),
        subject: subject.to_owned(),
    })
}
