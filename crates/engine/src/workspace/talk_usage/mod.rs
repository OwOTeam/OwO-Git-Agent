//! What was used in conversations outside of this program: in a terminal, in the
//! desktop program, in an editor (ADR-0065). The ledger does not know them, and
//! nothing here gets into the ledger, the limits or the warnings.

mod project;
mod round;
mod shelf;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use owo_git_domain::board::Agent;
use owo_git_domain::prices::PRICES_CHECKED;
use owo_git_domain::time::day_start;
use owo_git_domain::usage::Sum;
use owo_git_domain::usage::talks::{Held, Program, TalkReport, Wanted};
pub use project::{ModelTokens, MonthTokens, ProjectTokens, SpenderTokens, TalkTokens};
use serde::Serialize;
use tokio::sync::watch;

use super::lamps::owner;
use super::usage::{DAY, DayUsage, MOST_DAYS, ProjectUsage, check_offset, day};
use super::{Workspace, lock};
use crate::error::{EngineError, Result};
use crate::ledger::now;
use crate::store::Home;
use round::{Ended, Ours};
use shelf::Shelf;

/// The agents of whom something can be kept, with the names of their folders.
const AGENTS: [(Agent, &str); 2] = [(Agent::Claude, "claude"), (Agent::Codex, "codex")];

pub(super) struct TalkUsage {
    folder: PathBuf,
    /// Only of agents that were read since the start.
    shelves: Mutex<HashMap<Agent, Shelf>>,
    /// Changes when a reading has to stop.
    round: AtomicU64,
    progress: watch::Sender<Progress>,
    /// How the last reading ended. `None` if it was stopped.
    last: Mutex<Option<Ended>>,
    ours: Mutex<Ours>,
}

/// How far the reading is. In the beginning, nobody knows how many there are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Progress {
    #[serde(skip)]
    running: bool,
    /// Records that are read, and all that have something new.
    pub done: usize,
    pub all: usize,
}

/// Which days to add up.
#[derive(Debug, Clone)]
pub enum Span {
    /// So many, up to and including today.
    Days(i64),
    /// Such as `2026-12-24`.
    Day(String),
}

/// `cost` in all sums is what the same would have cost through the API. Nobody
/// has paid it.
#[derive(Debug, Clone, Serialize)]
pub struct TalkUsageView {
    /// First and last day.
    pub from: String,
    pub to: String,
    /// Whose conversations the user lets this program read. Nothing of others
    /// is in here.
    pub agents: Vec<Agent>,
    /// `None` once everything is read. Until then, the numbers grow.
    pub reading: Option<Progress>,
    /// Of whom something could not be read or written down. Their numbers are
    /// missing or wrong, until a later look succeeds.
    pub failed: Vec<Agent>,
    /// Records that could not be read, and so are not included.
    pub unread: usize,
    pub total: Sum,
    /// Only days with an answer.
    pub days: Vec<DayUsage>,
    /// Most tokens first, like the lists below.
    pub models: Vec<TalkModel>,
    /// The id is empty for folders outside of all projects.
    pub projects: Vec<ProjectUsage>,
    pub programs: Vec<TalkProgram>,
    pub prices_checked: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct TalkModel {
    pub agent: Agent,
    pub model: String,
    #[serde(flatten)]
    pub sum: Sum,
}

#[derive(Debug, Clone, Serialize)]
pub struct TalkProgram {
    pub agent: Agent,
    pub program: Program,
    #[serde(flatten)]
    pub sum: Sum,
}

impl TalkUsage {
    pub fn new(home: &Home) -> Self {
        TalkUsage {
            folder: home.data.join("talk-usage"),
            shelves: Mutex::default(),
            round: AtomicU64::default(),
            progress: watch::Sender::new(Progress::default()),
            last: Mutex::default(),
            ours: Mutex::default(),
        }
    }

    fn folder_of(&self, agent: Agent) -> PathBuf {
        let name = AGENTS.iter().find(|(one, _)| *one == agent);
        self.folder.join(name.map_or("", |(_, name)| name))
    }

    /// The project of each folder. That looks at the disk, which can take a
    /// while, so nobody else has to wait for it.
    fn owners(&self, folders: &[(PathBuf, String)]) -> HashMap<String, Option<String>> {
        let mut all = BTreeSet::new();
        for shelf in lock(&self.shelves).values() {
            all.extend(shelf.answers.folders().into_iter().map(str::to_owned));
        }
        let owners = all.into_iter().map(|folder| {
            let project = owner(folders, Path::new(&folder));
            (folder, project)
        });
        owners.collect()
    }

    /// How far the reading is, of whom something is missing, and how many
    /// records could not be read.
    fn standing(&self, agents: &[Agent]) -> (Option<Progress>, Vec<Agent>, usize) {
        // In this order: whoever ends a reading first says how.
        let progress = *self.progress.borrow();
        let ended = self.ended(agents);
        let reading = match &ended {
            _ if progress.running => Some(progress),
            // Somebody stopped it, and the next look begins again.
            None if !agents.is_empty() => Some(Progress::default()),
            _ => None,
        };
        let (failed, unread) = ended.map_or_else(Default::default, |ended| ended.trouble);
        (reading, failed.into_iter().collect(), unread)
    }

    /// The user does not want an agent to be read. What was counted goes away.
    /// Without an answer, as in new settings, it is only not shown.
    pub fn obey(&self, refused: impl Fn(Agent) -> bool) {
        for (agent, _) in AGENTS.iter().filter(|(agent, _)| refused(*agent)) {
            let folder = self.folder_of(*agent);
            let mut shelves = lock(&self.shelves);
            if !shelves.contains_key(agent) && !folder.exists() {
                continue;
            }
            // Under the lock, so that nobody writes it down again.
            self.round.fetch_add(1, Ordering::Relaxed);
            shelves.remove(agent);
            if folder.exists()
                && let Err(error) = std::fs::remove_dir_all(&folder)
            {
                tracing::warn!(%error, "usage of conversations not deleted");
            }
        }
    }
}

impl Workspace {
    /// What conversations outside of this program used. The first time, the
    /// answer comes before everything is read, and says so.
    pub async fn talk_usage(self: &Arc<Self>, span: Span, offset: i64) -> Result<TalkUsageView> {
        check_offset(offset)?;
        let (first, last) = days_of(&span, offset)?;
        let agents = self.allowed_agents();
        self.forget_refused_talks();
        if agents.is_empty() {
            return Ok(self.told(agents, Vec::new(), (first, last), offset));
        }
        self.count_talks(&agents).await;
        let folders = self.folders_of_projects().await;
        let workspace = Arc::clone(self);
        let told = move || workspace.told(agents, folders, (first, last), offset);
        let told = tokio::task::spawn_blocking(told).await;
        told.map_err(|error| EngineError::new("io_failed", error.to_string()))
    }

    pub(super) fn forget_refused_talks(&self) {
        let settings = self.settings();
        self.talk_usage.obey(|agent| {
            let answer = match agent {
                Agent::Claude => settings.read_claude,
                Agent::Codex => settings.read_codex,
            };
            answer == Some(false)
        });
    }

    /// Before the service ends. The next one goes on where this one was.
    pub fn stop_counting_talks(&self) {
        let usage = &self.talk_usage;
        let mut shelves = lock(&usage.shelves);
        usage.round.fetch_add(1, Ordering::Relaxed);
        for shelf in shelves.values_mut() {
            if let Err(error) = shelf.save() {
                tracing::warn!(%error, "places in conversations not written down");
            }
        }
    }

    fn told(
        &self,
        agents: Vec<Agent>,
        folders: Vec<(PathBuf, String)>,
        (first, last): (i64, i64),
        offset: i64,
    ) -> TalkUsageView {
        let usage = &self.talk_usage;
        let (reading, failed, unread) = usage.standing(&agents);
        let tasks = usage.tasks();
        let owners = usage.owners(&folders);
        let project = |held: &Held| {
            let now = owners.get(&held.folder).cloned().flatten();
            now.or_else(|| held.project.clone()).unwrap_or_default()
        };
        let mut report = TalkReport::default();
        for (agent, shelf) in lock(&usage.shelves).iter() {
            if !agents.contains(agent) {
                continue;
            }
            let wanted = Wanted {
                agent: *agent,
                from: first - offset * 60,
                to: last + DAY - offset * 60,
                offset,
                tasks: &tasks,
            };
            shelf.answers.tell(&wanted, project, &mut report);
        }
        let days = report.days.into_iter();
        let mut models: Vec<TalkModel> = report
            .models
            .into_iter()
            .map(|((agent, model), sum)| TalkModel { agent, model, sum })
            .collect();
        let mut programs: Vec<TalkProgram> = report
            .programs
            .into_iter()
            .map(|((agent, program), sum)| TalkProgram {
                agent,
                program,
                sum,
            })
            .collect();
        let mut projects: Vec<ProjectUsage> = report
            .projects
            .into_iter()
            .map(|(id, sum)| ProjectUsage {
                name: self.repo(&id).ok().map(|repo| repo.name),
                id,
                sum,
            })
            .collect();
        models.sort_by_key(|item| most_tokens(&item.sum));
        programs.sort_by_key(|item| most_tokens(&item.sum));
        projects.sort_by_key(|item| most_tokens(&item.sum));
        TalkUsageView {
            from: day(first),
            to: day(last),
            agents,
            reading,
            failed,
            unread,
            total: report.total,
            days: days.map(|(day, sum)| DayUsage { day, sum }).collect(),
            models,
            projects,
            programs,
            prices_checked: PRICES_CHECKED,
        }
    }
}

/// The beginnings of the first and of the last day, as if in London.
fn days_of(span: &Span, offset: i64) -> Result<(i64, i64)> {
    let wrong = |name: &str| EngineError::new("bad_request", name);
    match span {
        Span::Days(days) if (1..=MOST_DAYS).contains(days) => {
            let today = (now() + offset * 60).div_euclid(DAY) * DAY;
            Ok((today - (days - 1) * DAY, today))
        }
        Span::Days(_) => Err(wrong("days")),
        Span::Day(text) => {
            let start = day_start(text).ok_or_else(|| wrong("day"))?;
            Ok((start, start))
        }
    }
}

fn most_tokens(sum: &Sum) -> std::cmp::Reverse<(u64, u64)> {
    std::cmp::Reverse((sum.input + sum.output, sum.requests))
}
