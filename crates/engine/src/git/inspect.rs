//! Read-only questions: status, differences, history.

use std::path::{Path, PathBuf};

use owo_git_domain::diff::{FileDiff, fingerprint, parse_diff, untracked_diff};
use owo_git_domain::history::{Commit, LOG_FORMAT, parse_log};
use owo_git_domain::labels::Label;
use owo_git_domain::status::{FileChange, Status, change_kind, parse_status};
use owo_git_domain::time::rfc3339_from_git;
use serde::Serialize;

use super::past::ends;
use super::{Git, check_revision};
use crate::error::{EngineError, Result};

/// Untracked files above this size are not read for display.
const MAX_FILE_BYTES: u64 = 2_000_000;

pub(super) const DIFF_OPTIONS: [&str; 5] = [
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--find-renames",
    "-U3",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationKind {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

/// A merge, rebase, cherry-pick or revert that waits for the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Operation {
    pub kind: OperationKind,
    /// Which commit of a rebase is being applied, counted from one.
    pub step: Option<u32>,
    pub total: Option<u32>,
    /// Branch being rebased. HEAD is detached while the rebase runs.
    pub branch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitRef {
    pub id: String,
    pub subject: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitDetail {
    #[serde(flatten)]
    pub commit: Commit,
    pub message: String,
    /// Who made this version of the commit, and when. After a rebase that is
    /// somebody else than the author, or later.
    pub committer: String,
    pub committer_email: String,
    pub committed_at: String,
    /// Branches and tags that point here.
    pub labels: Vec<Label>,
    pub files: Vec<FileChange>,
}

#[derive(Debug, Clone, Default)]
pub struct LogQuery {
    /// All branches, remotes and tags instead of the current branch.
    pub all: bool,
    pub search: Option<String>,
    pub path: Option<String>,
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LogPage {
    pub commits: Vec<Commit>,
    /// Pass it on to get the next page. `None` means this was the last one.
    pub next_cursor: Option<String>,
}

impl Git {
    pub async fn status(&self) -> Result<Status> {
        let args = [
            "status",
            "--porcelain=v2",
            "--branch",
            "--show-stash",
            "-z",
            "--untracked-files=all",
        ];
        Ok(parse_status(&self.run(&args).await?))
    }

    /// Top folder of the working tree that contains `path`.
    pub async fn root(&self) -> Result<PathBuf> {
        let root = self.line(&["rev-parse", "--show-toplevel"]).await?;
        if root.is_empty() {
            return Err(EngineError::code("git_not_a_repository"));
        }
        Ok(PathBuf::from(root))
    }

    pub(super) async fn git_dir(&self) -> Result<PathBuf> {
        let line = self.line(&["rev-parse", "--absolute-git-dir"]).await?;
        Ok(PathBuf::from(line))
    }

    pub async fn operation(&self) -> Result<Option<Operation>> {
        let git_dir = self.git_dir().await?;
        let simple = |kind| Operation {
            kind,
            step: None,
            total: None,
            branch: None,
        };
        // A rebase that stops on a commit also leaves CHERRY_PICK_HEAD, so it
        // has to be checked first.
        for (folder, step, total) in [
            ("rebase-merge", "msgnum", "end"),
            ("rebase-apply", "next", "last"),
        ] {
            let folder = git_dir.join(folder);
            if !folder.is_dir() || folder.join("applying").exists() {
                continue;
            }
            let number = |name: &str| read_line(&folder.join(name)).and_then(|n| n.parse().ok());
            return Ok(Some(Operation {
                kind: OperationKind::Rebase,
                step: number(step),
                total: number(total),
                branch: read_line(&folder.join("head-name"))
                    .and_then(|name| name.strip_prefix("refs/heads/").map(str::to_owned)),
            }));
        }
        let kind = if git_dir.join("MERGE_HEAD").exists() {
            OperationKind::Merge
        } else if git_dir.join("CHERRY_PICK_HEAD").exists() {
            OperationKind::CherryPick
        } else if git_dir.join("REVERT_HEAD").exists() {
            OperationKind::Revert
        } else {
            return Ok(None);
        };
        Ok(Some(simple(kind)))
    }

    /// Difference of one file: index against HEAD, or folder against index.
    pub async fn file_diff(&self, path: &str, staged: bool, untracked: bool) -> Result<FileDiff> {
        if untracked {
            let file = self.inside(path)?;
            let info = match tokio::fs::symlink_metadata(&file).await {
                // Just deleted. Git finds no difference either then.
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    return Ok(parse_diff(path, b""));
                }
                info => info?,
            };
            if !info.is_file() || info.len() > MAX_FILE_BYTES {
                let version = format!("{}-{:?}", info.len(), info.modified().ok());
                return Ok(FileDiff::without_content(path, info.is_file(), version));
            }
            return Ok(untracked_diff(path, &tokio::fs::read(&file).await?));
        }
        let mut args = vec!["diff"];
        args.extend(DIFF_OPTIONS);
        if staged {
            args.push("--cached");
        }
        args.extend(["--", path]);
        Ok(parse_diff(path, &self.run(&args).await?))
    }

    /// Changes of several files as one text: what is staged, or everything
    /// since the last commit.
    pub async fn changes_text(&self, paths: &[String], staged: bool) -> Result<String> {
        if paths.is_empty() {
            return Ok(String::new());
        }
        let mut args = vec!["diff"];
        args.extend(DIFF_OPTIONS);
        args.extend([if staged { "--cached" } else { "HEAD" }, "--"]);
        args.extend(paths.iter().map(String::as_str));
        Ok(String::from_utf8_lossy(&self.run(&args).await?).into_owned())
    }

    /// One page of the history. A cursor names the branch tips it was made
    /// for: if one of them moved since, pages would overlap or leave a gap, so
    /// the caller has to start again.
    pub async fn log_page(&self, query: &LogQuery, cursor: Option<&str>) -> Result<LogPage> {
        let tips = self.tips(query.all).await?;
        let skip: u32 = match cursor.map(|cursor| cursor.split_once('.')) {
            None => 0,
            Some(Some((known, skip))) if known == tips => skip
                .parse()
                .map_err(|_| EngineError::new("bad_request", skip))?,
            Some(_) => return Err(EngineError::code("cursor_expired")),
        };
        // One more tells whether there is another page.
        let mut commits = self.read_log(query, skip, query.limit + 1).await?;
        let has_more = commits.len() > query.limit as usize;
        commits.truncate(query.limit as usize);
        Ok(LogPage {
            commits,
            next_cursor: has_more.then(|| format!("{tips}.{}", skip + query.limit)),
        })
    }

    /// Changes when a branch that is part of the history moves.
    pub async fn tips(&self, all: bool) -> Result<String> {
        let mut state = self.head().await.unwrap_or_default().into_bytes();
        if all {
            let args = [
                "for-each-ref",
                "--format=%(objectname)",
                "refs/heads",
                "refs/remotes",
                "refs/tags",
            ];
            state.extend(self.run(&args).await?);
        }
        Ok(fingerprint(&state))
    }

    pub async fn log(&self, query: &LogQuery) -> Result<Vec<Commit>> {
        self.read_log(query, 0, query.limit).await
    }

    async fn read_log(&self, query: &LogQuery, skip: u32, limit: u32) -> Result<Vec<Commit>> {
        let skip = format!("--skip={skip}");
        let limit = format!("--max-count={limit}");
        let search = query.search.as_ref().map(|text| format!("--grep={text}"));
        let mut args = vec!["log", "-z", "--date-order", LOG_FORMAT, &skip, &limit];
        if let Some(search) = &search {
            args.extend(["--regexp-ignore-case", "--fixed-strings", search]);
        }
        args.extend(ends(query.all));
        args.push("--");
        args.extend(query.path.as_deref());
        match self.run(&args).await {
            Ok(output) => Ok(parse_log(&output)),
            // A repository without commits has a history: an empty one.
            Err(_) if self.head().await.is_none() => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    /// Commits in a range such as `main..HEAD`, newest first.
    pub(super) async fn range(&self, range: &str, path: &str, limit: u32) -> Result<Vec<Commit>> {
        let limit = format!("--max-count={limit}");
        let mut args = vec!["log", "-z", LOG_FORMAT, &limit, range, "--"];
        if !path.is_empty() {
            args.push(path);
        }
        Ok(parse_log(&self.run(&args).await?))
    }

    pub async fn head(&self) -> Option<String> {
        self.resolve("HEAD").await.ok()
    }

    /// Full commit id of a branch, tag or abbreviated id.
    pub(super) async fn resolve(&self, revision: &str) -> Result<String> {
        check_revision(revision)?;
        let commit = format!("{revision}^{{commit}}");
        self.line(&[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &commit,
        ])
        .await
        .map_err(|_| EngineError::new("git_unknown_revision", revision))
    }

    pub(super) async fn commit_ref(&self, revision: &str) -> Result<CommitRef> {
        let id = self.resolve(revision).await?;
        let subject = self.line(&["show", "-s", "--format=%s", &id]).await?;
        Ok(CommitRef { id, subject })
    }

    pub async fn commit_detail(&self, revision: &str) -> Result<CommitDetail> {
        let id = self.resolve(revision).await?;
        let output = self
            .run(&["log", "-z", "--max-count=1", LOG_FORMAT, &id])
            .await?;
        let commit = parse_log(&output)
            .into_iter()
            .next()
            .ok_or_else(|| EngineError::new("git_unknown_revision", revision))?;
        let facts = self
            .line(&["show", "-s", "--format=%cn%x1f%ce%x1f%ct%x1f%B", &id])
            .await?;
        let mut facts = facts.splitn(4, '\x1f').map(str::to_owned);
        let mut next = || facts.next().unwrap_or_default();
        let (committer, committer_email, committed_at) = (next(), next(), next());
        let message = next();
        let labels = self.labels(&id).await?;
        let parent = self.parent_or_empty(&commit).await?;
        let names = self
            .run(&[
                "diff",
                "--name-status",
                "--find-renames",
                "-z",
                &parent,
                &id,
            ])
            .await?;
        Ok(CommitDetail {
            commit,
            message,
            committer,
            committer_email,
            committed_at: rfc3339_from_git(&committed_at),
            labels,
            files: parse_name_status(&names),
        })
    }

    /// Difference of one file in a commit. A merge is compared with its first
    /// parent: that is what the merge changed on the branch.
    pub async fn commit_diff(
        &self,
        revision: &str,
        path: &str,
        old_path: Option<&str>,
    ) -> Result<FileDiff> {
        let detail = self.commit_detail(revision).await?;
        let parent = self.parent_or_empty(&detail.commit).await?;
        let mut args = vec!["diff"];
        args.extend(DIFF_OPTIONS);
        args.extend([parent.as_str(), detail.commit.id.as_str(), "--"]);
        args.extend(old_path);
        args.push(path);
        Ok(parse_diff(path, &self.run(&args).await?))
    }

    /// Names of tracked files, for an overview of the project.
    pub async fn tracked_files(&self, limit: usize) -> Result<Vec<String>> {
        let output = self.run(&["ls-files", "-z"]).await?;
        let text = String::from_utf8_lossy(&output);
        let names = text.split('\0').filter(|name| !name.is_empty());
        Ok(names.take(limit).map(str::to_owned).collect())
    }

    async fn parent_or_empty(&self, commit: &Commit) -> Result<String> {
        match commit.parents.first() {
            Some(parent) => Ok(parent.clone()),
            None => self.empty_tree().await,
        }
    }

    /// Id of the tree without files. It depends on the hash the repository uses.
    pub(super) async fn empty_tree(&self) -> Result<String> {
        self.line(&["hash-object", "-t", "tree", "--stdin"]).await
    }

    /// Joins a path from the interface to the repository and refuses anything
    /// that leaves it.
    pub(super) fn inside(&self, path: &str) -> Result<PathBuf> {
        let relative = Path::new(path);
        let plain = relative
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)));
        if path.is_empty() || !plain || relative.starts_with(".git") {
            return Err(EngineError::new("bad_path", path));
        }
        Ok(self.path.join(relative))
    }
}

pub(super) fn read_line(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    Some(text.trim().to_owned())
}

pub(super) fn parse_name_status(output: &[u8]) -> Vec<FileChange> {
    let text = String::from_utf8_lossy(output);
    let mut fields = text.split('\0');
    let mut files = Vec::new();
    while let Some(status) = fields.next() {
        let Some(kind) = status.chars().next().and_then(change_kind) else {
            break;
        };
        let two_paths = status.starts_with(['R', 'C']);
        let old_path = if two_paths { fields.next() } else { None };
        let Some(path) = fields.next() else { break };
        files.push(FileChange {
            path: path.to_owned(),
            old_path: old_path.map(str::to_owned),
            kind,
            submodule: None,
        });
    }
    files
}
