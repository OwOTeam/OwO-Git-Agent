//! The switches for the hooks in the settings of an agent: the one that says the
//! steps (ADR-0060), and the one that holds commands of Git (ADR-0072). Whatever
//! is written there is shown to the user before, word by word.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use owo_git_domain::board::Agent;
use owo_git_domain::follow::{is_new_enough, oldest, version_in};
use serde::Serialize;

use super::consents::Consents;
use super::following::FOLLOWED;
use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::follow::{Hook, HookState, HookView, Purpose, entries, file_of, look, refuse, set};
use crate::hold::HELD;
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
    /// The hooks that hold commands, and where the user wants that.
    pub holds: Vec<HookView>,
    pub held: Vec<FollowedProject>,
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
    /// The other hook, which holds commands. It goes into the same file.
    pub hold: HoldHook,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HoldHook {
    pub state: HookState,
    pub entries: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FollowedProject {
    pub id: String,
    pub name: String,
}

impl Workspace {
    /// `program` is this program, which the hook leads to.
    pub fn agent_hooks(&self, program: &Path) -> Result<HooksView> {
        let views = |purpose| {
            let agents = AGENTS.into_iter();
            let views = agents.map(|agent| {
                let view = self.hook_view(Hook::new(agent, purpose), program);
                view.map(|(view, _)| view)
            });
            views.collect::<Result<Vec<_>>>()
        };
        let projects = |consents: &Consents| {
            let repos = self.repos().into_iter();
            let chosen = repos.filter(|repo| consents.has(&repo.id));
            let named = chosen.map(|repo| FollowedProject {
                id: repo.id,
                name: repo.name,
            });
            named.collect()
        };
        Ok(HooksView {
            agents: views(Purpose::Step)?,
            projects: projects(&self.following.consents),
            holds: views(Purpose::Hold)?,
            held: projects(&self.holding.consents),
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
    fn hook_view(&self, hook: Hook, program: &Path) -> Result<(HookView, Result<()>)> {
        let agent = hook.agent;
        let known = look(hook, &settings_folder(&self.home, agent)?, program);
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
        let step = Hook::new(agent, Purpose::Step);
        let hold = Hook::new(agent, Purpose::Hold);
        let (hook, readable) = self.hook_view(step, program)?;
        // What the user cannot change comes first.
        let obstacle = refuse(agent, &settings_folder(&self.home, agent)?).and(readable);
        let obstacle = obstacle.and_then(|()| too_old(agent, &version)).err();
        let is_missing = |error: &EngineError| error.code == "agent_not_found";
        Ok(AgentHook {
            hook,
            installed: !version.as_ref().is_err_and(is_missing),
            version: version.ok().flatten(),
            oldest: oldest(agent),
            entries: entries(step, program),
            obstacle: obstacle.map(|error| error.code),
            hold: HoldHook {
                state: self.hook_view(hold, program)?.0.state,
                entries: entries(hold, program),
            },
        })
    }

    /// Puts the hook into the settings of the agent, or takes it out if there
    /// is no `program`. The user has seen what is written and agreed to it.
    pub async fn set_agent_hook(&self, agent: Agent, program: Option<&Path>) -> Result<()> {
        self.set_hook(Hook::new(agent, Purpose::Step), program)
            .await?;
        if program.is_none() {
            self.stop_hearing(agent);
        }
        Ok(())
    }

    /// The one entry shared by the reserve check and Git previews. Changing
    /// either policy never removes it. Only an explicit disconnect does.
    pub async fn set_hold_hook(&self, agent: Agent, program: Option<&Path>) -> Result<()> {
        self.set_hook(Hook::new(agent, Purpose::Hold), program)
            .await?;
        self.refresh_reserve_gate();
        Ok(())
    }

    /// Check the same path and entry as the setup page. An outdated hook may
    /// point at an older version that does not know about the reserve.
    pub(super) fn hold_connected(&self, agent: Agent) -> bool {
        let Ok(program) = std::env::current_exe() else {
            return false;
        };
        let hook = Hook::new(agent, Purpose::Hold);
        self.hook_view(hook, &program)
            .is_ok_and(|(view, _)| view.state == HookState::On && !view.silenced)
    }

    async fn set_hook(&self, hook: Hook, program: Option<&Path>) -> Result<()> {
        let (agent, purpose) = (hook.agent, hook.purpose);
        let consents = match purpose {
            Purpose::Step => &self.following.consents,
            Purpose::Hold => &self.holding.consents,
        };
        if program.is_some() {
            too_old(agent, &self.version_of(agent).await)?;
        }
        let _alone = self.skill_lock.lock().await;
        let folder = settings_folder(&self.home, agent)?;
        if program.is_some() {
            refuse(agent, &folder)?;
            // First, so that nothing can stay behind that nobody remembers.
            consents.note_hook(&file_of(agent, &folder), true)?;
            set(hook, &folder, program)?;
        } else {
            for folder in places(agent, Some(folder), &consents.hooked()) {
                set(hook, &folder, None)?;
                consents.note_hook(&file_of(agent, &folder), false)?;
            }
        }
        tracing::info!(
            ?agent,
            ?purpose,
            on = program.is_some(),
            "hook of an agent changed"
        );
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
    let mut left = BTreeSet::new();
    for (purpose, file) in [(Purpose::Step, FOLLOWED), (Purpose::Hold, HELD)] {
        // Without the list, the usual place is still looked at.
        let hooked = Consents::open(home, file).map(|consents| consents.hooked());
        let hooked = hooked.unwrap_or_default();
        for agent in AGENTS {
            let mut folders = places(agent, settings_folder(home, agent).ok(), &hooked);
            folders.retain(|folder| set(Hook::new(agent, purpose), folder, None).is_err());
            left.extend(folders);
        }
    }
    left.into_iter().collect()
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
