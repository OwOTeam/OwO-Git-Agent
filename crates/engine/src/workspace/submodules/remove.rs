//! Takes a submodule out of a project. Its history stays in `.git/modules`, so
//! only what is not committed has to go into a backup.

use std::collections::BTreeSet;

use owo_git_domain::submodule::{Problem, Standing};
use serde::Serialize;

use super::change::refused;
use super::view::{Look, look_at};
use crate::error::{EngineError, Result};
use crate::git::{Git, Home, stamp};
use crate::workspace::Workspace;
use crate::workspace::places::complete;

/// Names of ignored files that are shown before a folder is deleted.
const MOST_NAMES: usize = 200;

/// What goes away together with a submodule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Parting {
    /// The state it was made from.
    pub seen: String,
    /// Files with changes. Kept in a backup, in the history of the submodule.
    pub changes: Vec<String>,
    /// Not kept: Git does not know them.
    pub ignored: Vec<String>,
    pub more_ignored: bool,
    /// Commits that no server has. They stay on this computer.
    pub unpushed: u32,
}

impl Workspace {
    /// What would be gone. Changes nothing.
    pub async fn before_dropping(&self, id: &str, path: &str) -> Result<Parting> {
        let git = self.git(id)?;
        let look = look_at(&git, path).await?;
        self.is_unlisted(&git, path)?;
        part(&git, &look).await
    }

    /// Nobody expects that a project of the list is deleted from another one.
    fn is_unlisted(&self, git: &Git, path: &str) -> Result<()> {
        // The folder on the list has no links in its path.
        let folder = complete(&git.path().join(path));
        match self.listed_in(&folder) {
            Some(listed) => Err(EngineError::new("tree_listed", listed.path)),
            None => Ok(()),
        }
    }

    /// Deletes the folder and stages that. The user commits it.
    pub async fn drop_submodule(&self, id: &str, path: &str, seen: Option<&str>) -> Result<()> {
        let (git, _guard) = self.git_exclusive(id).await?;
        git.submodule_file_is_free().await?;
        let look = look_at(&git, path).await?;
        self.is_unlisted(&git, path)?;
        let folder = git.path().join(path);
        let _own_guard = self.lock_changes_in(&folder).await;
        let parting = part(&git, &look).await?;
        if seen.is_some_and(|seen| seen != parting.seen) {
            return Err(EngineError::code("git_state_changed"));
        }
        if look.home == Home::Open {
            let own = Git::new(&folder);
            if let Some(open) = own.head().await {
                if !own.only_at(&open, 1).await?.is_empty() {
                    let name = path.rsplit('/').next().unwrap_or(path);
                    own.keep_commits(name, &open).await?;
                }
                if !parting.changes.is_empty() {
                    own.keep_for_later().await?;
                }
            }
        }
        git.drop_submodule(&look.name, path).await
    }
}

async fn part(git: &Git, look: &Look) -> Result<Parting> {
    let view = &look.view;
    if view.standing == Standing::Conflict {
        return Err(EngineError::code("conflicts_left"));
    }
    if view.operation.is_some() {
        return Err(EngineError::code("operation_running"));
    }
    // Git would delete files that do not belong to it.
    if look.home == Home::Taken {
        return Err(EngineError::new("submodule_place_taken", &view.path));
    }
    // Its history has no place to stay.
    if look.name.is_empty() && look.home != Home::Nowhere {
        return Err(refused(view.problem.unwrap_or(Problem::NoAddress)));
    }
    let seen = git.state().await?;
    if look.home != Home::Open {
        return Ok(Parting {
            seen,
            changes: Vec::new(),
            ignored: Vec::new(),
            more_ignored: false,
            unpushed: 0,
        });
    }
    let own = Git::new(git.path().join(&view.path));
    // No backup of the submodule has what is in these.
    let mut others = own.repositories_inside().await?;
    let inner = own.submodule_losses(None).await?;
    let changed = inner.iter().filter(|loss| loss.files > 0);
    others.extend(changed.map(|loss| loss.path.clone()));
    if !others.is_empty() {
        let names = others.join("\n");
        return Err(EngineError::new("submodule_holds_repositories", names));
    }
    let status = own.status().await?;
    let changes = status.staged.iter().chain(&status.unstaged);
    let changes = changes.map(|change| change.path.clone());
    let conflicts = status.conflicts.iter().map(|entry| entry.path.clone());
    let changes: BTreeSet<String> = changes.chain(conflicts).collect();
    let (found, all_ignored) = own.only_here_shown(MOST_NAMES).await?;
    let (mut ignored, mut more_ignored) = (found.paths, found.more);
    let mut seen_ignored = vec![all_ignored];
    for loss in inner {
        seen_ignored.push(loss.state.clone());
        ignored.extend(loss.ignored.iter().map(|it| format!("{}/{it}", loss.path)));
        more_ignored |= loss.more_ignored;
    }
    let all = [seen, own.state().await?, seen_ignored.join("\0")];
    Ok(Parting {
        seen: stamp(&all.map(String::into_bytes)),
        changes: changes.into_iter().collect(),
        ignored,
        more_ignored,
        unpushed: own.unpushed_commits().await?,
    })
}
