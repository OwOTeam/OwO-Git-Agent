//! What the operations of this program write, for asking before they begin.

use owo_git_domain::advice::Strategy;

use super::Writes;
use crate::error::{EngineError, Result};
use crate::git::inspect::{OperationKind, read_line};
use crate::git::{Git, OperationStep};

impl Git {
    /// The same for going from here to another commit.
    pub(in crate::git) async fn spare_moving_to(&self, target: &str) -> Result<()> {
        let now = match self.head().await {
            Some(head) => head,
            None => self.empty_tree().await?,
        };
        self.spare(&[Writes::Between(&now, target)]).await
    }

    /// The same for a merge or a rebase with `source`.
    pub(in crate::git) async fn spare_integrating(
        &self,
        source: &str,
        strategy: Strategy,
    ) -> Result<()> {
        if self.only_here().await?.is_empty() {
            return Ok(());
        }
        let theirs = self.resolve(source).await?;
        let Some(ours) = self.head().await else {
            return self.spare_moving_to(&theirs).await;
        };
        let scratch = self.scratch().await?;
        let (tree, commits);
        let mut writes = Vec::new();
        if self.status().await?.has_tracked_changes() {
            // They are put aside first, which goes back to the last commit.
            writes.push(Writes::All(&ours));
        }
        let mut news = self.count(&[&theirs, "--not", &ours]).await? > 0;
        if strategy == Strategy::Rebase {
            // Our merges are taken apart, even if there is nothing new.
            news |= self.count(&["--merges", &ours, "--not", &theirs]).await? > 0;
        }
        match strategy {
            Strategy::FastForward if news => writes.push(Writes::Between(&ours, &theirs)),
            Strategy::Rebase if news => {
                commits = self.commits_to_replay(&ours, &theirs).await?;
                writes.push(Writes::Between(&ours, &theirs));
                writes.push(Writes::Commits(&commits));
            }
            Strategy::Merge if news => {
                // Without anything in common, Git refuses, and says why.
                if let Ok((merged, _)) = self.rehearse(&scratch, &ours, &theirs, None).await {
                    tree = merged;
                    writes.push(Writes::Merged(&ours, &scratch, &tree));
                }
            }
            _ => {}
        }
        self.spare(&writes).await
    }

    /// The same for going on with an operation that has stopped.
    pub(in crate::git) async fn spare_stepping(
        &self,
        kind: OperationKind,
        step: OperationStep,
        keep: &[String],
    ) -> Result<()> {
        let folder = self.git_dir().await?;
        let (began, todo) = match kind {
            OperationKind::Rebase => ("rebase-merge/orig-head", "rebase-merge/git-rebase-todo"),
            _ => ("sequencer/head", "sequencer/todo"),
        };
        if step == OperationStep::Abort {
            let began = read_line(&folder.join(began));
            let began = began.or_else(|| read_line(&folder.join("rebase-apply/orig-head")));
            let back = began.unwrap_or_else(|| "HEAD".to_owned());
            return self.spare(&[Writes::All(&back)]).await;
        }
        let list = std::fs::read_to_string(folder.join(todo)).unwrap_or_default();
        if !keep.is_empty()
            && (folder.join("rebase-merge/autostash").exists()
                || folder.join("rebase-apply").exists())
        {
            return Err(EngineError::code("git_dirty"));
        }
        let (mut commits, mut backwards) = (Vec::new(), Vec::new());
        for line in list.lines() {
            // Such as `pick <commit> # <subject>`, or `fixup -C <commit>`.
            let mut words = line.split_whitespace();
            let what = words.next().unwrap_or_default();
            if !keep.is_empty() && !what.is_empty() && !what.starts_with('#') && what != "pick" {
                return Err(EngineError::code("git_dirty"));
            }
            let Some(commit) = words.find(|word| !word.starts_with('-')) else {
                continue;
            };
            if let Ok(id) = self.resolve(commit).await {
                let list = match what {
                    "revert" => &mut backwards,
                    _ => &mut commits,
                };
                list.push(id);
            } else if !keep.is_empty() && what == "pick" {
                return Err(EngineError::code("git_dirty"));
            }
        }
        // Never set aside work that a later pick may replace or delete.
        if !keep.is_empty() && !commits.is_empty() {
            let args = [
                "diff-tree",
                "--stdin",
                "--root",
                "--no-commit-id",
                "-r",
                "--no-renames",
                "--name-only",
                "-z",
            ];
            let ids = commits.join("\n") + "\n";
            let changed = self.run_with_input(&args, ids.as_bytes()).await?;
            for name in String::from_utf8_lossy(&changed).split_terminator('\0') {
                if keep.iter().any(|path| path == name) {
                    return Err(EngineError::new("git_dirty", name));
                }
            }
        }
        let mut writes = vec![Writes::Commits(&commits), Writes::Backwards(&backwards)];
        if step == OperationStep::Skip {
            writes.push(Writes::All("HEAD"));
        }
        self.spare(&writes).await
    }
}
