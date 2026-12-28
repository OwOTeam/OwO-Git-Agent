//! Remembers a commit before a command that could lose it.
//!
//! Backups are references under `refs/owo-backup/<time>/<action>/<branch>`.
//! They stay on this computer: `git push` does not send them.

use std::time::{SystemTime, UNIX_EPOCH};

use owo_git_domain::time::rfc3339;
use serde::Serialize;

use super::Git;
use super::inspect::read_line;
use super::spare::Writes;
use crate::error::{EngineError, Result};

const PREFIX: &str = "refs/owo-backup/";
pub(super) const KEEP: usize = 100;
/// The branch for commits that had none. The interface names it too.
const LOOSE: &str = "recovered";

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

    pub(super) async fn backup_branch(&self, branch: &str) -> Result<()> {
        let id = self.resolve(&format!("refs/heads/{branch}")).await?;
        self.store_backup("delete", branch, &id).await
    }

    /// Commits that were made without a branch are lost once `HEAD` leaves
    /// them. `next` is a commit that a new branch will keep.
    pub(super) async fn backup_loose(&self, next: Option<&str>) -> Result<()> {
        let named = self.line(&["symbolic-ref", "--quiet", "HEAD"]).await;
        let Some(head) = self.head().await.filter(|_| named.is_err()) else {
            return Ok(());
        };
        // Git can refuse to leave them, and then the user tries again.
        let kept = |b: &Backup| b.action == "switch" && b.commit == head;
        if self.backups().await?.iter().any(kept) || !self.is_loose(&head, next).await? {
            return Ok(());
        }
        self.store_backup("switch", "", &head).await
    }

    /// Whether no branch or tag leads to a commit, and `next` does not either.
    async fn is_loose(&self, commit: &str, next: Option<&str>) -> Result<bool> {
        let mut only_here = vec!["rev-list", "-1", commit, "--not"];
        only_here.extend(["--branches", "--remotes", "--tags"]);
        only_here.extend(next);
        Ok(!self.line(&only_here).await?.is_empty())
    }

    /// The commits that an unfinished rebase moves, as they were. One that was
    /// begun in another program has left no backup yet.
    pub(super) async fn backup_unmoved(&self) -> Result<()> {
        let folder = self.git_dir().await?;
        let old = ["rebase-merge/orig-head", "rebase-apply/orig-head"];
        let Some(old) = old.iter().find_map(|name| read_line(&folder.join(name))) else {
            return Ok(());
        };
        if self.backups().await?.iter().any(|b| b.commit == old) {
            return Ok(());
        }
        let running = self.operation().await?;
        let branch = running.and_then(|running| running.branch);
        if branch.is_none() && !self.is_loose(&old, None).await? {
            return Ok(());
        }
        let branch = branch.unwrap_or_default();
        self.store_backup("rebase", &branch, &old).await
    }

    /// Giving up several picks or reverts goes back to before the first one.
    pub(super) async fn backup_sequence(&self) -> Result<()> {
        let began = read_line(&self.git_dir().await?.join("sequencer/head"));
        if began.is_some() && began != self.head().await {
            self.backup("reset").await?;
        }
        Ok(())
    }

    /// Remembers the commits on the remote that are about to be replaced.
    pub(super) async fn backup_upstream(&self) -> Result<()> {
        // Settings can send a branch to another place than where it gets news.
        let id = match self.resolve("@{push}").await {
            Err(_) => self.resolve("@{upstream}").await,
            id => id,
        };
        let Ok(id) = id else {
            return Ok(());
        };
        let branch = self.status().await?.branch.unwrap_or_default();
        self.store_backup("push", &branch, &id).await
    }

    /// Remembers uncommitted changes of tracked files.
    pub(super) async fn backup_changes(&self) -> Result<Option<String>> {
        let id = self.line(&["stash", "create", "owo-git-agent"]).await?;
        if id.is_empty() {
            return Ok(None);
        }
        self.store_backup("discard", "", &id).await?;
        Ok(Some(id))
    }

    pub(super) async fn store_backup(
        &self,
        action: &str,
        branch: &str,
        commit: &str,
    ) -> Result<()> {
        // Stashes can be dropped on a different branch. Only a snapshot
        // made right here is known to belong to the current branch.
        let current;
        let branch = if action == "discard" && branch.is_empty() {
            current = self
                .line(&["symbolic-ref", "--quiet", "--short", "HEAD"])
                .await
                .unwrap_or_default();
            &current
        } else {
            branch
        };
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

    /// The trial borrows commits, but has no backup references of its own.
    pub(crate) async fn copy_backup(&self, id: &str, copy: &Git) -> Result<()> {
        let backup = self.backup_by_id(id).await?;
        copy.run(&["update-ref", &backup.reference(), &backup.commit])
            .await?;
        Ok(())
    }

    async fn backup_by_id(&self, id: &str) -> Result<Backup> {
        self.backups()
            .await?
            .into_iter()
            .find(|backup| backup.id == id)
            .ok_or_else(|| EngineError::code("backup_missing"))
    }

    /// The overlap check is necessary even when previews are disabled or a
    /// working copy is too large to rehearse.
    pub(crate) async fn check_restore(&self, id: &str) -> Result<()> {
        let backup = self.backup_by_id(id).await?;
        if self.operation().await?.is_some() {
            return Err(EngineError::code("operation_running"));
        }
        if backup.action == "discard" {
            self.restore_discard(&backup.commit, false).await?;
        }
        Ok(())
    }

    /// Goes back to a backup. The state before going back is itself saved.
    pub async fn restore_backup(&self, id: &str) -> Result<()> {
        let backup = self.backup_by_id(id).await?;
        if self.operation().await?.is_some() {
            return Err(EngineError::code("operation_running"));
        }
        match backup.action.as_str() {
            "discard" | "stash" => {
                let kept = [backup.commit.clone()];
                self.spare(&[Writes::Commits(&kept)]).await?;
                if backup.action == "discard" && self.restore_discard(&backup.commit, true).await? {
                    return Ok(());
                }
                if let Err(error) = self.run(&["stash", "apply", &backup.commit]).await {
                    let conflicts = self.status().await?.conflicts;
                    if conflicts.is_empty() {
                        return Err(error);
                    }
                    let paths: Vec<_> = conflicts.into_iter().map(|one| one.path).collect();
                    return Err(EngineError::new("git_would_overwrite", paths.join("\n")));
                }
            }
            "delete" => self.branch_for(backup.branch, &backup.commit).await?,
            // The branch here has its own commits, which must not move.
            "push" => {
                let name = format!("{}-from-remote", backup.branch);
                self.branch_for(name, &backup.commit).await?;
            }
            "switch" => self.branch_for(LOOSE.to_owned(), &backup.commit).await?,
            _ => {
                let current = self.status().await?.branch.unwrap_or_default();
                if current != backup.branch {
                    // It belongs to no branch that one could switch to.
                    if backup.branch.is_empty() {
                        return self.branch_for(LOOSE.to_owned(), &backup.commit).await;
                    }
                    let known = format!("refs/heads/{}", backup.branch);
                    if self.resolve(&known).await.is_err() {
                        return self.branch_for(backup.branch, &backup.commit).await;
                    }
                    return Err(EngineError::new("backup_other_branch", backup.branch));
                }
                self.spare_moving_to(&backup.commit).await?;
                let before = self.head().await;
                // `--keep` stops instead of overwriting uncommitted work.
                self.run(&["reset", "--keep", &backup.commit])
                    .await
                    .map_err(|error| EngineError::new("git_would_overwrite", error.detail))?;
                // Only now: what has not worked must leave nothing in the list.
                if let Some(before) = before {
                    self.store_backup("restore", &current, &before).await?;
                }
            }
        }
        Ok(())
    }

    /// Creates a branch without switching to it, with a number if its name is
    /// in use.
    async fn branch_for(&self, base: String, commit: &str) -> Result<()> {
        let known = self.branches().await?;
        let mut names =
            std::iter::once(base.clone()).chain((2..).map(|number| format!("{base}-{number}")));
        let free = names.find(|name| known.iter().all(|branch| branch.name != *name));
        let name = free.unwrap_or(base);
        self.run(&["branch", "--", &name, commit]).await?;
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
