//! In which projects agents work right now, for all projects at once. A lamp
//! follows from the same states as the desks. Where the user does not follow
//! agents, it comes from the records alone, and some seconds later.
//!
//! It is asked for every few seconds, all day long. Most projects are quiet, so
//! only the times of the files are looked at, and only a project in which one
//! has just changed or a turn goes on is read. No program is started for it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use owo_git_domain::board::Agent;
use owo_git_domain::work::desks::LOST;
use owo_git_domain::work::desks::lamp::{Lamp, Place, lamp};
use serde::Serialize;

use super::board::now_seconds;
use super::trees::Look;
use super::{Workspace, lock};
use crate::error::Result;
use crate::true_path::real;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectLamp {
    pub project: String,
    #[serde(flatten)]
    pub lamp: Lamp,
}

impl Workspace {
    pub(super) async fn read_lamps(&self) -> Result<Vec<ProjectLamp>> {
        let mut wanted = self.unfinished_projects();
        // A test of an hour writes nothing, and its project stays lit.
        wanted.extend(lock(&self.following.lit).iter().cloned());
        wanted.extend(self.lately_changed().await?);
        let mut lamps = Vec::new();
        for project in self.repos().into_iter().map(|repo| repo.id) {
            if !wanted.contains(&project) {
                continue;
            }
            match self.lamp_of(&project).await {
                Ok(Some(lamp)) => lamps.push(ProjectLamp { project, lamp }),
                Ok(None) => {}
                // One folder that is gone does not take the others with it.
                Err(error) => tracing::debug!(code = error.code, "no lamp"),
            }
        }
        let lit = lamps.iter().map(|lamp| lamp.project.clone());
        *lock(&self.following.lit) = lit.collect();
        Ok(lamps)
    }

    async fn lamp_of(&self, project: &str) -> Result<Option<Lamp>> {
        let played = self.at_desks(project, Look::Brief).await?;
        let seated = self.seat(project, &played)?;
        let places = seated.iter().map(|one| {
            let agent = one.played.actor.agent;
            let since = one.spells.last().map_or(0, |last| last.from);
            Place {
                agent,
                id: one.id(),
                is_helper: one.is_helper(),
                spells: &one.spells,
                back_at: self.plan_back_at(agent, since),
            }
        });
        let places: Vec<Place> = places.collect();
        Ok(lamp(&places, now_seconds()))
    }

    /// Projects with a conversation that has just been written to.
    async fn lately_changed(&self) -> Result<BTreeSet<String>> {
        let since = SystemTime::now() - Duration::from_secs(LOST.unsigned_abs());
        let library = &self.boards.library;
        let talks = library.changed_since(since, &self.allowed_agents()).await?;
        if talks.is_empty() {
            return Ok(BTreeSet::new());
        }
        let folders = self.folders_of_projects().await;
        let talks = talks.iter().filter_map(|folder| owner(&folders, folder));
        Ok(talks.collect())
    }

    /// When the plan of an agent that was used up at `since` is there again, as
    /// far as it was asked for.
    fn plan_back_at(&self, agent: Agent, since: i64) -> Option<i64> {
        let plan = self.known_plan(agent)?;
        let full = plan.windows.iter().filter(|window| window.used >= 100);
        let ends = full.filter_map(|window| window.resets_at);
        let end = ends.filter(|at| *at > since).max();
        // It was asked for later, and there was something left.
        end.or((plan.checked_at > since).then_some(plan.checked_at))
    }
}

/// The project that a folder lies in, given the folders of all projects.
pub(super) fn owner(folders: &[(PathBuf, String)], folder: &Path) -> Option<String> {
    let project = |folder: &Path| {
        let around = folders.iter().filter(|(root, _)| folder.starts_with(root));
        let innermost = around.max_by_key(|(root, _)| root.components().count());
        innermost.map(|(_, project)| project.clone())
    };
    let folder = real(folder);
    // A work tree can lie anywhere, and only leads to its project.
    project(&folder).or_else(|| project(&real(&main_folder(&folder)?)))
}

/// The folder of the repository that a further work tree belongs to.
fn main_folder(folder: &Path) -> Option<PathBuf> {
    let link = folder.ancestors().map(|folder| folder.join(".git"));
    let text = link
        .filter(|link| link.is_file())
        .find_map(|link| std::fs::read_to_string(link).ok())?;
    let own = Path::new(text.strip_prefix("gitdir:")?.trim());
    let trees = own
        .parent()
        .filter(|trees| trees.ends_with(".git/worktrees"))?;
    trees.parent()?.parent().map(Path::to_path_buf)
}
