//! The switch for the hook in the settings of an agent (ADR-0060). Whatever is
//! written there is shown to the user before, word by word.

use std::path::{Path, PathBuf};

use owo_git_domain::board::Agent;
use owo_git_domain::follow::{is_new_enough, oldest, version_in};
use serde::Serialize;

use super::Workspace;
use crate::error::{EngineError, Result};
use crate::follow::{HookState, entries, look, refuse, set};
use crate::store::Home;
use crate::talks::folder_of;

const AGENTS: [Agent; 2] = [Agent::Codex, Agent::Claude];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HooksView {
    pub agents: Vec<AgentHook>,
    pub projects: Vec<FollowedProject>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentHook {
    pub agent: Agent,
    /// Whether the agent is on this computer.
    pub installed: bool,
    pub version: Option<String>,
    /// The oldest version that says everything that is needed.
    pub oldest: String,
    pub state: HookState,
    /// The user has switched off all hooks, so this one does nothing either.
    pub silenced: bool,
    /// The one file that is changed.
    pub file: PathBuf,
    /// What is added to it.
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
    pub async fn agent_hooks(&self, program: &Path) -> Result<HooksView> {
        let (codex, claude) = tokio::join!(
            self.agent_hook(AGENTS[0], program),
            self.agent_hook(AGENTS[1], program)
        );
        let followed = self.repos().into_iter();
        let followed = followed.filter(|repo| self.is_followed(&repo.id));
        Ok(HooksView {
            agents: vec![codex?, claude?],
            projects: followed
                .map(|repo| FollowedProject {
                    id: repo.id,
                    name: repo.name,
                })
                .collect(),
        })
    }

    async fn agent_hook(&self, agent: Agent, program: &Path) -> Result<AgentHook> {
        let folder = settings_folder(&self.home, agent)?;
        let version = self.version_of(agent).await;
        let known = look(agent, &folder, program);
        // What the user cannot change comes first.
        let obstacle = refuse(agent, &folder).err();
        let obstacle = obstacle.or(known.as_ref().err().cloned());
        let obstacle = obstacle.or(too_old(agent, &version).err());
        let is_missing = |error: &EngineError| error.code == "agent_not_found";
        let (state, silenced, file) = match known {
            Ok(known) => (known.state, known.silenced, known.file),
            // The obstacle says that the file cannot be read.
            Err(error) => (HookState::Off, false, error.detail.into()),
        };
        Ok(AgentHook {
            agent,
            installed: !version.as_ref().is_err_and(is_missing),
            version: version.ok().flatten(),
            oldest: oldest(agent),
            state,
            silenced,
            file,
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
        set(agent, &settings_folder(&self.home, agent)?, program)?;
        if program.is_none() {
            self.stop_hearing(agent);
        }
        tracing::info!(?agent, on = program.is_some(), "hook of an agent changed");
        Ok(())
    }

    /// `None` if it says something else.
    async fn version_of(&self, agent: Agent) -> Result<Option<String>> {
        Ok(version_in(&self.hear(agent, &["--version"]).await?))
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

/// For the removal of this program. Returns the files that could not be changed.
/// What stays behind there does nothing.
pub fn remove_hooks(home: &Home) -> Vec<PathBuf> {
    let remove = |agent| {
        let folder = settings_folder(home, agent).ok()?;
        set(agent, &folder, None).err().map(|_| folder)
    };
    AGENTS.into_iter().filter_map(remove).collect()
}

fn settings_folder(home: &Home, agent: Agent) -> Result<PathBuf> {
    folder_of(home, agent).ok_or_else(|| EngineError::code("no_home_folder"))
}
