//! Which commits of a submodule the project notes, before and after something
//! happens, and which of them are only on this computer.

use owo_git_domain::history::{Commit, LOG_FORMAT, parse_log};
use owo_git_domain::submodule::{Step, Unpushed, parse_steps};

use super::submodule::Home;
use super::{Git, check_revision};
use crate::error::{EngineError, Result};

/// Commits of a submodule that are listed on each side.
const LISTED: &str = "--max-count=50";
const RAW: [&str; 4] = [
    "--raw",
    "--no-abbrev",
    "--no-renames",
    // `.gitmodules` can hide them.
    "--ignore-submodules=none",
];

/// A submodule that would be committed at another commit than before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub path: String,
    pub from: String,
    pub to: String,
}

impl Git {
    /// Submodules that would be committed at another commit than before.
    pub async fn staged_moves(&self) -> Result<Vec<Moved>> {
        if self.head().await.is_none() {
            return Ok(Vec::new());
        }
        let mut args = vec!["diff", "--cached", "-z"];
        args.extend(RAW);
        let steps = parse_steps(&self.run(&args).await?).into_iter();
        let moved = steps.filter_map(|Step { path, from, to }| {
            let (from, to) = (from?, to?);
            Some(Moved { path, from, to })
        });
        Ok(moved.collect())
    }

    /// Submodules that are noted at another commit in the second one.
    async fn steps_from(&self, before: &str, after: &str) -> Result<Vec<Step>> {
        let mut args = vec!["diff", "-z"];
        args.extend(RAW);
        args.extend([before, after]);
        Ok(parse_steps(&self.run(&args).await?))
    }

    /// What bringing in `theirs` does to the submodules. Where both sides have
    /// changed one, Git decides during the merge, so nothing is said about it.
    pub(super) async fn steps_to_bring(
        &self,
        base: &str,
        ours: &str,
        theirs: &str,
    ) -> Result<Vec<Step>> {
        let mut steps = self.steps_from(base, theirs).await?;
        if !steps.is_empty() {
            let own = self.steps_from(base, ours).await?;
            steps.retain(|step| own.iter().all(|one| one.path != step.path));
        }
        Ok(steps)
    }

    /// Commits of a submodule that are only in one of two others: first those
    /// that `to` has more, then those that it lacks.
    pub async fn between(&self, from: &str, to: &str) -> Result<(Vec<Commit>, Vec<Commit>)> {
        check_revision(from)?;
        check_revision(to)?;
        let more = self.only_in(to, from).await?;
        Ok((more, self.only_in(from, to).await?))
    }

    async fn only_in(&self, one: &str, other: &str) -> Result<Vec<Commit>> {
        let args = ["log", "-z", LOG_FORMAT, LISTED, one, "--not", other, "--"];
        Ok(parse_log(&self.run(&args).await?))
    }

    /// Submodules whose commits have to be pushed first, or nobody can download
    /// them. `tips` is what is about to be pushed. Contacts nobody.
    pub async fn unpushed_submodules(&self, tips: &[&str]) -> Result<Vec<Unpushed>> {
        if tips.is_empty() || !self.declares_submodules() {
            return Ok(Vec::new());
        }
        let noted = self.noted_submodules().await?;
        let mut found = Vec::new();
        for path in noted.into_iter().map(|one| one.path) {
            if self.submodule_home("", &path).await? != Home::Open {
                continue;
            }
            // Without `--full-history`, Git leaves out branches that were
            // brought in without an effect on the end result.
            let mut args = vec!["log", "-z", "--format=", "-m", "--full-history"];
            args.extend(RAW);
            args.extend(tips);
            args.extend(["--not", "--remotes", "--", &path]);
            let steps = parse_steps(&self.run(&args).await?);
            let own = Git::new(self.path().join(&path));
            let mut wanted: Vec<&str> = steps.iter().filter_map(|one| one.to.as_deref()).collect();
            wanted.sort_unstable();
            wanted.dedup();
            // What was noted before all this is with the others already.
            let mut known: Vec<&str> = steps.iter().filter_map(|one| one.from.as_deref()).collect();
            known.retain(|commit| !wanted.contains(commit));
            let commits = own.count_unpushed(&wanted, &known).await?;
            if commits > 0 {
                found.push(Unpushed { path, commits });
            }
        }
        Ok(found)
    }

    /// Commits below `wanted` that no server has, as far as is known here. What
    /// is not on this computer does not count.
    pub(super) async fn count_unpushed(&self, wanted: &[&str], known: &[&str]) -> Result<u32> {
        if wanted.is_empty() {
            return Ok(0);
        }
        let mut args = vec!["rev-list", "--count", "--ignore-missing"];
        args.extend(wanted);
        args.extend(["--not", "--remotes"]);
        args.extend(known);
        let count = self.line(&args).await?;
        count
            .parse()
            .map_err(|_| EngineError::new("git_failed", count))
    }
}
