//! Work that Git does not ignore, and that is in no backup all the same: in a
//! further folder of the project, in a submodule, or in another repository
//! inside of this one. The copy for a trial has none of it.

use std::path::Path;

use owo_git_domain::git_command::{Parts, parts};
use owo_git_domain::submodule::Noted;
use owo_git_domain::trial;

use crate::error::{EngineError, Result};
use crate::git::spare::named;
use crate::git::worktree::straight;
use crate::git::{Git, Home, Wish};

pub(super) const DELETES: &str = "git_would_delete_ignored";
pub(super) const LOSES: &str = "git_would_lose_work";

/// What would be gone: files that Git ignores, and everything else.
#[derive(Debug, Default)]
pub(super) struct Lost {
    pub ignored: Vec<String>,
    pub work: Vec<String>,
}

impl Lost {
    /// Names the first ones, if there are any.
    pub fn refuse(self) -> Result<()> {
        let code = if self.work.is_empty() { DELETES } else { LOSES };
        match named([self.work, self.ignored].concat()) {
            Some(names) => Err(EngineError::new(code, names)),
            None => Ok(()),
        }
    }
}

impl Git {
    /// Refuses a command that would take such work along. Agents and people go on
    /// working while a question is open, so ask again right before it runs.
    pub async fn spares_apart(&self, wish: &Wish) -> Result<()> {
        let Some(Parts {
            options,
            name,
            rest,
        }) = parts(&wish.args)
        else {
            return Ok(());
        };
        match self.place_in(options, &wish.folder).await {
            Some(inside) => self.spare_apart(&inside, name, rest).await,
            None => Ok(()),
        }
    }

    /// `inside` is where the command runs.
    pub(super) async fn spare_apart(
        &self,
        inside: &Path,
        name: &str,
        rest: &[String],
    ) -> Result<()> {
        let lost = match name {
            "worktree" => self.lost_with_worktree(inside, rest).await?,
            "submodule" => self.lost_with_deinit(inside, rest).await?,
            _ => Lost::default(),
        };
        lost.refuse()
    }

    /// Removing a further folder takes ignored files along, and with `--force`
    /// everything that is not committed.
    async fn lost_with_worktree(&self, inside: &Path, rest: &[String]) -> Result<Lost> {
        let [what, words @ ..] = rest else {
            return Ok(Lost::default());
        };
        let name = match words.iter().position(|word| word == "--") {
            Some(end) => words.get(end + 1),
            None => words.iter().rfind(|word| !word.starts_with('-')),
        };
        let (Some(name), "remove") = (name, what.as_str()) else {
            return Ok(Lost::default());
        };
        let folder = self.worktree_named(inside, name).await?;
        // Without its link to here, Git refuses or has nothing left to delete.
        let Some(folder) = folder.filter(|folder| folder.join(".git").exists()) else {
            return Ok(Lost::default());
        };
        let there = Git::new(folder);
        let losses = there.submodule_losses(None).await?;
        let mut apart = there.repositories_inside().await?;
        apart.extend(losses.into_iter().map(|loss| loss.path));
        let mut work = there.uncommitted().await?;
        work.retain(|path| !apart.iter().any(|one| one == path.trim_end_matches('/')));
        work.extend(apart.into_iter().map(|path| path + "/"));
        Ok(Lost {
            ignored: there.only_here().await?,
            work,
        })
    }

    /// `git submodule deinit` empties the folders of submodules. Their commits
    /// stay with the project.
    async fn lost_with_deinit(&self, inside: &Path, rest: &[String]) -> Result<Lost> {
        let mut words = rest.iter().filter(|word| !word.starts_with('-'));
        if words.next().is_none_or(|word| word != "deinit") {
            return Ok(Lost::default());
        }
        let noted = self.noted_submodules().await?;
        let path = |word: &String| {
            let path = straight(&inside.join(word));
            path.to_string_lossy().replace('\\', "/")
        };
        let names: Vec<String> = words.map(path).collect();
        // Any other name can be a pattern, and `--all` has none. Then it can be
        // about each of them.
        let is_known = |name: &String| noted.iter().any(|one| one.path == *name);
        let every = names.is_empty() || !names.iter().all(is_known);
        let meant = |one: &&Noted| every || names.contains(&one.path);
        self.lost_in(noted.iter().filter(meant)).await
    }

    /// `git rm` deletes the folders of submodules that are not noted any more.
    /// `copy` is where it ran.
    pub(super) async fn lost_with_rm(&self, copy: &Git, rest: &[String]) -> Result<Lost> {
        let keeps = trial::read("rm", rest).is_some_and(|read| read.options.contains(&"--cached"));
        if keeps || !self.declares_submodules() {
            return Ok(Lost::default());
        }
        let (noted, left) = (
            self.noted_submodules().await?,
            copy.noted_submodules().await?,
        );
        let gone = |one: &&Noted| !left.iter().any(|other| other.path == one.path);
        self.lost_in(noted.iter().filter(gone)).await
    }

    async fn lost_in(&self, submodules: impl Iterator<Item = &Noted>) -> Result<Lost> {
        let mut lost = Lost::default();
        for Noted { path, .. } in submodules {
            match self.submodule_home("", path).await? {
                Home::Open => {
                    let there = Git::new(self.path().join(path));
                    let whole = |name: String| format!("{path}/{name}");
                    let work = there.uncommitted().await?;
                    lost.work.extend(work.into_iter().map(whole));
                    let ignored = there.only_here().await?;
                    lost.ignored.extend(ignored.into_iter().map(whole));
                }
                // Files of somebody in a folder that Git has not filled yet.
                Home::Taken => lost.work.push(format!("{path}/")),
                _ => {}
            }
        }
        Ok(lost)
    }

    /// Every file that differs from the last commit, also new ones.
    async fn uncommitted(&self) -> Result<Vec<String>> {
        let status = self.status().await?;
        let changes = status.staged.into_iter().chain(status.unstaged);
        let conflicts = status.conflicts.into_iter().map(|entry| entry.path);
        Ok(changes.map(|change| change.path).chain(conflicts).collect())
    }
}
