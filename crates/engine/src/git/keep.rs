//! What a command of an agent takes away is saved before it runs. A preview
//! promises that, and without a preview nobody has seen it coming.

use std::path::Path;

use owo_git_domain::git_command::{
    Operation, Parts, moves, parts, pushes_all, pushes_to, replaces,
};
use owo_git_domain::trial;

use super::Git;
use super::backup::KEEP;
use crate::error::Result;

/// Options of a push that take nothing away.
const ADDING: [&str; 6] = [
    "-u",
    "--set-upstream",
    "--tags",
    "--follow-tags",
    "-q",
    "-v",
];

/// What `git stash` does without taking one off the list for good. `pop` puts it
/// into the folder.
const KEEPS_STASHES: [&str; 5] = ["apply", "branch", "pop", "push", "save"];
/// What `git worktree` does without taking a folder or its record away.
const KEEPS_FOLDERS: [&str; 4] = ["lock", "move", "repair", "unlock"];
/// More stashes than this do not go at once. They would push each other and all
/// older backups out of the list.
const MOST_STASHES: usize = KEEP / 2;

impl Git {
    /// Before an agent does something the user has agreed to, or did not want
    /// to be asked about. What only adds something needs no way back. `args` are
    /// all words of the command, see `Wish::words`.
    pub async fn keep_before(&self, operation: Operation, args: &[String]) -> Result<()> {
        use Operation::{Branch, Commit, Fetch, Push, Stage, Tag};
        let Some(Parts { name, rest, .. }) = parts(args) else {
            return Ok(());
        };
        match operation {
            Stage => return Ok(()),
            Push => return self.keep_replaced(rest).await,
            Tag => return self.keep_tagged(rest).await,
            _ => {}
        }
        let current = self.status().await?.branch;
        // What others have replaced on the server is not known before a fetch.
        let alone = matches!(operation, Branch | Fetch);
        for branch in self.branches().await? {
            // The present one is saved below.
            let other = alone || current.as_ref() != Some(&branch.name);
            if !branch.remote && other && moves(operation, name, rest, &branch.name) {
                self.store_backup("task", &branch.name, &branch.head)
                    .await?;
            }
        }
        if alone {
            return Ok(());
        }
        self.keep_stashes(name, rest).await?;
        let what = rest.first().map_or("", String::as_str);
        if name == "worktree" && !KEEPS_FOLDERS.contains(&what) {
            // A new folder only takes the place of one that is gone.
            self.keep_loose_commits(what == "add").await?;
        }
        self.backup("task").await?;
        self.backup_unmoved().await?;
        if operation != Commit && self.head().await.is_some() {
            self.keep_for_later().await?;
        }
        Ok(())
    }

    /// Stashes that a command takes off their list, the newest first. Nothing else
    /// leads to them.
    async fn dropped_stashes(&self, name: &str, rest: &[String]) -> Result<Vec<String>> {
        let mut one = None;
        match name {
            "stash" => {
                let words = trial::read(name, rest).map(|read| read.words);
                match words.as_deref() {
                    Some([]) => return Ok(Vec::new()),
                    Some([what, ..]) if KEEPS_STASHES.contains(what) => return Ok(Vec::new()),
                    Some(["drop"]) => one = Some("0"),
                    Some(["drop", which]) => one = Some(which),
                    _ => {}
                }
            }
            // The list is the reflog of `refs/stash`.
            "reflog" => {}
            "update-ref" if rest.iter().any(|word| word.contains("stash")) => {}
            _ => return Ok(Vec::new()),
        }
        let all = self.line(&["stash", "list", "--format=%H"]).await?;
        let mut dropped: Vec<String> = all.lines().map(str::to_owned).collect();
        if let Some(which) = one {
            let number = which.trim_start_matches("refs/");
            let number = number.trim_start_matches("stash@{").trim_end_matches('}');
            // Another way to name one, such as a time, can mean any of them.
            if let Ok(at) = number.parse::<usize>() {
                dropped = dropped.into_iter().skip(at).take(1).collect();
            }
        }
        Ok(dropped)
    }

    /// Their names, if there are too many of them for the list of backups.
    pub(super) async fn too_many_stashes(
        &self,
        name: &str,
        rest: &[String],
    ) -> Result<Vec<String>> {
        let count = self.dropped_stashes(name, rest).await?.len();
        let names = (0..count).map(|at| format!("stash@{{{at}}}"));
        Ok(match count > MOST_STASHES {
            true => names.collect(),
            false => Vec::new(),
        })
    }

    async fn keep_stashes(&self, name: &str, rest: &[String]) -> Result<()> {
        let mut wanted = self.dropped_stashes(name, rest).await?;
        let known = self.backups().await?;
        wanted.retain(|commit| known.iter().all(|backup| backup.commit != *commit));
        // The newest one last, so that it is on top of the list again.
        for commit in wanted.iter().rev() {
            self.store_backup("stash", "", commit).await?;
        }
        Ok(())
    }

    /// Commits in further folders that have no branch. The only note about them
    /// goes with the folder, or with the record of one that is gone.
    async fn keep_loose_commits(&self, only_gone: bool) -> Result<()> {
        for one in self.checkouts().await?.into_iter().skip(1) {
            let (None, Some(head)) = (&one.branch, &one.head) else {
                continue;
            };
            if only_gone && !one.lost {
                continue;
            }
            if self.only_at(head, 1).await?.is_empty() {
                continue;
            }
            let folder = Path::new(&one.path).file_name().unwrap_or_default();
            let name = format!("from-{}", folder.to_string_lossy());
            self.keep_commits(&name, head).await?;
        }
        Ok(())
    }

    /// Remote branches that a push replaces or deletes. An ordinary one only adds.
    async fn keep_replaced(&self, rest: &[String]) -> Result<()> {
        // Git takes `--del` for `--delete`, so what is harmless is listed.
        let adds =
            |word: &String| ADDING.contains(&word.as_str()) || !word.starts_with(['-', '+', ':']);
        if rest.iter().all(adds) {
            return Ok(());
        }
        let current = self.status().await?.branch;
        let mut remote = pushes_to(rest).map(|remote| format!("{remote}/"));
        if let Some(name) = pushes_to(rest)
            && !self.has_remote(name).await?
        {
            // An address, which can be that of any of them.
            remote = None;
        }
        let all = pushes_all(rest);
        let mut said = all;
        for branch in self.branches().await?.iter().filter(|one| one.remote) {
            let name = match &remote {
                Some(remote) => branch.name.strip_prefix(remote.as_str()),
                None => branch.name.split_once('/').map(|(_, name)| name),
            };
            let Some(name) = name else {
                continue;
            };
            let replaced = replaces(rest, current.as_deref(), name);
            said |= replaced.is_some();
            // Of all branches, only those that have something of their own.
            if replaced == Some(true) || (all && self.is_only_there(&branch.head).await?) {
                self.store_backup("push", name, &branch.head).await?;
            }
        }
        if said {
            Ok(())
        } else {
            self.backup_upstream().await
        }
    }

    /// Whether no local branch leads to a commit.
    async fn is_only_there(&self, commit: &str) -> Result<bool> {
        let args = ["rev-list", "-1", commit, "--not", "--branches"];
        Ok(!self.line(&args).await?.is_empty())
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
}
