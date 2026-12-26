//! Following agents that the user has started elsewhere (ADR-0060): in which
//! projects the user wants it, and what their hooks say. The switch for the hook
//! itself is in `hooks.rs`.
//!
//! Every program of the user can say a step, also an agent that makes one up.
//! So a step is only ever shown. Nothing is done, allowed or given out because
//! of one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use owo_git_domain::board::Agent;
use owo_git_domain::follow::{Deed, Happened, Live, PATIENCE, Seen, Step, Who};
use owo_git_domain::work::places::placed;
use owo_git_domain::work::scene::Played;
use serde::{Deserialize, Serialize};

use super::{Workspace, lock};
use crate::error::Result;
use crate::follow::{Ear, News, NewsView, now};
use crate::store::{Home, read_json, write_json};
use crate::true_path::real;

/// Agents begin new work trees while they work.
const FRESH: Duration = Duration::from_secs(30);

pub(super) struct Following {
    file: PathBuf,
    rules: Mutex<Rules>,
    /// Only in memory. After a restart, the records say what was before.
    live: Mutex<Live>,
    ear: Mutex<Hearing>,
    roots: tokio::sync::Mutex<Option<Roots>>,
    pub(super) news: Arc<News>,
    /// Projects whose lamp was on the last time somebody asked.
    pub(super) lit: Mutex<BTreeSet<String>>,
    /// What each agent said about its version, and when.
    pub(super) versions: Mutex<Vec<(Agent, Instant, Option<String>)>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Rules {
    /// Ids of the projects. Nobody is followed until the user wants it.
    projects: BTreeSet<String>,
    /// Files that a hook was written to. The variables that move the settings
    /// of an agent can be other ones when it is taken out again.
    hooks: BTreeSet<PathBuf>,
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
        Ok(Following {
            rules: Mutex::new(read_json(&file_in(home))?.unwrap_or_default()),
            live: Mutex::default(),
            ear: Mutex::default(),
            roots: tokio::sync::Mutex::default(),
            news: Arc::default(),
            lit: Mutex::default(),
            versions: Mutex::default(),
            file: file_in(home),
        })
    }

    /// Saved first: a consent that was taken back must not come again.
    fn change(&self, change: impl FnOnce(&mut Rules)) -> Result<()> {
        let mut rules = lock(&self.rules);
        let mut new = rules.clone();
        change(&mut new);
        write_json(&self.file, &new)?;
        *rules = new;
        Ok(())
    }

    pub fn hooked(&self) -> BTreeSet<PathBuf> {
        lock(&self.rules).hooks.clone()
    }

    pub fn note_hook(&self, file: &Path, is_there: bool) -> Result<()> {
        if lock(&self.rules).hooks.contains(file) == is_there {
            return Ok(());
        }
        self.change(|rules| {
            match is_there {
                true => rules.hooks.insert(file.to_path_buf()),
                false => rules.hooks.remove(file),
            };
        })
    }
}

fn file_in(home: &Home) -> PathBuf {
    home.config.join("followed.json")
}

/// The same without a service, for the removal of this program.
pub(super) fn hooked_files(home: &Home) -> BTreeSet<PathBuf> {
    let rules: Option<Rules> = read_json(&file_in(home)).ok().flatten();
    rules.unwrap_or_default().hooks
}

impl Workspace {
    pub fn is_followed(&self, id: &str) -> bool {
        lock(&self.following.rules).projects.contains(id)
    }

    /// The user wants to see what outside agents do in a project, or not any
    /// more. A work tree has no consent of its own.
    pub async fn follow(&self, id: &str, on: bool) -> Result<()> {
        self.set_followed(&self.project(id)?.id, on)?;
        // Its work trees are not known yet.
        *self.following.roots.lock().await = None;
        Ok(())
    }

    pub(super) fn set_followed(&self, id: &str, on: bool) -> Result<()> {
        if self.is_followed(id) != on {
            self.following.change(|rules| {
                match on {
                    true => rules.projects.insert(id.to_owned()),
                    false => rules.projects.remove(id),
                };
            })?;
        }
        if !on {
            lock(&self.following.live).forget(id);
        }
        self.following.news.tell(id);
        self.listen_if_wanted()
    }

    /// The service listens on this port from now on.
    pub fn listen(&self, port: u16) -> Result<()> {
        self.forget_unknown()?;
        lock(&self.following.ear).port = Some(port);
        self.listen_if_wanted()
    }

    /// Nobody can see or take back a consent for something that is no project.
    fn forget_unknown(&self) -> Result<()> {
        let known: BTreeSet<String> = self.repos().into_iter().map(|repo| repo.id).collect();
        if lock(&self.following.rules).projects.is_subset(&known) {
            return Ok(());
        }
        self.following
            .change(|rules| rules.projects.retain(|id| known.contains(id)))
    }

    /// The service ends.
    pub fn stop_listening(&self) {
        let mut hearing = lock(&self.following.ear);
        hearing.port = None;
        self.following.news.close();
        if let Some(ear) = hearing.ear.take() {
            ear.close(&self.home);
        }
    }

    /// Without a project to follow there is no ear, and hooks end at once.
    fn listen_if_wanted(&self) -> Result<()> {
        // Two switches at once: whoever comes last here decides.
        let mut hearing = lock(&self.following.ear);
        let is_wanted = !lock(&self.following.rules).projects.is_empty();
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
        let is_wish = matches!(step.what, Happened::Wants { .. });
        lock(&self.following.live).take(project, step);
        self.following.news.tell(project);
        if is_wish {
            // It only counts after a while, and no message comes then.
            let (news, project) = (Arc::clone(&self.following.news), project.clone());
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(PATIENCE.unsigned_abs())).await;
                news.tell(&project);
            });
        }
        Heard::Kept
    }

    /// What everybody in a project does now, as far as their hooks say so.
    pub fn followed_now(&self, id: &str) -> Vec<Seen> {
        lock(&self.following.live).seen(id, now())
    }

    /// The same, after the records have ended what no hook has ended.
    pub(super) fn settled_now(&self, id: &str, played: &[Played]) -> Vec<Seen> {
        let mut live = lock(&self.following.live);
        let now = now();
        for who in live.seen(id, now).into_iter().map(|seen| seen.who) {
            let mut all = played.iter();
            if let Some(own) = all.find(|one| who.is_at(one.actor.agent, &one.actor.id)) {
                live.settle(&who, &own.acts);
            }
        }
        live.seen(id, now)
    }

    /// The user has answered an agent in its own terminal. Nothing is told to
    /// the agent, only the state is another one. `false` if it did not wait any
    /// more. `since` are seconds since 1970, as they were shown.
    pub fn was_answered(&self, id: &str, agent: Agent, actor: &str, since: i64) -> Result<bool> {
        let id = self.project(id)?.id;
        let mut live = lock(&self.following.live);
        let is_it = |who: &Who| who.is_at(agent, actor);
        let seen = live.seen(&id, now()).into_iter().map(|seen| seen.who);
        let who = seen.into_iter().find(is_it);
        let answered = who.is_some_and(|who| live.answered(&id, &who, since));
        drop(live);
        self.following.news.tell(&id);
        Ok(answered)
    }

    /// Projects in which somebody was heard of.
    pub(super) fn heard_projects(&self) -> BTreeSet<String> {
        let live = lock(&self.following.live);
        live.projects().into_iter().map(str::to_owned).collect()
    }

    /// Projects in which somebody may still be at work, by the hooks.
    pub(super) fn unfinished_projects(&self) -> BTreeSet<String> {
        let live = lock(&self.following.live);
        let projects = live.unfinished(now()).into_iter();
        projects.map(str::to_owned).collect()
    }

    /// The hook of an agent was taken out.
    pub(super) fn stop_hearing(&self, agent: Agent) {
        let projects = self.heard_projects();
        lock(&self.following.live).forget_agent(agent);
        for project in projects {
            self.following.news.tell(&project);
        }
    }

    /// Waits until something happens in a project that is followed.
    pub async fn follow_news(&self, after: Option<u64>) -> NewsView {
        self.following.news.after(after).await
    }

    /// All projects with their folders and further work trees, also those that
    /// nobody follows: such a tree can lie inside of a project that is followed.
    pub(super) async fn folders_of_projects(&self) -> Vec<(PathBuf, String)> {
        let mut known = self.following.roots.lock().await;
        let repos = self.repos();
        let projects: Vec<String> = repos.iter().map(|repo| repo.id.clone()).collect();
        let is_fresh = |roots: &&Roots| roots.read.elapsed() < FRESH && roots.projects == projects;
        if let Some(roots) = known.as_ref().filter(is_fresh) {
            return roots.folders.clone();
        }
        // A work tree that is a project itself belongs to nobody else.
        let own = repos.iter();
        let own = own.map(|repo| (real(Path::new(&repo.path)), repo.id.clone()));
        let mut found: BTreeMap<PathBuf, String> = own.collect();
        for (tree, project) in self.further_trees() {
            found.entry(real(&tree)).or_insert(project);
        }
        let folders: Vec<(PathBuf, String)> = found.into_iter().collect();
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
