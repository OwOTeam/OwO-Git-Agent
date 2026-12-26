//! Work that is in no backup, whether Git ignores it or not: in a further folder
//! of the project, in a submodule, or in another repository inside of this one.
//! The copy for a trial has none of it.

use std::path::{Path, PathBuf};

use owo_git_domain::git_command::{Parts, parts};
use owo_git_domain::submodule::Noted;
use owo_git_domain::trial;

use crate::error::{EngineError, Result};
use crate::git::spare::{DELETES, LOSES, named};
use crate::git::worktree::straight;
use crate::git::{Git, Home, Wish};
use crate::true_path::real;

/// What would be gone: files that Git ignores, and everything else.
#[derive(Debug, Default)]
pub(in crate::git) struct Lost {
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
        match self.inside_of(wish).await {
            Some(inside) => self.spare_apart(&inside, wish).await,
            None => Ok(()),
        }
    }

    /// `inside` is where the command runs.
    pub(super) async fn spare_apart(&self, inside: &Path, wish: &Wish) -> Result<()> {
        let words = wish.words();
        let Some(Parts { name, rest, .. }) = parts(&words) else {
            return Ok(());
        };
        let lost = match name {
            "worktree" => self.lost_with_worktree(inside, rest).await?,
            "submodule" => self.lost_with_deinit(inside, rest).await?,
            _ => Lost {
                work: self.too_many_stashes(name, rest).await?,
                ..Lost::default()
            },
        };
        lost.refuse()
    }

    /// Removing a further folder takes ignored files along, and with `--force`
    /// everything that is not committed. With the record of one that is gone, the
    /// history of its submodules goes.
    async fn lost_with_worktree(&self, inside: &Path, rest: &[String]) -> Result<Lost> {
        let [what, words @ ..] = rest else {
            return Ok(Lost::default());
        };
        let gone = match what.as_str() {
            "remove" => {
                let name = match words.iter().position(|word| word == "--") {
                    Some(end) => words.get(end + 1),
                    None => words.iter().rfind(|word| !word.starts_with('-')),
                };
                let folder = match name {
                    Some(name) => self.worktree_named(inside, name).await?,
                    None => None,
                };
                match folder {
                    Some(folder) if folder.join(".git").exists() => {
                        return lost_in_folder(&Git::new(folder), true).await;
                    }
                    folder => folder.into_iter().collect(),
                }
            }
            "prune" => self.gone_folders(false).await?,
            // With `--force`, a new one takes the place of one that is gone.
            "add" => {
                let from = self.path().join(inside);
                let named: Vec<PathBuf> = words.iter().map(|word| real(&from.join(word))).collect();
                let mut gone = self.gone_folders(true).await?;
                gone.retain(|folder| named.contains(&real(folder)));
                gone
            }
            _ => Vec::new(),
        };
        let mut lost = Lost::default();
        for folder in gone {
            let Some(record) = self.record_of(&folder) else {
                continue;
            };
            for loss in self.losses_with_record(&record, &folder).await? {
                lost.work.push(folder.join(loss.path).display().to_string());
            }
        }
        Ok(lost)
    }

    /// Further folders that Git still knows, although they are not there. Git
    /// does not forget those that are locked by itself.
    async fn gone_folders(&self, locked: bool) -> Result<Vec<PathBuf>> {
        let all = self.checkouts().await?.into_iter().skip(1);
        let gone = all.filter(|one| one.lost && (locked || one.locked.is_none()));
        Ok(gone.map(|one| one.path.into()).collect())
    }

    /// `git submodule deinit` empties the folders of submodules. Their commits
    /// stay with the project.
    async fn lost_with_deinit(&self, inside: &Path, rest: &[String]) -> Result<Lost> {
        let mut words = rest.iter().filter(|word| !word.starts_with('-'));
        if words.next().is_none_or(|word| word != "deinit") {
            return Ok(Lost::default());
        }
        let noted = self.noted_submodules().await?;
        let names = words.map(|word| from_top(inside, word.trim_end_matches(['/', '\\'])));
        let names: Vec<String> = names.collect();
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

    /// What is only in the folders of these submodules. Their commits stay with
    /// the project.
    pub(in crate::git) async fn lost_in(
        &self,
        submodules: impl Iterator<Item = &Noted>,
    ) -> Result<Lost> {
        let mut lost = Lost::default();
        for Noted { path, .. } in submodules {
            match self.submodule_home("", path).await? {
                Home::Open => {
                    let there = Git::new(self.path().join(path));
                    let found = lost_in_folder(&there, false).await?;
                    let whole = |name: String| format!("{path}/{name}");
                    lost.work.extend(found.work.into_iter().map(whole));
                    lost.ignored.extend(found.ignored.into_iter().map(whole));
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

/// What is lost with a folder that has a repository in it. `history` says that
/// the commits of its submodules go as well.
async fn lost_in_folder(there: &Git, history: bool) -> Result<Lost> {
    let mut lost = Lost {
        // Also repositories that Git ignores, unless they can be made again.
        ignored: there.only_here().await?,
        work: there.uncommitted().await?,
    };
    let mut apart = there.repositories_apart().await?;
    // Also those inside of other submodules.
    for loss in there.submodule_losses(None).await? {
        if loss.files > 0 || (history && !loss.is_ignored_only()) {
            apart.push(loss.path + "/");
            continue;
        }
        let whole = |name: String| format!("{}/{name}", loss.path);
        lost.ignored.extend(loss.ignored.iter().cloned().map(whole));
    }
    let is_apart = |path: &str| apart.iter().any(|one| one.trim_end_matches('/') == path);
    lost.work
        .retain(|path| !is_apart(path.trim_end_matches('/')));
    lost.work.extend(apart);
    Ok(lost)
}

/// How a name in a command is called from the top of the project.
pub(super) fn from_top(inside: &Path, name: &str) -> String {
    let path = straight(&inside.join(name));
    let path = path.to_string_lossy().replace('\\', "/");
    match name.ends_with(['/', '\\']) {
        true if !path.is_empty() => path + "/",
        _ => path,
    }
}
