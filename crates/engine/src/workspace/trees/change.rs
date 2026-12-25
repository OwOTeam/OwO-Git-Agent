//! Makes, protects and deletes further folders. What a task made is left to it.

use std::collections::BTreeSet;
use std::path::Path;

use owo_git_domain::history::Commit;
use owo_git_domain::model::RepoEntry;
use owo_git_domain::submodule::Loss;
use owo_git_domain::worktree::{Checkout, folder_name};
use serde::{Deserialize, Serialize};

use super::view::{Found, find_tree};
use super::{complete, entry_for};
use crate::error::{EngineError, Result};
use crate::git::{Around, Git, OperationKind, Start, stamp};
use crate::store::{new_entry, typed_folder};
use crate::workspace::Workspace;

/// Names of ignored files that are shown before a folder is deleted.
const MOST_NAMES: usize = 200;
const MOST_COMMITS: usize = 50;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewTree {
    pub folder: String,
    pub start: Start,
}

/// What goes away together with the folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Farewell {
    /// The state it was made from. See `is_still`.
    pub seen: String,
    /// Files with changes. Kept in a backup.
    pub changes: Vec<String>,
    /// Not kept: Git does not know them.
    pub ignored: Vec<String>,
    pub more_ignored: bool,
    /// On no branch. Kept in a backup.
    pub commits: Vec<Commit>,
    pub more_commits: bool,
    /// Not kept: what is in them and nowhere else.
    pub submodules: Vec<Loss>,
    /// Other repositories in the folder. Not kept, with everything in them.
    pub repositories: Vec<String>,
    pub operation: Option<OperationKind>,
}

/// What goes away together with the records of folders that are gone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Oblivion {
    /// What it was made from.
    pub seen: String,
    /// The folders that are really gone. The others are left alone.
    pub trees: Vec<String>,
    /// The history of these submodules is in the records, and nowhere else.
    pub submodules: Vec<Loss>,
}

impl Workspace {
    pub async fn add_tree(&self, id: &str, new: &NewTree) -> Result<RepoEntry> {
        let folder = typed_folder(&new.folder);
        if !folder.is_absolute() {
            return Err(EngineError::new("folder_missing", &new.folder));
        }
        let parent = self.project(id)?;
        let (git, _guard) = self.git_exclusive(id).await?;
        let taken = match std::fs::read_dir(&folder) {
            Ok(mut entries) => entries.next().is_some(),
            Err(_) => folder.symlink_metadata().is_ok(),
        };
        if taken {
            let folder = folder.display().to_string();
            return Err(EngineError::new("tree_folder_taken", folder));
        }
        is_outside(&folder).await?;
        git.add_worktree(&folder, &new.start).await?;
        let made = complete(&folder);
        self.link_skill_pack(&parent, &made).await;
        Ok(entry_for(&made, &parent))
    }

    /// What would be gone. Changes nothing.
    pub async fn before_removing(&self, id: &str, tree: &str) -> Result<Farewell> {
        let git = self.git(id)?;
        let found = find_tree(&git, tree).await?;
        self.may_go(&found)?;
        look_around(&git, &found).await
    }

    /// Deletes the folder. The branch stays, and what is not committed goes
    /// into a backup that every folder of the repository can bring back.
    pub async fn remove_tree(&self, id: &str, tree: &str, seen: Option<&str>) -> Result<()> {
        let (git, _guard) = self.git_exclusive(id).await?;
        let found = find_tree(&git, tree).await?;
        self.may_go(&found)?;
        // Not only the files that Git knows: the ignored ones and the history of
        // the submodules are in no backup.
        let look = look_around(&git, &found).await?;
        if seen.is_some_and(|seen| seen != look.seen) {
            return Err(EngineError::code("git_state_changed"));
        }
        let there = Git::new(&found.place);
        keep_lonely(&git, &found).await?;
        if there.status().await?.changed_files() > 0 {
            there.keep_for_later().await?;
        }
        // Not from the folder that is about to go.
        let main = git.checkouts().await?.into_iter().next();
        let main = main.map_or(git, |one| Git::new(one.path));
        main.remove_worktree(Path::new(&found.one.path)).await
    }

    /// With a reason, nobody can delete the folder until it is unlocked.
    pub async fn lock_tree(&self, id: &str, tree: &str, reason: Option<&str>) -> Result<()> {
        let (git, _guard) = self.git_exclusive(id).await?;
        let found = find_tree(&git, tree).await?;
        self.is_ours(&found)?;
        let place = Path::new(&found.one.path);
        match (reason, &found.one.locked) {
            (Some(reason), None) => git.lock_worktree(place, reason.trim()).await,
            (None, Some(_)) => git.unlock_worktree(place).await,
            _ => Ok(()),
        }
    }

    /// What goes away for good with the records of folders that are gone.
    /// Changes nothing.
    pub async fn before_forgetting(&self, id: &str, trees: &[String]) -> Result<Oblivion> {
        let git = self.git(id)?;
        let gone = self.gone_among(&git, trees).await?;
        fate_of(&git, &gone).await
    }

    /// Forgets folders that are gone. One that came back meanwhile stays, and so
    /// does one that is locked or belongs to a task. If something is lost with
    /// one of them, `seen` has to say that the user knows.
    pub async fn forget_trees(&self, id: &str, trees: &[String], seen: Option<&str>) -> Result<()> {
        let (git, _guard) = self.git_exclusive(id).await?;
        let gone = self.gone_among(&git, trees).await?;
        let fate = fate_of(&git, &gone).await?;
        let known = seen.map_or(fate.submodules.is_empty(), |seen| seen == fate.seen);
        if !known {
            return Err(EngineError::code("git_state_changed"));
        }
        for found in &gone {
            keep_lonely(&git, found).await?;
            git.forget_worktree(Path::new(&found.one.path)).await?;
        }
        Ok(())
    }

    async fn gone_among(&self, git: &Git, trees: &[String]) -> Result<Vec<Found>> {
        let mut gone = Vec::new();
        for tree in trees {
            let found = find_tree(git, tree).await?;
            let there = found.place.symlink_metadata().is_ok() && !found.one.lost;
            let kept = found.main || there || found.one.locked.is_some();
            if !kept && self.task_in(&found.place).is_none() {
                gone.push(found);
            }
        }
        Ok(gone)
    }

    fn is_ours(&self, found: &Found) -> Result<()> {
        if found.main {
            return Err(EngineError::new("tree_main", &found.one.path));
        }
        match self.task_in(&found.place) {
            Some(task) => Err(EngineError::new(
                "tree_of_task",
                task.title.unwrap_or_default(),
            )),
            None => Ok(()),
        }
    }

    fn may_go(&self, found: &Found) -> Result<()> {
        self.is_ours(found)?;
        let path = &found.one.path;
        // Without the link to here, Git would find what is around the folder.
        if !found.place.is_dir() || found.one.lost {
            return Err(EngineError::new("folder_missing", path));
        }
        if let Some(reason) = &found.one.locked {
            return Err(EngineError::new("tree_locked", reason));
        }
        // It has changes and perhaps a task of its own.
        if let Some(inner) = &found.holds {
            let inner = inner.display().to_string();
            return Err(EngineError::new("tree_holds_tree", inner));
        }
        // Also a submodule in it that was opened as a project.
        if let Some(listed) = self.listed_in(&found.place) {
            return Err(EngineError::new("tree_listed", listed.path));
        }
        let id = new_entry(&found.place).id;
        // The shell would go on in a folder that does not exist any more.
        if self.terminals(&id)?.iter().any(|open| open.running) {
            return Err(EngineError::new("tree_busy", path));
        }
        Ok(())
    }
}

/// In a repository, the new folder would show up as something to commit, unless
/// the repository ignores the place.
async fn is_outside(folder: &Path) -> Result<()> {
    let Some(ground) = folder.ancestors().find(|place| place.is_dir()) else {
        return Ok(());
    };
    let rest = folder.strip_prefix(ground).unwrap_or(folder);
    let ground = complete(ground);
    let outer = match Git::new(&ground).surroundings().await? {
        Around::Nothing => return Ok(()),
        Around::Storage => ground,
        Around::Repository(root) => {
            let root = complete(&root);
            if Git::new(&root).leaves_out(&ground.join(rest)).await? {
                return Ok(());
            }
            root
        }
    };
    Err(EngineError::new("tree_inside", outer.display().to_string()))
}

/// Everything that is in the folder and not in the history of the project.
async fn look_around(git: &Git, found: &Found) -> Result<Farewell> {
    let there = Git::new(&found.place);
    let status = there.status().await?;
    let (ignored, all_ignored) = there.only_here_shown(MOST_NAMES).await?;
    let changes = status.staged.iter().chain(&status.unstaged);
    let changes = changes.map(|change| change.path.clone());
    let conflicts = status.conflicts.iter().map(|entry| entry.path.clone());
    // A file can be staged and changed again.
    let mut changes: BTreeSet<String> = changes.chain(conflicts).collect();
    let repositories = there.repositories_inside().await?;
    // Git calls them new files, but a backup would not have their content.
    changes.retain(|path| {
        !repositories
            .iter()
            .any(|name| name == path.trim_end_matches('/'))
    });
    let submodules = there.submodule_losses(None).await?;
    let mut commits = lonely(git, &found.one).await?;
    let more_commits = commits.len() > MOST_COMMITS;
    commits.truncate(MOST_COMMITS);
    let states = submodules.iter().map(|loss| loss.state.clone());
    let seen = [
        vec![there.state().await?],
        states.collect(),
        vec![all_ignored],
        repositories.clone(),
    ];
    Ok(Farewell {
        seen: stamp(&seen.map(|part| part.join("\0").into_bytes())),
        changes: changes.into_iter().collect(),
        ignored: ignored.paths,
        more_ignored: ignored.more,
        commits,
        more_commits,
        submodules,
        repositories,
        operation: there.operation().await?.map(|running| running.kind),
    })
}

/// Commits without a branch go into a backup. Submodules do not.
async fn fate_of(git: &Git, gone: &[Found]) -> Result<Oblivion> {
    let mut submodules = Vec::new();
    for found in gone {
        let Some(record) = git.record_of(Path::new(&found.one.path)) else {
            continue;
        };
        for mut loss in git.losses_with_record(&record, &found.place).await? {
            let whole = found.place.join(&loss.path);
            loss.path = whole.display().to_string();
            submodules.push(loss);
        }
    }
    let trees: Vec<String> = gone.iter().map(|one| new_entry(&one.place).id).collect();
    let states = submodules.iter().map(|loss: &Loss| loss.state.clone());
    let seen = trees.iter().cloned().chain(states);
    let seen: Vec<Vec<u8>> = seen.map(String::into_bytes).collect();
    Ok(Oblivion {
        seen: stamp(&seen),
        trees,
        submodules,
    })
}

/// Commits that nothing else leads to, and one more than are shown.
async fn lonely(git: &Git, one: &Checkout) -> Result<Vec<Commit>> {
    match (&one.branch, &one.head) {
        (None, Some(head)) => git.only_at(head, MOST_COMMITS as u32 + 1).await,
        _ => Ok(Vec::new()),
    }
}

/// Such commits come back as a branch that is named after the folder.
async fn keep_lonely(git: &Git, found: &Found) -> Result<()> {
    let commits = lonely(git, &found.one).await?;
    let Some(last) = commits.first() else {
        return Ok(());
    };
    let name = folder_name("from", &new_entry(&found.place).name);
    git.keep_commits(&name, &last.id).await
}
