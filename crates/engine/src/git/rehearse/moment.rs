//! The state of a repository at one moment, and what two of them have to do
//! with each other.

use std::collections::HashMap;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use owo_git_domain::history::{Commit, LOG_FORMAT, parse_log};
use owo_git_domain::rehearsal::{Moment, Picture, Pointer, Rehearsal, Touched, draw, moved};
use owo_git_domain::status::{ChangeKind, FileChange};
use sha2::{Digest, Sha256};

use super::MOST_FILES;
use crate::error::{EngineError, Result};
use crate::git::Git;

/// Stands for all that somebody has seen.
pub(crate) fn stamp(seen: &[Vec<u8>]) -> String {
    let mut digest = Sha256::new();
    for part in seen {
        digest.update((part.len() as u64).to_le_bytes());
        digest.update(part);
    }
    URL_SAFE_NO_PAD.encode(digest.finalize())
}

impl Git {
    /// Stands for the state of the repository. It is another one as soon as a
    /// branch, a tag, a stash or the list of changed files is different.
    pub async fn state(&self) -> Result<String> {
        let refs = [
            "for-each-ref",
            "--format=%(objectname) %(refname)",
            "refs/heads",
            "refs/remotes",
            "refs/tags",
        ];
        let status = ["status", "--porcelain=v2", "-z", "--branch"];
        let stashes = ["stash", "list", "--format=%H"];
        let mut seen = Vec::new();
        for args in [&refs[..], &status, &stashes] {
            seen.push(self.run(args).await?);
        }
        Ok(stamp(&seen))
    }

    /// Refuses if the user agreed to something in another state. Call it after
    /// taking the lock. `None` comes from requests that asked nobody.
    pub async fn is_still(&self, seen: Option<&str>) -> Result<()> {
        match seen {
            Some(seen) if seen != self.state().await? => {
                Err(EngineError::code("git_state_changed"))
            }
            _ => Ok(()),
        }
    }

    /// Where all branches, tags and stashes point now.
    pub async fn moment(&self) -> Result<Moment> {
        let args = [
            "for-each-ref",
            "--format=%(objectname) %(refname) %(*objectname)",
            "refs/heads",
            "refs/remotes",
            "refs/tags",
            "refs/stash",
        ];
        let output = self.run(&args).await?;
        let text = String::from_utf8_lossy(&output);
        let mut tags = HashMap::new();
        let mut pointers = Vec::new();
        for line in text.lines() {
            let mut words = line.split(' ');
            let (Some(commit), Some(name)) = (words.next(), words.next()) else {
                continue;
            };
            if let Some(behind) = words.next().filter(|word| !word.is_empty()) {
                tags.insert(commit.to_owned(), behind.to_owned());
            }
            pointers.push(Pointer {
                name: name.to_owned(),
                commit: commit.to_owned(),
            });
        }
        let status = self.status().await?;
        let list = |files: Vec<FileChange>| files.into_iter().take(MOST_FILES).map(touch).collect();
        let branch = self.line(&["symbolic-ref", "--quiet", "HEAD"]).await.ok();
        let short = |name: String| name.trim_start_matches("refs/heads/").to_owned();
        Ok(Moment {
            pointers,
            tags,
            head: self.head().await,
            branch: branch.map(short),
            unstaged: list(status.unstaged),
            staged: list(status.staged),
        })
    }

    pub(super) async fn touched(&self, files: &str) -> Result<Vec<Touched>> {
        let now = self.snapshot().await?;
        let changes = self.changed_between(files, &now).await?;
        Ok(changes.into_iter().take(MOST_FILES).map(touch).collect())
    }

    /// The commits both moments differ in, and the one they have in common.
    async fn around(&self, before: &Moment, after: &Moment) -> Result<Vec<Commit>> {
        let moved = moved(before, after);
        let mut tips: Vec<&str> = [&before.head, &after.head]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect();
        for moment in [before, after] {
            let pointers = moment.pointers.iter();
            let gone = pointers.filter(|p| moved.contains(&p.name));
            // A stash is a merge with commits of its own, which say nothing.
            let gone = gone.filter(|p| p.name != "refs/stash");
            tips.extend(gone.map(|p| p.commit.as_str()));
        }
        tips.sort_unstable();
        tips.dedup();
        if tips.is_empty() {
            return Ok(Vec::new());
        }
        let mut args = vec!["merge-base", "--octopus"];
        args.extend(&tips);
        let base = self.line(&args).await.ok();
        let rest = base.map(|base| format!("^{base}^@"));
        let mut args = vec!["log", "-z", LOG_FORMAT, "--topo-order", "--max-count=60"];
        args.extend(&tips);
        args.extend(rest.as_deref());
        args.push("--");
        Ok(parse_log(&self.run(&args).await?))
    }

    /// Draws both. The commits of both have to be here.
    pub(super) async fn pictures(
        &self,
        before: &Moment,
        after: &Moment,
    ) -> Result<(Picture, Picture)> {
        let mut tags = before.tags.clone();
        tags.extend(after.tags.clone());
        let (before, after) = (before.to_commits(&tags), after.to_commits(&tags));
        let commits = self.around(&before, &after).await?;
        Ok(draw(&before, &after, &commits))
    }

    /// For what does not change any files here.
    pub async fn compare_moments(&self, before: &Moment, after: &Moment) -> Result<Rehearsal> {
        let (before, after) = self.pictures(before, after).await?;
        Ok(Rehearsal {
            before,
            after,
            ..Rehearsal::default()
        })
    }
}

fn touch(file: FileChange) -> Touched {
    let kind = match file.kind {
        ChangeKind::Added => 'A',
        ChangeKind::Modified => 'M',
        ChangeKind::Deleted => 'D',
        ChangeKind::Renamed => 'R',
        ChangeKind::Copied => 'C',
        ChangeKind::TypeChanged => 'T',
        ChangeKind::Untracked => 'U',
    };
    let path = file.path;
    Touched { kind, path }
}
