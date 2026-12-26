//! The switch for the hook in the settings of an agent (ADR-0060). Whatever is
//! written there is shown to the user before, word by word.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use owo_git_domain::board::Agent;
use owo_git_domain::follow::{is_new_enough, oldest, version_in};
use serde::Serialize;

use super::following::hooked_files;
use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::follow::{HookState, HookView, entries, file_of, look, refuse, set};
use crate::store::Home;
use crate::talks::folder_of;

const AGENTS: [Agent; 2] = [Agent::Codex, Agent::Claude];
/// Asking for a version starts the agent. The user updates it now and then, and
/// wants to see that a moment later.
const FRESH: Duration = Duration::from_secs(60);

/// What is switched on. Only files are read for this.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HooksView {
    pub agents: Vec<HookView>,
    pub projects: Vec<FollowedProject>,
}

/// Everything for the page where a hook is switched on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentHook {
    #[serde(flatten)]
    pub hook: HookView,
    /// Whether the agent is on this computer.
    pub installed: bool,
    pub version: Option<String>,
    /// The oldest version that says everything that is needed.
    pub oldest: String,
    /// What is added to the file.
    pub entries: String,
    /// Name of the error why it cannot be switched on.
    pub obstacle: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FollowedProject {
    pub id: String,
    pub name: String,
}

impl Workspace {
    /// `program` is this program, which the hook leads to.
    pub fn agent_hooks(&self, program: &Path) -> Result<HooksView> {
        let agents = AGENTS.into_iter();
        let agents = agents.map(|agent| self.hook_view(agent, program).map(|(view, _)| view));
        let followed = self.repos().into_iter();
        let followed = followed.filter(|repo| self.is_followed(&repo.id));
        Ok(HooksView {
            agents: agents.collect::<Result<_>>()?,
            projects: followed
                .map(|repo| FollowedProject {
                    id: repo.id,
                    name: repo.name,
                })
                .collect(),
        })
    }

    /// Both agents, with what is needed before their hooks are switched on.
    pub async fn hook_setup(&self, program: &Path) -> Result<Vec<AgentHook>> {
        let (codex, claude) = tokio::join!(
            self.agent_hook(AGENTS[0], program),
            self.agent_hook(AGENTS[1], program)
        );
        Ok(vec![codex?, claude?])
    }

    /// The error says why the file cannot be read.
    fn hook_view(&self, agent: Agent, program: &Path) -> Result<(HookView, Result<()>)> {
        let known = look(agent, &settings_folder(&self.home, agent)?, program);
        Ok(known.map_or_else(
            |error| {
                let view = HookView {
                    agent,
                    state: HookState::Off,
                    file: error.detail.clone().into(),
                    silenced: false,
                };
                (view, Err(error))
            },
            |view| (view, Ok(())),
        ))
    }

    async fn agent_hook(&self, agent: Agent, program: &Path) -> Result<AgentHook> {
        let version = self.version_lately(agent).await;
        let (hook, readable) = self.hook_view(agent, program)?;
        // What the user cannot change comes first.
        let obstacle = refuse(agent, &settings_folder(&self.home, agent)?).and(readable);
        let obstacle = obstacle.and_then(|()| too_old(agent, &version)).err();
        let is_missing = |error: &EngineError| error.code == "agent_not_found";
        Ok(AgentHook {
            hook,
            installed: !version.as_ref().is_err_and(is_missing),
            version: version.ok().flatten(),
            oldest: oldest(agent),
            entries: entries(agent, program),
            obstacle: obstacle.map(|error| error.code),
        })
    }

    /// Puts the hook into the settings of the agent, or takes it out if there
    /// is no `program`. The user has seen what is written and agreed to it.
    pub async fn set_agent_hook(&self, agent: Agent, program: Option<&Path>) -> Result<()> {
        if program.is_some() {
            too_old(agent, &self.version_of(agent).await)?;
        }
        let _alone = self.skill_lock.lock().await;
        let folder = settings_folder(&self.home, agent)?;
        if program.is_some() {
            refuse(agent, &folder)?;
            // First, so that nothing can stay behind that nobody remembers.
            self.following.note_hook(&file_of(agent, &folder), true)?;
            set(agent, &folder, program)?;
        } else {
            for folder in places(agent, Some(folder), &self.following.hooked()) {
                set(agent, &folder, None)?;
                self.following.note_hook(&file_of(agent, &folder), false)?;
            }
            self.stop_hearing(agent);
        }
        tracing::info!(?agent, on = program.is_some(), "hook of an agent changed");
        Ok(())
    }

    /// `None` if it says something else.
    async fn version_of(&self, agent: Agent) -> Result<Option<String>> {
        let version = version_in(&self.hear(agent, &["--version"]).await?);
        let mut known = lock(&self.following.versions);
        known.retain(|(of, _, _)| *of != agent);
        known.push((agent, Instant::now(), version.clone()));
        Ok(version)
    }

    async fn version_lately(&self, agent: Agent) -> Result<Option<String>> {
        let known = {
            let known = lock(&self.following.versions);
            let mut own = known.iter().filter(|(of, _, _)| *of == agent);
            own.find(|(_, at, _)| at.elapsed() < FRESH).cloned()
        };
        match known {
            Some((_, _, version)) => Ok(version),
            None => self.version_of(agent).await,
        }
    }
}

/// What an older one does with settings that it does not know is not known.
fn too_old(agent: Agent, version: &Result<Option<String>>) -> Result<()> {
    let version = version.as_ref().map_err(Clone::clone)?;
    let version = version.as_deref().unwrap_or_default();
    match is_new_enough(agent, version) {
        true => Ok(()),
        false => Err(EngineError::new("hook_agent_too_old", version)),
    }
}

/// For the removal of this program. Returns the folders with an entry that could
/// not be taken out. What stays behind there does nothing.
pub fn remove_hooks(home: &Home) -> Vec<PathBuf> {
    let hooked = hooked_files(home);
    let mut left = Vec::new();
    for agent in AGENTS {
        let mut folders = places(agent, settings_folder(home, agent).ok(), &hooked);
        folders.retain(|folder| set(agent, folder, None).is_err());
        left.extend(folders);
    }
    left
}

/// Every folder in which the hook of an agent can be. Variables move the
/// settings, and they can be other ones than when it was written.
fn places(agent: Agent, own: Option<PathBuf>, hooked: &BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
    let former = hooked.iter().filter_map(|file| {
        let folder = file.parent()?;
        (file_of(agent, folder) == *file).then(|| folder.to_path_buf())
    });
    former.chain(own).collect()
}

fn settings_folder(home: &Home, agent: Agent) -> Result<PathBuf> {
    folder_of(home, agent).ok_or_else(|| EngineError::code("no_home_folder"))
}
