//! Looks back: where a commit is, who wrote a line, what HEAD did, and how two
//! branches differ.

use std::collections::{BTreeSet, HashMap};

use owo_git_domain::blame::{Blame, parse_blame};
use owo_git_domain::contributors::{CONTRIBUTORS_FORMAT, Contributors, gather_in};
use owo_git_domain::diff::{FileDiff, parse_diff};
use owo_git_domain::history::Commit;
use owo_git_domain::labels::{LABEL_FORMAT, Label, parse_labels};
use owo_git_domain::reflog::{REFLOG_FORMAT, Step, parse_reflog};
use owo_git_domain::status::FileChange;
use owo_git_domain::time::seconds;
use owo_git_domain::zone::Zone;
use serde::Serialize;

use super::Git;
use super::branch::check_revision;
use super::inspect::{DIFF_OPTIONS, parse_name_status};
use super::run::{Network, failure};
use crate::error::{EngineError, Result};

const MAX_STEPS: &str = "--max-count=200";
const MAX_COMMITS: u32 = 200;
/// A branch can jump to something that has nothing to do with it.
const MOST_NEW: &str = "--max-count=5000";
const MOST_COMMITS: usize = 5000;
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
    /// Files changed since both went separate ways, or between two chosen revisions.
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

    /// Whether HEAD has a commit in its history. One that Git has cleaned away
    /// is not there; `holds` would leave it out without a word.
    pub async fn is_in_head(&self, commit: &str) -> Result<bool> {
        check_revision(commit)?;
        if !self.has_commit(commit).await {
            return Ok(false);
        }
        let args = ["merge-base", "--is-ancestor", commit, "HEAD"];
        let output = self.execute(&args, None, &[], Network::None).await?;
        match output.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(failure(&output)),
        }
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
    pub async fn contributors(&self, zone: Zone) -> Result<Contributors> {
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
        let counted = tokio::task::spawn_blocking(move || gather_in(&output, &zone)).await;
        counted.map_err(|error| EngineError::broken("io_failed", &error))
    }

    /// When somebody with this address made their commits, on all branches, in
    /// seconds. An address can have been changed by the `.mailmap`.
    pub async fn authored_by(&self, email: &str) -> Result<Vec<i64>> {
        if email.is_empty() || self.head().await.is_none() {
            return Ok(Vec::new());
        }
        let mut args = vec!["log", "--format=%ae%x1f%aE%x1f%at"];
        args.extend(ends(true));
        args.push("--");
        let output = self.run(&args).await?;
        let text = String::from_utf8_lossy(&output);
        let at = |line: &str| -> Option<i64> {
            let mut fields = line.split('\x1f');
            let (own, mapped) = (fields.next()?, fields.next()?);
            let at = fields.next()?.parse().ok()?;
            let is_theirs = [own, mapped]
                .iter()
                .any(|one| one.eq_ignore_ascii_case(email));
            is_theirs.then_some(at)
        };
        Ok(text.lines().filter_map(at).collect())
    }

    /// Which of these commits belong to a revision.
    pub async fn holds(&self, revision: &str, commits: &[&str]) -> Result<BTreeSet<String>> {
        let mut wanted = vec![format!("^{revision}")];
        wanted.extend(commits.iter().map(|commit| (*commit).to_owned()));
        let args = ["rev-list", "--ignore-missing", MOST_NEW, "--stdin"];
        let output = self
            .run_with_input(&args, wanted.join("\n").as_bytes())
            .await?;
        let text = String::from_utf8_lossy(&output);
        let missing: BTreeSet<&str> = text.lines().collect();
        if missing.len() >= MOST_COMMITS {
            // The rest was cut off, so nobody knows.
            return Ok(BTreeSet::new());
        }
        let held = commits.iter().filter(|commit| !missing.contains(*commit));
        Ok(held.map(|commit| (*commit).to_owned()).collect())
    }

    /// What happened to a branch since a moment: its steps, newest first and
    /// with the one before, and the parents of every commit that is new since
    /// then. Empty if there is no such branch, or nobody wrote anything down.
    pub async fn moves(
        &self,
        branch: &str,
        since: i64,
    ) -> Result<(Vec<Step>, HashMap<String, Vec<String>>)> {
        let name = format!("refs/heads/{branch}");
        if self.resolve(&name).await.is_err() {
            return Ok(Default::default());
        }
        let args = [
            "reflog",
            "show",
            "-z",
            "--date=unix",
            MAX_STEPS,
            REFLOG_FORMAT,
            &name,
        ];
        let mut steps = parse_reflog(&self.run(&args).await?);
        let is_new = |step: &Step| seconds(&step.date).is_some_and(|at| at >= since);
        let new = steps.iter().take_while(|step| is_new(step)).count();
        // A young branch has nothing before. Its first step says where it began.
        let new = new.min(steps.len().saturating_sub(1));
        steps.truncate(new + 1);
        let (Some(before), true) = (steps.get(new), new > 0) else {
            return Ok((steps, HashMap::new()));
        };
        let mut wanted: Vec<&str> = steps[..new].iter().map(|step| &step.commit[..]).collect();
        let before = format!("^{}", before.commit);
        wanted.push(&before);
        let args = [
            "rev-list",
            "--parents",
            "--ignore-missing",
            MOST_NEW,
            "--stdin",
        ];
        let input = wanted.join("\n");
        let output = self.run_with_input(&args, input.as_bytes()).await?;
        let text = String::from_utf8_lossy(&output);
        let lines = text.lines().filter_map(|line| {
            let mut ids = line.split(' ').map(str::to_owned);
            Some((ids.next()?, ids.collect()))
        });
        let parents = lines.collect();
        Ok((steps, parents))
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

    /// A comparison from the history uses the two commits themselves. A branch
    /// comparison starts at their common ancestor and shows what came in on `to`.
    pub async fn compare(&self, from: &str, to: &str, direct: bool) -> Result<Comparison> {
        let (from, to) = (self.resolve(from).await?, self.resolve(to).await?);
        let both = format!("{from}...{to}");
        let counts = self
            .line(&["rev-list", "--left-right", "--count", &both])
            .await?;
        let mut counts = counts.split_whitespace().map(str::parse);
        let mut count = || counts.next().and_then(std::result::Result::ok).unwrap_or(0);
        let (behind, ahead) = (count(), count());
        let range = format!("{from}..{to}");
        let sides = if direct { &range } else { &both };
        let names = self
            .run(&["diff", "--name-status", "--find-renames", "-z", sides])
            .await;
        let files = match names {
            Ok(names) => parse_name_status(&names),
            Err(error) if direct => return Err(error),
            // Without a common beginning there is nothing to compare with.
            Err(_) => Vec::new(),
        };
        Ok(Comparison {
            ahead,
            behind,
            commits: self.range(&range, "", MAX_COMMITS).await?,
            files,
        })
    }

    pub async fn compare_file(
        &self,
        from: &str,
        to: &str,
        path: &str,
        old_path: Option<&str>,
        direct: bool,
    ) -> Result<FileDiff> {
        let dots = if direct { ".." } else { "..." };
        let both = format!(
            "{}{dots}{}",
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
