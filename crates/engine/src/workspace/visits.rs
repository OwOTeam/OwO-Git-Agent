//! Agents the user started elsewhere, while they use the tools of this
//! program: who is here, what they did, and a switch to stop them.
//!
//! The switch is not one of the settings. A window that still shows old ones
//! saves all of them at once, and would let the agents in again.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use owo_git_domain::git_command::Operation;
use owo_git_domain::hidden::revealed;
use owo_git_domain::model::RepoEntry;
use owo_git_domain::requests::Ending;
use owo_git_domain::time::rfc3339;
use owo_git_domain::visits::{Elsewhere, Use, Visitor, Visits};
use serde::{Deserialize, Serialize};

use super::board::now_seconds;
use super::requests::REQUEST;
use super::tools::TOOLS;
use super::{Workspace, lock};
use crate::error::Result;
use crate::store::{Home, read_json, write_json};

/// Bytes. No system opens a longer one.
const LONGEST_FOLDER: usize = 4096;

pub(super) struct Outside {
    file: PathBuf,
    rules: Mutex<Rules>,
    visits: Mutex<Visits>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Rules {
    /// Every use of a tool is refused.
    paused: bool,
    /// Says in the window that somebody is here. The list is always there.
    shown: bool,
    /// These may still look, but not ask for a Git command.
    stopped: Vec<Stopped>,
}

/// An agent in one project. It is known only by the name it gives itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stopped {
    /// Id of the project.
    pub project: String,
    pub name: Option<String>,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            paused: false,
            shown: true,
            stopped: Vec::new(),
        }
    }
}

impl Outside {
    pub fn open(home: &Home) -> Result<Self> {
        let file = home.config.join("outside-agents.json");
        Ok(Outside {
            rules: Mutex::new(read_json(&file)?.unwrap_or_default()),
            visits: Mutex::default(),
            file,
        })
    }

    /// Saved first: a pause that is gone after a restart is none.
    fn change(&self, change: impl FnOnce(&mut Rules)) -> Result<()> {
        let mut rules = lock(&self.rules);
        let mut new = rules.clone();
        change(&mut new);
        write_json(&self.file, &new)?;
        *rules = new;
        Ok(())
    }
}

/// Only what is named changes.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VisitsChange {
    pub paused: Option<bool>,
    pub shown: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VisitsView {
    pub paused: bool,
    pub shown: bool,
    /// Who may not ask for a Git command any more, and where.
    pub stopped: Vec<StoppedView>,
    /// The latest first.
    pub visits: Vec<VisitView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StoppedView {
    pub project: String,
    pub project_name: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VisitView {
    pub id: u64,
    /// One conversation of an agent.
    pub connection: String,
    /// What the agent calls itself. Nobody has checked it.
    pub name: Option<String>,
    /// Name of the project.
    pub project: Option<String>,
    /// The folder it was in, if that belongs to no project.
    pub elsewhere: Option<ElsewhereView>,
    pub tool: Option<&'static str>,
    /// Name of the error with which it was turned away.
    pub refused: Option<&'static str>,
    /// Only for a request to change something with Git, and how it stands.
    pub operation: Option<Operation>,
    pub ended: Option<Ending>,
    /// Why it ended like that, in the words of the error. Only if the user has to
    /// do something about it.
    pub why: Option<String>,
    pub count: u32,
    pub failed: u32,
    /// It is happening, or was a moment ago.
    pub now: bool,
    pub first: String,
    pub last: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ElsewhereView {
    /// Letters that cannot be seen have a sign.
    pub folder: String,
    pub place: Whereabouts,
}

/// What the user can do about a folder that belonged to no project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Whereabouts {
    /// It lies in a repository that is not on the list.
    NotListed,
    /// By now it belongs to a project.
    Listed,
    /// It lies in no repository, so it cannot be put on the list.
    NoRepository,
}

/// A use of a tool. If nobody says how it ended, it has failed.
pub(super) struct Call<'a> {
    visits: &'a Mutex<Visits>,
    /// `None` if it was refused, and so is over already.
    line: Option<u64>,
    failed: bool,
}

impl Call<'_> {
    pub fn ended(mut self, failed: bool) {
        self.failed = failed;
    }
}

impl Drop for Call<'_> {
    fn drop(&mut self) {
        if let Some(line) = self.line {
            lock(self.visits).end(line, self.failed, now_seconds());
        }
    }
}

impl Workspace {
    pub fn visits(&self) -> VisitsView {
        let rules = lock(&self.outside.rules).clone();
        let repos = self.repos();
        // A project that was removed from the list has no name any more.
        let name = |id: &String| repos.iter().find(|repo| repo.id == *id);
        let now = now_seconds();
        let visits = lock(&self.outside.visits);
        let visits = visits.latest().into_iter().map(|visit| VisitView {
            id: visit.id,
            connection: visit.what.visitor.connection.clone(),
            name: visit.what.visitor.name.clone(),
            project: visit
                .what
                .project
                .as_ref()
                .and_then(name)
                .map(|repo| repo.name.clone()),
            elsewhere: visit.what.elsewhere.as_ref().map(|one| self.seen(one)),
            tool: visit.what.tool,
            refused: visit.what.refused,
            operation: visit.what.operation,
            ended: visit.ended,
            why: visit.why.clone(),
            count: visit.count,
            failed: visit.failed,
            now: visit.is_now(now),
            first: rfc3339(visit.first),
            last: rfc3339(visit.last),
        });
        // A project that was removed from the list has nobody to ask.
        let stopped = rules.stopped.into_iter().filter_map(|stopped| {
            let project_name = name(&stopped.project)?.name.clone();
            Some(StoppedView {
                project: stopped.project,
                project_name,
                name: stopped.name,
            })
        });
        VisitsView {
            paused: rules.paused,
            shown: rules.shown,
            stopped: stopped.collect(),
            visits: visits.collect(),
        }
    }

    fn seen(&self, elsewhere: &Elsewhere) -> ElsewhereView {
        let folder = revealed(&elsewhere.folder);
        // What is shown is what would be added.
        let can_be_added = elsewhere.in_repository && folder == elsewhere.folder;
        let place = if self.is_listed(Path::new(&elsewhere.folder)) {
            Whereabouts::Listed
        } else if can_be_added {
            Whereabouts::NotListed
        } else {
            Whereabouts::NoRepository
        };
        ElsewhereView { folder, place }
    }

    pub fn change_visits(&self, change: VisitsChange) -> Result<VisitsView> {
        self.outside.change(|rules| {
            rules.paused = change.paused.unwrap_or(rules.paused);
            rules.shown = change.shown.unwrap_or(rules.shown);
        })?;
        if change.paused == Some(true) {
            self.requests.withdraw_requests();
        }
        Ok(self.visits())
    }

    pub(super) fn stop_asking(&self, project: &str, name: Option<&str>) -> Result<()> {
        let stopped = Stopped {
            project: project.to_owned(),
            name: name.map(str::to_owned),
        };
        self.outside.change(|rules| {
            if !rules.stopped.contains(&stopped) {
                rules.stopped.push(stopped);
            }
        })
    }

    /// Takes back `stop_asking`.
    pub fn let_ask(&self, whom: &Stopped) -> Result<VisitsView> {
        self.outside
            .change(|rules| rules.stopped.retain(|stopped| stopped != whom))?;
        Ok(self.visits())
    }

    pub(super) fn may_ask(&self, repo: &RepoEntry, visitor: &Visitor) -> bool {
        let rules = lock(&self.outside.rules);
        let is_meant =
            |stopped: &Stopped| stopped.project == repo.id && stopped.name == visitor.name;
        !rules.stopped.iter().any(is_meant)
    }

    /// `None` if it asked for something that is not possible.
    pub(super) fn note_request(
        &self,
        visitor: &Visitor,
        repo: &RepoEntry,
        operation: Option<Operation>,
    ) -> u64 {
        let what = Use {
            visitor: visitor.clone(),
            project: Some(repo.id.clone()),
            elsewhere: None,
            tool: Some(REQUEST.name),
            refused: None,
            operation,
        };
        let ending = operation.map_or(Ending::NotPossible, |_| Ending::Waiting);
        lock(&self.outside.visits).request(what, ending, now_seconds())
    }

    pub(super) fn settle_request(&self, line: u64, ending: Ending) {
        lock(&self.outside.visits).settle(line, ending, now_seconds());
    }

    /// Before it is settled.
    pub(super) fn explain_request(&self, line: u64, why: String) {
        lock(&self.outside.visits).explain(line, why);
    }

    pub(super) fn visits_paused(&self) -> bool {
        lock(&self.outside.rules).paused
    }

    pub(super) fn note_visit(
        &self,
        visitor: &Visitor,
        repo: Option<&RepoEntry>,
        folder: &Path,
        tool: &str,
        refused: Option<&'static str>,
    ) -> Call<'_> {
        let known = TOOLS
            .iter()
            .chain([&REQUEST])
            .find(|known| known.name == tool);
        let what = Use {
            visitor: visitor.clone(),
            project: repo.map(|repo| repo.id.clone()),
            elsewhere: repo.is_none().then(|| elsewhere(folder)).flatten(),
            tool: known.map(|tool| tool.name),
            refused,
            operation: None,
        };
        let line = lock(&self.outside.visits).begin(what, now_seconds());
        Call {
            visits: &self.outside.visits,
            line: refused.is_none().then_some(line),
            failed: true,
        }
    }
}

/// `None` if it did not say. Git is not asked: only a button depends on it, and
/// adding the folder looks closely.
fn elsewhere(folder: &Path) -> Option<Elsewhere> {
    let text = folder.display().to_string();
    if text.is_empty() || text.len() > LONGEST_FOLDER {
        return None;
    }
    let in_repository = folder.is_absolute()
        && folder.is_dir()
        && folder.ancestors().any(|above| above.join(".git").exists());
    Some(Elsewhere {
        folder: text,
        in_repository,
    })
}
