//! Remembers a commit before a command that could lose it.
//!
//! Backups are references under `refs/owo-backup/<time>/<action>/<branch>`.
//! They stay on this computer: `git push` does not send them.

use std::time::{SystemTime, UNIX_EPOCH};

use owo_git_domain::git_command::Operation;
use owo_git_domain::time::rfc3339;
use serde::Serialize;

use super::Git;
use super::inspect::read_line;
use crate::error::{EngineError, Result};

const PREFIX: &str = "refs/owo-backup/";
const KEEP: usize = 100;
/// Options of a push that take nothing away.
const ADDING: [&str; 6] = [
    "-u",
    "--set-upstream",
    "--tags",
    "--follow-tags",
    "-q",
    "-v",
];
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

    /// Before an agent does something the user has agreed to, or did not want
    /// to be asked about. What only adds something needs no way back.
    pub async fn keep_before(&self, operation: Operation, args: &[String]) -> Result<()> {
        use Operation::{Branch, Commit, Fetch, Push, Stage, Tag};
        match operation {
            // What others have replaced on the server is not known before.
            Stage | Fetch => return Ok(()),
            Push => return self.keep_replaced(args).await,
            Tag => return self.keep_tagged(args).await,
            _ => {}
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
        self.backup_unmoved().await?;
        if operation != Commit && self.head().await.is_some() {
            self.keep_for_later().await?;
        }
        Ok(())
    }

    /// Remote branches that a push replaces or deletes. An ordinary one only adds.
    async fn keep_replaced(&self, args: &[String]) -> Result<()> {
        // Git takes `--del` for `--delete`, so what is harmless is listed.
        let adds =
            |word: &String| ADDING.contains(&word.as_str()) || !word.starts_with(['-', '+', ':']);
        if args.iter().all(adds) {
            return Ok(());
        }
        let target = |word: &str| -> String {
            let word = word.rsplit(':').next().unwrap_or_default();
            let word = word.trim_start_matches('+');
            word.trim_start_matches("refs/heads/").to_owned()
        };
        let targets: Vec<String> = args.iter().map(|word| target(word)).collect();
        let mut found = false;
        for branch in self.branches().await? {
            let Some((_, name)) = branch.name.split_once('/').filter(|_| branch.remote) else {
                continue;
            };
            if targets.iter().any(|target| target == name) {
                self.store_backup("push", name, &branch.head).await?;
                found = true;
            }
        }
        if found {
            Ok(())
        } else {
            self.backup_upstream().await
        }
    }

    /// Commits that only a tag leads to, before it is deleted or moved.
    async fn keep_tagged(&self, args: &[String]) -> Result<()> {
        for tag in self.tags().await? {
            if !args.contains(&tag.name) {
                continue;
            }
            // A tag can also mark a file, which is no commit to go back to.
            let Ok(commit) = self.resolve(&format!("refs/tags/{}", tag.name)).await else {
                continue;
            };
            let only_here = [
                "rev-list",
                "-1",
                &commit,
                "--not",
                "--branches",
                "--remotes",
            ];
            if !self.line(&only_here).await?.is_empty() {
                self.store_backup("switch", "", &commit).await?;
            }
        }
        Ok(())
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

    async fn forget_newest_backup(&self) -> Result<()> {
        if let Some(newest) = self.backups().await?.first() {
            self.run(&["update-ref", "-d", &newest.reference()]).await?;
        }
        Ok(())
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
                    return Err(EngineError::new("backup_other_branch", backup.branch));
                }
                self.backup("restore").await?;
                // `--keep` stops instead of overwriting uncommitted work.
                if let Err(error) = self.run(&["reset", "--keep", &backup.commit]).await {
                    // Nothing moved. The wanted backup stays on top of the list.
                    self.forget_newest_backup().await?;
                    return Err(EngineError::new("git_would_overwrite", error.detail));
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
