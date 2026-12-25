//! Looks back: where a commit is, who wrote a line, what HEAD did, and how two
//! branches differ.

use owo_git_domain::blame::{Blame, parse_blame};
use owo_git_domain::contributors::{CONTRIBUTORS_FORMAT, Contributors, gather};
use owo_git_domain::diff::{FileDiff, parse_diff};
use owo_git_domain::history::Commit;
use owo_git_domain::labels::{LABEL_FORMAT, Label, parse_labels};
use owo_git_domain::reflog::{REFLOG_FORMAT, Step, parse_reflog};
use owo_git_domain::status::FileChange;
use serde::Serialize;

use super::Git;
use super::inspect::{DIFF_OPTIONS, parse_name_status};
use crate::error::{EngineError, Result};

const MAX_STEPS: &str = "--max-count=200";
const MAX_COMMITS: u32 = 200;
/// A commit at the beginning of a project is in every branch.
const MAX_BRANCHES: &str = "--count=200";

/// Where the history begins that the list shows: at every branch and tag, or
/// only at the current commit.
pub(super) fn ends(all: bool) -> &'static [&'static str] {
    if all {
        &["--branches", "--remotes", "--tags", "HEAD"]
    } else {
        &["HEAD"]
    }
}

/// What `to` has that `from` does not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Comparison {
    /// Commits only in `to`, and commits only in `from`.
    pub ahead: u32,
    pub behind: u32,
    /// Those of `to`, newest first. At most 200.
    pub commits: Vec<Commit>,
    /// Files changed since both went separate ways.
    pub files: Vec<FileChange>,
}

impl Git {
    /// Branches and tags that point exactly here.
    pub(super) async fn labels(&self, commit: &str) -> Result<Vec<Label>> {
        let here = format!("--points-at={commit}");
        let args = [
            "for-each-ref",
            LABEL_FORMAT,
            &here,
            "refs/heads",
            "refs/remotes",
            "refs/tags",
        ];
        Ok(parse_labels(&self.run(&args).await?))
    }

    /// Branches that have this commit somewhere in their history.
    pub async fn containing(&self, revision: &str) -> Result<Vec<Label>> {
        let with = format!("--contains={}", self.resolve(revision).await?);
        let args = [
            "for-each-ref",
            LABEL_FORMAT,
            MAX_BRANCHES,
            &with,
            "refs/heads",
            "refs/remotes",
        ];
        Ok(parse_labels(&self.run(&args).await?))
    }

    /// Who wrote each line. Without a revision, the file in the folder.
    pub async fn blame(&self, path: &str, revision: Option<&str>) -> Result<Blame> {
        // Refuses paths outside the project.
        self.inside(path)?;
        let commit = match revision {
            Some(revision) => Some(self.resolve(revision).await?),
            None => None,
        };
        let mut args = vec!["blame", "--porcelain"];
        args.extend(commit.as_deref());
        args.extend(["--", path]);
        let output = self.run(&args).await?;
        if output.contains(&0) {
            return Err(EngineError::new("not_text", path));
        }
        Ok(parse_blame(&output))
    }

    /// How many commits the list of the history has, from its first page to the
    /// last.
    pub async fn count_history(&self, all: bool) -> Result<u32> {
        if self.head().await.is_none() {
            // The list is empty then, too.
            return Ok(0);
        }
        let mut args = vec!["rev-list", "--count"];
        args.extend(ends(all));
        args.push("--");
        let count = self.line(&args).await?;
        count
            .parse()
            .map_err(|_| EngineError::new("git_failed", count))
    }

    /// Everybody who worked on the current branch. Merges are left out: their
    /// lines were already counted in the commits they bring together.
    pub async fn contributors(&self) -> Result<Contributors> {
        if self.head().await.is_none() {
            return Ok(Contributors::default());
        }
        let args = [
            "log",
            "--no-merges",
            "--numstat",
            CONTRIBUTORS_FORMAT,
            "HEAD",
        ];
        let output = self.run(&args).await?;
        // A long history takes a moment, and other requests go on meanwhile.
        let counted = tokio::task::spawn_blocking(move || gather(&output)).await;
        counted.map_err(|error| EngineError::new("io_failed", error.to_string()))
    }

    /// Where HEAD was before, newest first.
    pub async fn reflog(&self) -> Result<Vec<Step>> {
        if self.head().await.is_none() {
            return Ok(Vec::new());
        }
        let args = [
            "reflog",
            "show",
            "-z",
            "--date=unix",
            MAX_STEPS,
            REFLOG_FORMAT,
            "HEAD",
        ];
        Ok(parse_reflog(&self.run(&args).await?))
    }

    pub async fn compare(&self, from: &str, to: &str) -> Result<Comparison> {
        let (from, to) = (self.resolve(from).await?, self.resolve(to).await?);
        let both = format!("{from}...{to}");
        let counts = self
            .line(&["rev-list", "--left-right", "--count", &both])
            .await?;
        let mut counts = counts.split_whitespace().map(str::parse);
        let mut count = || counts.next().and_then(std::result::Result::ok).unwrap_or(0);
        let (behind, ahead) = (count(), count());
        let range = format!("{from}..{to}");
        let names = self
            .run(&["diff", "--name-status", "--find-renames", "-z", &both])
            .await;
        Ok(Comparison {
            ahead,
            behind,
            commits: self.range(&range, "", MAX_COMMITS).await?,
            // Without a common beginning there is nothing to compare with.
            files: names.map_or_else(|_| Vec::new(), |names| parse_name_status(&names)),
        })
    }

    pub async fn compare_file(
        &self,
        from: &str,
        to: &str,
        path: &str,
        old_path: Option<&str>,
    ) -> Result<FileDiff> {
        let both = format!(
            "{}...{}",
            self.resolve(from).await?,
            self.resolve(to).await?
        );
        let mut args = vec!["diff"];
        args.extend(DIFF_OPTIONS);
        args.extend([both.as_str(), "--"]);
        args.extend(old_path);
        args.push(path);
        Ok(parse_diff(path, &self.run(&args).await?))
    }
}
