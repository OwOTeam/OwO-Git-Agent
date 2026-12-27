//! Agents the user started elsewhere, while they use the tools of this
//! program: who is here, what they did, and a switch to stop them.
//!
//! The switch is not one of the settings. A window that still shows old ones
//! saves all of them at once, and would let the agents in again.

use std::path::PathBuf;
use std::sync::Mutex;

use owo_git_domain::git_command::Operation;
use owo_git_domain::model::RepoEntry;
use owo_git_domain::requests::Ending;
use owo_git_domain::time::rfc3339;
use owo_git_domain::visits::{Use, Visitor, Visits};
use serde::{Deserialize, Serialize};

use super::board::now_seconds;
use super::requests::REQUEST;
use super::tools::TOOLS;
use super::{Workspace, lock};
use crate::error::Result;
use crate::store::{Home, read_json, write_json};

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
