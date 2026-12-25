//! Agents the user started elsewhere, while they use the tools of this
//! program: who is here, what they did, and a switch to stop them.
//!
//! The switch is not one of the settings. A window that still shows old ones
//! saves all of them at once, and would let the agents in again.

use std::path::PathBuf;
use std::sync::Mutex;

use owo_git_domain::model::RepoEntry;
use owo_git_domain::time::rfc3339;
use owo_git_domain::visits::{Use, Visitor, Visits};
use serde::{Deserialize, Serialize};

use super::board::now_seconds;
use super::tools::TOOLS;
use super::{Workspace, lock};
use crate::error::Result;
use crate::store::{Home, read_json, write_json};

pub(super) struct Outside {
    file: PathBuf,
    rules: Mutex<Rules>,
    visits: Mutex<Visits>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Rules {
    /// Every use of a tool is refused.
    paused: bool,
    /// Says in the window that somebody is here. The list is always there.
    shown: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            paused: false,
            shown: true,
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
    /// The latest first.
    pub visits: Vec<VisitView>,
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
        let rules = *lock(&self.outside.rules);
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
            count: visit.count,
            failed: visit.failed,
            now: visit.is_now(now),
            first: rfc3339(visit.first),
            last: rfc3339(visit.last),
        });
        VisitsView {
            paused: rules.paused,
            shown: rules.shown,
            visits: visits.collect(),
        }
    }

    pub fn change_visits(&self, change: VisitsChange) -> Result<VisitsView> {
        {
            let mut rules = lock(&self.outside.rules);
            let new = Rules {
                paused: change.paused.unwrap_or(rules.paused),
                shown: change.shown.unwrap_or(rules.shown),
            };
            // Saved first: a pause that is gone after a restart is none.
            write_json(&self.outside.file, &new)?;
            *rules = new;
        }
        Ok(self.visits())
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
        let known = TOOLS.iter().find(|known| known.name == tool);
        let what = Use {
            visitor: visitor.clone(),
            project: repo.map(|repo| repo.id.clone()),
            tool: known.map(|tool| tool.name),
            refused,
        };
        let line = lock(&self.outside.visits).begin(what, now_seconds());
        Call {
            visits: &self.outside.visits,
            line: refused.is_none().then_some(line),
            failed: true,
        }
    }
}
