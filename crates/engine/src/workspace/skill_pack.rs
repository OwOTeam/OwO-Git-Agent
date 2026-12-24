//! The skill that comes with this program, for one project or for all of them.

use std::path::Path;

use owo_git_domain::model::RepoEntry;
use owo_git_domain::skill_pack::CopyState;
use serde::Serialize;

use super::skills::waiting;
use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::skills::{Pack, PackOrder, PackPlace, Skills, write_source};

/// What happened, or has to be decided, when a project is opened.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PackCheck {
    /// Nobody has decided yet whether the agents should get it here.
    pub ask: bool,
    /// The agents of this project have a newer one than before.
    pub updated: bool,
    pub version: String,
}

/// Where copies with changes of the user are now, if there were any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackDone {
    pub kept: Vec<String>,
}

impl Workspace {
    pub async fn skill_pack(&self, project: Option<&str>) -> Result<Pack> {
        let skills = self.skills_of(project)?;
        let data = self.home().data.clone();
        waiting(move || Ok(skills.pack(&data))).await
    }

    /// Runs whenever a project is opened. What is linked follows the version of
    /// the program at once. Copies in the project do so only where the user has
    /// agreed, and never while a merge or a rebase is unfinished.
    pub async fn check_skill_pack(&self, project: &str) -> Result<PackCheck> {
        let repo = self.repo(project)?;
        let pack = self.skill_pack(Some(project)).await?;
        let everywhere = || pack.user.iter().chain(&pack.project);
        let mut check = PackCheck {
            ask: self.settings().offer_skill_pack
                && repo.skill_pack.is_none()
                && !everywhere().any(PackPlace::has_copy)
                && !pack.project.is_empty()
                && Path::new(&repo.path).is_dir(),
            version: pack.version.clone(),
            ..PackCheck::default()
        };
        let data = self.home().data.clone();
        let old = |place: &PackPlace| place.state == CopyState::Older;
        if everywhere().any(|place| place.linked && old(place)) {
            let data = data.clone();
            let _guard = self.skill_lock.lock().await;
            waiting(move || write_source(&data, false)).await?;
            check.updated = true;
        }
        let copied = |places: &[PackPlace]| places.iter().any(|it| old(it) && !it.linked);
        if copied(&pack.user) {
            let (skills, data) = (self.skills_of(None)?, data.clone());
            let _guard = self.skill_lock.lock().await;
            check.updated |= waiting(move || skills.refresh_pack(&data)).await?;
        }
        if copied(&pack.project) && repo.skill_pack == Some(true) {
            let (git, _changes) = self.git_exclusive(project).await?;
            if git.operation().await?.is_none() {
                let skills = self.skills_of(Some(project))?;
                let _guard = self.skill_lock.lock().await;
                check.updated |= waiting(move || skills.refresh_pack(&data)).await?;
            }
        }
        Ok(check)
    }

    /// Links the skill into the project, or into the folders of the user.
    pub async fn install_skill_pack(
        &self,
        project: Option<&str>,
        order: PackOrder,
    ) -> Result<PackDone> {
        self.change_skill_pack(project, order, true).await
    }

    pub async fn remove_skill_pack(
        &self,
        project: Option<&str>,
        folders: Vec<String>,
    ) -> Result<PackDone> {
        let order = PackOrder {
            folders,
            replace: false,
        };
        self.change_skill_pack(project, order, false).await
    }

    async fn change_skill_pack(
        &self,
        project: Option<&str>,
        order: PackOrder,
        install: bool,
    ) -> Result<PackDone> {
        let skills = self.skills_of(project)?;
        let data = self.home().data.clone();
        let changes = match project {
            Some(id) => {
                let path = self.repo(id)?.path;
                if !Path::new(&path).is_dir() {
                    return Err(EngineError::new("folder_missing", path));
                }
                Some(self.git_exclusive(id).await?)
            }
            None => None,
        };
        let _guard = self.skill_lock.lock().await;
        let (kept, left, paths) = waiting(move || {
            let paths = skills.pack_paths(&order.folders);
            let kept = if install {
                skills.install_pack(&order, &data)?
            } else {
                skills.remove_pack(&order.folders, &data)?
            };
            Ok((kept, skills.pack(&data), paths))
        })
        .await?;
        if let (Some(id), Some((git, _))) = (project, &changes) {
            // The link leads to a folder of this computer, so it is not for
            // others. Everybody who opens the project is asked.
            self.remember_answer(id, &left)?;
            git.hide(&paths, install).await?;
        }
        Ok(PackDone { kept })
    }

    /// Whoever installs it has said yes, and whoever takes it away has said no.
    fn remember_answer(&self, project: &str, pack: &Pack) -> Result<()> {
        let mut registry = lock(&self.registry);
        let mut entry = registry.get(project)?;
        entry.skill_pack = Some(pack.project.iter().any(PackPlace::has_copy));
        registry.update(entry).map(drop)
    }

    /// A task has a folder of its own, where files that Git does not see are
    /// missing. Without the skill, the task still works.
    pub(super) async fn link_skill_pack(&self, repo: &RepoEntry, folder: &Path) {
        if repo.skill_pack != Some(true) {
            return;
        }
        let Ok(pack) = self.skill_pack(Some(&repo.id)).await else {
            return;
        };
        let linked = pack.project.iter().filter(|place| place.linked);
        let folders: Vec<String> = linked.map(|place| place.folder.to_owned()).collect();
        let (Some(user), false) = (self.skill_places.user.clone(), folders.is_empty()) else {
            return;
        };
        let skills = Skills::new(user, Some(folder.to_path_buf()));
        let data = self.home().data.clone();
        let done = waiting(move || {
            let paths = skills.pack_paths(&folders);
            let replace = false;
            skills.install_pack(&PackOrder { folders, replace }, &data)?;
            Ok(paths)
        });
        let done = match done.await {
            Ok(paths) => Git::new(folder).hide(&paths, true).await,
            Err(error) => Err(error),
        };
        if let Err(error) = done {
            tracing::warn!(%error, "a task works without the skill of the program");
        }
    }
}
