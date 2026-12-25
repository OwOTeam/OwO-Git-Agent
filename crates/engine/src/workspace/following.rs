//! Following agents that the user has started elsewhere (ADR-0060): in which
//! projects the user wants it, what their hooks say, and the switch for the
//! hook itself.
//!
//! Every program of the user can say a step, also an agent that makes one up.
//! So a step is only ever shown. Nothing is done, allowed or given out because
//! of one.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use owo_git_domain::board::Agent;
use owo_git_domain::follow::{Deed, Happened, Live, Seen, Step};
use owo_git_domain::work::places::placed;
use serde::{Deserialize, Serialize};

use super::places::without_prefix;
use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::follow::{Ear, HookView, look, set};
use crate::git::Git;
use crate::store::{Home, read_json, write_json};
use crate::talks::folder_of;

/// Agents begin new work trees while they work.
const FRESH: Duration = Duration::from_secs(30);

pub(super) struct Following {
    file: PathBuf,
    rules: Mutex<Rules>,
    /// Only in memory. After a restart, the records say what was before.
    live: Mutex<Live>,
    ear: Mutex<Hearing>,
    roots: tokio::sync::Mutex<Option<Roots>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Rules {
    /// Ids of the projects. Nobody is followed until the user wants it.
    projects: BTreeSet<String>,
}

#[derive(Default)]
struct Hearing {
    /// Set while the service runs.
    port: Option<u16>,
    ear: Option<Ear>,
}

/// Folders of projects, and to which each belongs.
struct Roots {
    read: Instant,
    /// The projects of that moment. One that is added inside of another has a
    /// consent of its own from then on.
    projects: Vec<String>,
    folders: Vec<(PathBuf, String)>,
}

/// What became of a step. The hook does not care, but tests do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    Kept,
    /// The user does not want to know, or it belongs to no project.
    Dropped,
    /// Whoever sent it does not have the key.
    Stranger,
}

impl Following {
    pub fn open(home: &Home) -> Result<Self> {
        let file = home.config.join("followed.json");
        Ok(Following {
            rules: Mutex::new(read_json(&file)?.unwrap_or_default()),
            live: Mutex::default(),
            ear: Mutex::default(),
            roots: tokio::sync::Mutex::default(),
            file,
        })
    }
}

impl Workspace {
    /// The hook of an agent, as it stands in its settings.
    pub fn agent_hook(&self, agent: Agent, program: &Path) -> Result<HookView> {
        look(agent, &self.settings_folder(agent)?, program)
    }

    /// Puts the hook into the settings of the agent, or takes it out if there
    /// is no `program`. The user has seen what is written and agreed to it.
    pub async fn set_agent_hook(&self, agent: Agent, program: Option<&Path>) -> Result<()> {
        let _alone = self.skill_lock.lock().await;
        set(agent, &self.settings_folder(agent)?, program)?;
        tracing::info!(?agent, on = program.is_some(), "hook of an agent changed");
        Ok(())
    }

    fn settings_folder(&self, agent: Agent) -> Result<PathBuf> {
        folder_of(&self.home, agent).ok_or_else(|| EngineError::code("no_home_folder"))
    }

    pub fn is_followed(&self, id: &str) -> bool {
        lock(&self.following.rules).projects.contains(id)
    }

    /// The user wants to see what outside agents do in a project, or not any
    /// more.
    pub async fn follow(&self, id: &str, on: bool) -> Result<()> {
        self.set_followed(&self.repo(id)?.id, on)?;
        // Its work trees are not known yet.
        *self.following.roots.lock().await = None;
        Ok(())
    }

    /// Saved first: a consent that was taken back must not come again.
    pub(super) fn set_followed(&self, id: &str, on: bool) -> Result<()> {
        if self.is_followed(id) != on {
            let mut rules = lock(&self.following.rules);
            let mut new = rules.clone();
            match on {
                true => new.projects.insert(id.to_owned()),
                false => new.projects.remove(id),
            };
            write_json(&self.following.file, &new)?;
            *rules = new;
        }
        if !on {
            lock(&self.following.live).forget(id);
        }
        self.listen_if_wanted()
    }

    /// The service listens on this port from now on.
    pub fn listen(&self, port: u16) -> Result<()> {
        lock(&self.following.ear).port = Some(port);
        self.listen_if_wanted()
    }

    /// The service ends.
    pub fn stop_listening(&self) {
        let mut hearing = lock(&self.following.ear);
        hearing.port = None;
        if let Some(ear) = hearing.ear.take() {
            ear.close(&self.home);
        }
    }

    /// Without a project to follow there is no ear, and hooks end at once.
    fn listen_if_wanted(&self) -> Result<()> {
        let is_wanted = !lock(&self.following.rules).projects.is_empty();
        let mut hearing = lock(&self.following.ear);
        match (hearing.port, &hearing.ear) {
            (Some(port), None) if is_wanted => {
                hearing.ear = Some(Ear::open(&self.home, port)?);
            }
            (_, Some(ear)) if !is_wanted => {
                ear.close(&self.home);
                hearing.ear = None;
            }
            _ => {}
        }
        Ok(())
    }

    /// A step that a hook has told. Nothing of it gets into the log.
    pub async fn hear_step(&self, key: &str, step: Step) -> Heard {
        let is_known = |ear: &Ear| ear.accepts(key);
        if !lock(&self.following.ear).ear.as_ref().is_some_and(is_known) {
            return Heard::Stranger;
        }
        if !self.allowed_agents().contains(&step.who.agent) {
            return Heard::Dropped;
        }
        let Some(mut step) = step.checked(now()) else {
            return Heard::Dropped;
        };
        let folder = real(Path::new(&step.folder));
        let folders = self.folders_of_projects().await;
        let around = folders.iter().filter(|(root, _)| folder.starts_with(root));
        // A project inside of another one has a consent of its own.
        let innermost = around.max_by_key(|(root, _)| root.components().count());
        let Some((root, project)) = innermost.filter(|(_, id)| self.is_followed(id)) else {
            return Heard::Dropped;
        };
        step.folder = root.to_string_lossy().into_owned();
        let own = folders.iter().filter(|(_, id)| id == project);
        let own: Vec<PathBuf> = own.map(|(root, _)| root.clone()).collect();
        if let Happened::Began { deed, .. } | Happened::Wants { deed } = &mut step.what {
            put_in_place(deed, &own);
        }
        lock(&self.following.live).take(project, step);
        Heard::Kept
    }

    /// What everybody in a project does now, as far as their hooks say so.
    pub fn followed_now(&self, id: &str) -> Result<Vec<Seen>> {
        let id = self.repo(id)?.id;
        Ok(lock(&self.following.live).seen(&id, now()))
    }

    /// All projects with their folders, and the further work trees of those
    /// that are followed.
    async fn folders_of_projects(&self) -> Vec<(PathBuf, String)> {
        let mut known = self.following.roots.lock().await;
        let repos = self.repos();
        let projects: Vec<String> = repos.iter().map(|repo| repo.id.clone()).collect();
        let is_fresh = |roots: &&Roots| roots.read.elapsed() < FRESH && roots.projects == projects;
        if let Some(roots) = known.as_ref().filter(is_fresh) {
            return roots.folders.clone();
        }
        let mut folders = Vec::new();
        for repo in repos.iter().filter(|repo| self.is_followed(&repo.id)) {
            // One that is gone for now has no work trees to look for.
            let trees = Git::new(&repo.path).worktrees().await.unwrap_or_default();
            let trees = trees.iter().map(|tree| (real(tree), repo.id.clone()));
            folders.extend(trees);
        }
        // Of two for the same folder, the last counts: a work tree that is a
        // project itself.
        let own = repos.into_iter();
        folders.extend(own.map(|repo| (real(Path::new(&repo.path)), repo.id)));
        *known = Some(Roots {
            read: Instant::now(),
            projects,
            folders: folders.clone(),
        });
        folders
    }
}

/// Files of the project by their way inside of it. Of others only the name:
/// where they lie is nobody's business.
fn put_in_place(deed: &mut Deed, roots: &[PathBuf]) {
    let Deed::Edits { files } = deed else {
        return;
    };
    for file in files {
        let path = PathBuf::from(&file.path);
        // A new file does not exist yet, but its folder does.
        let whole = match (path.parent(), path.file_name()) {
            (Some(folder), Some(name)) => real(folder).join(name),
            _ => path,
        };
        match placed(&whole.to_string_lossy(), roots) {
            Some((folder, path)) => {
                file.folder = Some(folder);
                file.path = path;
            }
            None => {
                let name = file.path.rsplit(['/', '\\']).next().unwrap_or_default();
                file.path = name.to_owned();
                file.folder = None;
            }
        }
    }
}

/// Git and the agents can name the same folder differently if a link leads
/// there.
fn real(path: &Path) -> PathBuf {
    let real = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    without_prefix(real)
}

/// Milliseconds since 1970.
fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(0))
}
