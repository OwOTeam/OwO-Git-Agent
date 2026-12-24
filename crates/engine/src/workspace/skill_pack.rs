//! The skill that comes with this program, for one project or for all of them.

use std::path::Path;

use owo_git_domain::skill_pack::CopyState;
use serde::Serialize;

use super::skills::waiting;
use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::skills::{Pack, PackOrder, PackPlace};

/// What happened, or has to be decided, when a project is opened.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PackCheck {
    /// Nobody has decided yet whether the agents should get it here.
    pub ask: bool,
    /// Copies for all projects were brought up to date.
    pub updated_user: bool,
    /// Copies in the project were, which changes files in it.
    pub updated_project: bool,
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
        waiting(move || Ok(skills.pack())).await
    }

    /// Runs whenever a project is opened. Copies follow the version of the
    /// program, but only where the user has agreed, and never while a merge or
    /// a rebase is unfinished.
    pub async fn check_skill_pack(&self, project: &str) -> Result<PackCheck> {
        let repo = self.repo(project)?;
        let pack = self.skill_pack(Some(project)).await?;
        let older = |places: &[PackPlace]| places.iter().any(|it| it.state == CopyState::Older);
        let copied = pack
            .user
            .iter()
            .chain(&pack.project)
            .any(PackPlace::has_copy);
        let mut check = PackCheck {
            ask: self.settings().offer_skill_pack
                && repo.skill_pack.is_none()
                && !copied
                && !pack.project.is_empty()
                && Path::new(&repo.path).is_dir(),
            version: pack.version,
            ..PackCheck::default()
        };
        if older(&pack.user) {
            let skills = self.skills_of(None)?;
            let _guard = self.skill_lock.lock().await;
            check.updated_user = waiting(move || skills.refresh_pack()).await?;
        }
        if older(&pack.project) && repo.skill_pack == Some(true) {
            let (git, _changes) = self.git_exclusive(project).await?;
            if git.operation().await?.is_none() {
                let skills = self.skills_of(Some(project))?;
                let _guard = self.skill_lock.lock().await;
                check.updated_project = waiting(move || skills.refresh_pack()).await?;
            }
        }
        Ok(check)
    }

    /// Copies the skill into the project, or into the folders of the user.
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
        let kept = self.home().data.join("replaced");
        let _changes = match project {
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
        let (kept, left) = waiting(move || {
            let kept = if install {
                skills.install_pack(&order, &kept)?
            } else {
                skills.remove_pack(&order.folders, &kept)?
            };
            Ok((kept, skills.pack()))
        })
        .await?;
        if let Some(id) = project {
            self.remember_answer(id, &left)?;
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
}
