//! Remembers all files of the working folder, also those Git does not know
//! yet, without touching the index or a branch. An agent then works in the
//! folder, and the difference to the snapshot is what it did.

use std::path::{Path, PathBuf};

use owo_git_domain::diff::{FileDiff, parse_diff};
use owo_git_domain::status::FileChange;
use serde::{Deserialize, Serialize};

use super::inspect::{DIFF_OPTIONS, parse_name_status};
use super::run::{Network, success};
use super::{Git, backup};
use crate::error::{EngineError, Result};

const PREFIX: &str = "refs/owo-task/";

/// The state in which a task began.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beginning {
    /// All files, as a commit that no branch contains.
    pub files: String,
    /// `None` before the first commit.
    pub head: Option<String>,
    pub branch: Option<String>,
}

/// A file that is different, and how: a letter as in `git diff --name-status`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Different {
    kind: char,
    path: String,
}

/// Copies the index together with its time. Git reads a file again that is as
/// old as the index, because it may have changed within the same second. With
/// a newer index it would not, and miss a change that keeps the size.
pub(super) fn copy_index(from: &Path, to: &Path) -> Result<()> {
    let mut own = std::fs::File::open(from)?;
    let time = own.metadata()?.modified()?;
    let mut copy = std::fs::File::create(to)?;
    std::io::copy(&mut own, &mut copy)?;
    copy.set_modified(time)?;
    Ok(())
}

impl Git {
    /// Takes a snapshot and keeps it under this name until it is let go.
    pub async fn begin(&self, task: &str) -> Result<Beginning> {
        // Nothing is left out here. So whatever cannot be noted later is new.
        let files = self.snapshot_without(&[]).await?;
        let name = format!("{PREFIX}{task}");
        self.run(&["update-ref", &name, &files]).await?;
        Ok(Beginning {
            files,
            head: self.head().await,
            branch: self.status().await?.branch,
        })
    }

    pub async fn let_go(&self, task: &str) -> Result<()> {
        let name = format!("{PREFIX}{task}");
        self.run(&["update-ref", "-d", &name]).await?;
        Ok(())
    }

    /// A failed start must not remove work added during the handshake.
    pub(crate) async fn check_beginning(&self, beginning: &Beginning) -> Result<()> {
        let now = self.snapshot().await?;
        let changes = self.changed_between(&beginning.files, &now).await?;
        let status = self.status().await?;
        if status.branch != beginning.branch {
            return Err(EngineError::code("task_other_branch"));
        }
        if status.head != beginning.head {
            return Err(EngineError::code("git_history_changed"));
        }
        // A staged edit can survive even if the working file was restored.
        if !changes.is_empty() || status.changed_files() > 0 {
            return Err(EngineError::code("file_changed"));
        }
        Ok(())
    }

    /// A commit shaped like one of `git stash`: its files are those of the
    /// folder, and its second parent is what was staged. So `git stash apply`
    /// can bring it back. Repositories without a commit are left out, because
    /// Git cannot note them.
    pub async fn snapshot(&self) -> Result<String> {
        if let Ok(files) = self.snapshot_without(&[]).await {
            return Ok(files);
        }
        // If there is none any more, it got its first commit just now. So the
        // second attempt decides in any case.
        let empty = self.repositories_without_commit().await?;
        self.snapshot_without(&empty).await
    }

    async fn snapshot_without(&self, left_out: &[String]) -> Result<String> {
        let folder = tempfile::tempdir()?;
        let index = folder.path().join("index");
        // With a copy, Git only has to read files that changed.
        let own = self.line(&["rev-parse", "--git-path", "index"]).await?;
        let own = self.path().join(own);
        if own.is_file() {
            copy_index(&own, &index)?;
        }
        let index = index.to_string_lossy().into_owned();
        let env = [("GIT_INDEX_FILE", index.as_str())];
        let run = async |args: &[&str]| {
            let output = self.execute(args, None, &env, Network::None).await?;
            let output = success(output)?;
            Ok::<_, EngineError>(String::from_utf8_lossy(&output).trim().to_owned())
        };
        let head = self.head().await;
        // Fails while there are conflicts. Then nothing counts as staged.
        let staged = run(&["write-tree"]).await.ok();
        // Without `--`, or these would be taken for names of files.
        let left_out: Vec<String> = left_out
            .iter()
            .map(|name| format!(":(exclude,top,literal){name}"))
            .collect();
        let mut add = vec!["add", "--all"];
        if !left_out.is_empty() {
            add.push(".");
            add.extend(left_out.iter().map(String::as_str));
        }
        run(&add).await?;
        let files = run(&["write-tree"]).await?;
        let staged = staged.unwrap_or_else(|| files.clone());
        let Some(head) = head else {
            return self.nameless_commit(&files, &[], "Before a task").await;
        };
        let staged = self
            .nameless_commit(&staged, &[&head], "Before a task")
            .await?;
        self.nameless_commit(&files, &[&head, &staged], "Before a task")
            .await
    }

    /// One parent, the index at discard time. Its difference to the new tree
    /// contains precisely the selected working changes, even for staged files.
    pub(super) async fn save_discard(&self, paths: &[String]) -> Result<String> {
        let folder = tempfile::tempdir()?;
        let index = folder.path().join("index");
        let own = self.line(&["rev-parse", "--git-path", "index"]).await?;
        copy_index(&self.path().join(own), &index)?;
        let copy = self.clone().with_index(Some(index));
        let staged = copy.line(&["write-tree"]).await?;
        copy.on_paths(&["add", "--update", "--"], paths).await?;
        let files = copy.line(&["write-tree"]).await?;
        let head = self.head().await;
        let parents = head.as_deref().into_iter().collect::<Vec<_>>();
        let base = self
            .nameless_commit(&staged, &parents, "Before discarding")
            .await?;
        let commit = self
            .nameless_commit(&files, &[&base], "Discarded changes")
            .await?;
        self.store_backup("discard", "", &commit).await?;
        Ok(commit)
    }

    /// Works without a name and an address in the settings of the user.
    async fn nameless_commit(&self, tree: &str, parents: &[&str], subject: &str) -> Result<String> {
        const NAME: &str = "OwO! Git Agent";
        const MAIL: &str = "none@localhost";
        let env = [
            ("GIT_AUTHOR_NAME", NAME),
            ("GIT_AUTHOR_EMAIL", MAIL),
            ("GIT_COMMITTER_NAME", NAME),
            ("GIT_COMMITTER_EMAIL", MAIL),
        ];
        let mut args = vec!["commit-tree", tree, "-m", subject];
        for parent in parents {
            args.extend(["-p", parent]);
        }
        let output = self.execute(&args, None, &env, Network::None).await?;
        let output = success(output)?;
        Ok(String::from_utf8_lossy(&output).trim().to_owned())
    }

    /// Puts folder, index and branch back to the beginning. What is there now
    /// goes into a backup first, and new files into a folder inside `.git`.
    pub async fn take_back(&self, beginning: &Beginning) -> Result<()> {
        let branch = self.status().await?.branch;
        if branch != beginning.branch {
            let expected = beginning.branch.clone().unwrap_or_default();
            return Err(EngineError::new("task_other_branch", expected));
        }
        let now = self.snapshot().await?;
        let head = self.head().await;
        if head.is_some() {
            self.store_backup("discard", "", &now).await?;
        }
        if let Some(before) = &beginning.head
            && head.as_ref() != Some(before)
        {
            self.backup("task").await?;
            // Only the branch. Files and index follow below.
            self.run(&["reset", "--soft", before]).await?;
        }
        let trash = self.trash().await?;
        let mut new = Vec::new();
        // The snapshot does not have them, so they are not among the files.
        for name in self.repositories_without_commit().await? {
            let noted = format!("{}:{name}", beginning.files);
            let args = ["rev-parse", "--verify", "--quiet", &noted];
            if self.run(&args).await.is_err() {
                new.push(name);
            }
        }
        let mut back = Vec::new();
        for file in self.different(&beginning.files, &now).await? {
            if file.kind == 'A' {
                new.push(file.path);
            } else {
                // Git ignores it by now, so the backup does not have it.
                if file.kind == 'D' && self.inside(&file.path)?.is_file() {
                    new.push(file.path.clone());
                }
                back.push(file.path);
            }
        }
        for path in new {
            let target = trash.join(&path);
            if let Some(parent) = target.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            tokio::fs::rename(self.inside(&path)?, target).await?;
        }
        for paths in back.chunks(200) {
            let mut args = vec!["restore", "--worktree", "--source", &beginning.files, "--"];
            args.extend(paths.iter().map(String::as_str));
            self.run(&args).await?;
        }
        if beginning.head.is_some() {
            let staged = format!("{}^2", beginning.files);
            self.run(&["read-tree", &staged]).await?;
        }
        Ok(())
    }

    pub async fn changed_between(&self, before: &str, after: &str) -> Result<Vec<FileChange>> {
        let (before, after) = (self.resolve(before).await?, self.resolve(after).await?);
        let args = [
            "diff",
            "--name-status",
            "-z",
            "--find-renames",
            &before,
            &after,
        ];
        Ok(parse_name_status(&self.run(&args).await?))
    }

    pub async fn diff_between(
        &self,
        before: &str,
        after: &str,
        path: &str,
        old_path: Option<&str>,
    ) -> Result<FileDiff> {
        let (before, after) = (self.resolve(before).await?, self.resolve(after).await?);
        let mut args = vec!["diff"];
        args.extend(DIFF_OPTIONS);
        args.extend([before.as_str(), after.as_str(), "--"]);
        args.extend(old_path);
        args.push(path);
        Ok(parse_diff(path, &self.run(&args).await?))
    }

    /// Backs everything up before a folder is deleted.
    pub async fn keep_for_later(&self) -> Result<()> {
        let now = self.snapshot().await?;
        self.store_backup("discard", "", &now).await
    }

    pub async fn stage_all(&self) -> Result<()> {
        self.run(&["add", "--all"]).await?;
        Ok(())
    }

    /// Without looking for renamed files: each path is put back by itself.
    async fn different(&self, before: &str, after: &str) -> Result<Vec<Different>> {
        let args = [
            "diff-tree",
            "-r",
            "-z",
            "--no-renames",
            "--name-status",
            before,
            after,
        ];
        let output = self.run(&args).await?;
        let text = String::from_utf8_lossy(&output);
        let mut parts = text.split('\0');
        let mut files = Vec::new();
        while let (Some(kind), Some(path)) = (parts.next(), parts.next()) {
            let kind = kind.chars().next().unwrap_or('M');
            let path = path.to_owned();
            files.push(Different { kind, path });
        }
        Ok(files)
    }

    async fn trash(&self) -> Result<PathBuf> {
        let folder = self.git_dir().await?.join("owo-trash");
        Ok(folder.join(backup::timestamp().to_string()))
    }
}
