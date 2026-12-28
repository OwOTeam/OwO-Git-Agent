//! What one project has used from its beginning: its conversations outside of
//! this program and what the ledger has, tasks included. No answer is in both
//! (ADR-0073).

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use owo_git_domain::board::{Agent, shorten};
use owo_git_domain::prices::PRICES_CHECKED;
use owo_git_domain::time::rfc3339;
use owo_git_domain::usage::earlier::{Earlier, earlier};
use owo_git_domain::usage::project::{Amount, Spender, TalkSum, Whole};
use owo_git_domain::usage::talks::{Held, Own};
use owo_git_domain::work::whole::Files;
use owo_git_domain::zone::Zone;
use serde::Serialize;

use super::super::at_work::TalksAtWork;
use super::super::trees::Look;
use super::super::{Workspace, lock};
use super::Progress;
use super::shelf::FAR;
use crate::error::{EngineError, Result};
use crate::ledger::now;

/// Conversations that are listed.
const MOST_TALKS: usize = 10;
const TITLE_CHARS: usize = 120;

/// Everything here was found, so it is the least that was used. What may be
/// missing is never in a sum: it stands in `earlier`, `failed` and `unread`, and
/// in the agents that are not in `agents`.
#[derive(Debug, Clone, Serialize)]
pub struct ProjectTokens {
    /// Whose conversations the user lets this program read.
    pub agents: Vec<Agent>,
    /// `None` once everything is read. Until then, the numbers grow.
    pub reading: Option<Progress>,
    /// Of whom something could not be read or written down.
    pub failed: Vec<Agent>,
    /// Records that could not be read, and so are not included.
    pub unread: usize,
    /// The day of the first request that was found. `None` without any.
    pub since: Option<String>,
    pub total: Amount,
    /// The latest first. Only months with a request.
    pub months: Vec<MonthTokens>,
    /// Most tokens first, like the lists below.
    pub models: Vec<ModelTokens>,
    pub spenders: Vec<SpenderTokens>,
    /// Those that used most. Also tasks, as far as they have a record.
    pub talks: Vec<TalkTokens>,
    /// Days before the first record. `None` if there are none, and as long as
    /// not everything is read.
    pub earlier: Option<Earlier>,
    pub prices_checked: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonthTokens {
    /// Such as `2026-12`.
    pub month: String,
    #[serde(flatten)]
    pub amount: Amount,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelTokens {
    pub by: Spender,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    pub model: String,
    #[serde(flatten)]
    pub amount: Amount,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpenderTokens {
    pub by: Spender,
    #[serde(flatten)]
    pub amount: Amount,
}

#[derive(Debug, Clone, Serialize)]
pub struct TalkTokens {
    pub agent: Agent,
    /// The id of its newest file.
    pub talk: String,
    /// `None` if it is not among the conversations of the project, mostly since
    /// its record is gone.
    pub title: Option<String>,
    /// It is in the list of conversations or in the archive.
    pub open: bool,
    /// It is a task of this program.
    pub task: bool,
    /// Its last answer.
    pub at: String,
    #[serde(flatten)]
    pub amount: Amount,
}

/// What the conversations of a project are called.
#[derive(Default)]
struct Names {
    files: Files,
    /// The conversation that a file in the trash belongs to.
    trashed: HashMap<String, String>,
    /// The title, and whether it can be opened.
    titles: HashMap<(Agent, String), (String, bool)>,
}

impl Names {
    fn of(found: TalksAtWork) -> Self {
        let named = |title: &str, opening: &str| {
            let title = if title.is_empty() { opening } else { title };
            shorten(title, TITLE_CHARS)
        };
        let mut names = Names {
            files: found.files,
            ..Names::default()
        };
        for item in found.trash {
            let title = named(&item.title, &item.opening);
            // Its answers are all in the one that took its place.
            let talk = item.newer.unwrap_or_else(|| item.talk.clone());
            for file in item.files {
                names.trashed.insert(file.talk, talk.clone());
            }
            names.trashed.insert(item.talk, talk.clone());
            names.titles.insert((item.agent, talk), (title, false));
        }
        for talk in found.talks {
            let title = named(&talk.title, talk.opening());
            names.titles.insert((talk.agent, talk.id), (title, true));
        }
        names
    }

    fn talk_of(&self, file: &str) -> String {
        let file = self.trashed.get(file).map_or(file, String::as_str);
        self.files.talk_of(file).to_owned()
    }
}

/// What is known of a project before anything is added up.
struct Asked {
    project: String,
    agents: Vec<Agent>,
    /// Folders of all projects.
    folders: Vec<(PathBuf, String)>,
    names: Names,
    /// When the user committed something.
    commits: Arc<Vec<i64>>,
    zone: Zone,
}

impl Workspace {
    /// How many tokens a project has used. The first time, the answer comes
    /// before everything is read, and says so. `zone` is the clock of the user.
    pub async fn project_tokens(self: &Arc<Self>, id: &str, zone: Zone) -> Result<ProjectTokens> {
        let project = self.project(id)?.id;
        let agents = self.allowed_agents();
        self.forget_refused_talks();
        let mut names = Names::default();
        if !agents.is_empty() {
            self.count_talks(&agents).await;
            // Without the names, the numbers are still right.
            match self.talks_at_work(&project, Look::Brief).await {
                Ok(found) => names = Names::of(found),
                Err(error) => tracing::warn!(code = error.code, "conversations not named"),
            }
        }
        let commits = self.own_commits(&project).await;
        let commits = commits.unwrap_or_else(|error| {
            tracing::warn!(code = error.code, "days with commits not known");
            Arc::default()
        });
        let asked = Asked {
            folders: self.folders_of_projects().await,
            project,
            agents,
            names,
            commits,
            zone,
        };
        let workspace = Arc::clone(self);
        let told = tokio::task::spawn_blocking(move || workspace.tokens_of(asked)).await;
        told.map_err(|error| EngineError::broken("io_failed", &error))?
    }

    fn tokens_of(&self, asked: Asked) -> Result<ProjectTokens> {
        let Asked { names, zone, .. } = &asked;
        let usage = &self.talk_usage;
        let (reading, failed, unread) = usage.standing(&asked.agents);
        let mut whole = Whole::new(zone.clone());
        let tasks = usage.tasks();
        let owners = usage.owners(&asked.folders);
        let is_own = |held: &Held| {
            let now = owners.get(&held.folder).cloned().flatten();
            now.or_else(|| held.project.clone()).as_ref() == Some(&asked.project)
        };
        for (agent, shelf) in lock(&usage.shelves).iter() {
            if !asked.agents.contains(agent) {
                continue;
            }
            let own = Own {
                agent: *agent,
                tasks: &tasks,
                is_own: &is_own,
                talk_of: &|file| names.talk_of(file),
            };
            shelf.answers.count_in(&own, &mut whole);
        }
        self.add_ledger(&asked.project, &mut whole)?;

        let today = zone.day(now());
        let is_complete = reading.is_none() && failed.is_empty();
        let first = whole.recorded.as_deref().filter(|_| is_complete);
        let committed = asked.commits.iter().map(|at| zone.day(*at));
        let committed: BTreeSet<String> = committed.collect();
        let earlier = first.and_then(|first| earlier(&committed, &whole.days, first, &today));

        let months = whole.months.into_iter().rev();
        let models = whole.models.into_iter();
        let mut models: Vec<ModelTokens> = models
            .map(|((by, provider, model), amount)| ModelTokens {
                by,
                provider,
                model,
                amount,
            })
            .collect();
        models.sort_by_key(|item| most_tokens(&item.amount));
        let spenders = whole.spenders.into_iter();
        let mut spenders: Vec<SpenderTokens> = spenders
            .map(|(by, amount)| SpenderTokens { by, amount })
            .collect();
        spenders.sort_by_key(|item| most_tokens(&item.amount));
        let mut talks: Vec<((Agent, String), TalkSum)> = whole.talks.into_iter().collect();
        talks.sort_by_key(|(_, sum)| most_tokens(&sum.amount));
        talks.truncate(MOST_TALKS);
        Ok(ProjectTokens {
            reading,
            failed,
            unread,
            since: whole.days.into_keys().next(),
            total: whole.total,
            months: months
                .map(|(month, amount)| MonthTokens { month, amount })
                .collect(),
            models,
            spenders,
            talks: talks
                .into_iter()
                .map(|(talk, sum)| told(talk, &sum, names))
                .collect(),
            earlier,
            agents: asked.agents,
            prices_checked: PRICES_CHECKED,
        })
    }

    /// Tasks and requests of this program, also those from further folders of
    /// the project and those of tasks that are gone.
    fn add_ledger(&self, project: &str, whole: &mut Whole) -> Result<()> {
        let mut own: HashMap<String, bool> = HashMap::new();
        for record in self.ledger.records(0, FAR)? {
            let known = own.get(&record.project).copied();
            let is_own = known.unwrap_or_else(|| {
                let is_own = self.project_id(&record.project) == project;
                own.insert(record.project.clone(), is_own);
                is_own
            });
            if is_own {
                let later = |provider: &str, model: &str| self.ledger.own_price(provider, model);
                whole.add_record(&record, later);
            }
        }
        Ok(())
    }
}

fn told(talk: (Agent, String), sum: &TalkSum, names: &Names) -> TalkTokens {
    let name = names.titles.get(&talk);
    let (agent, talk) = talk;
    TalkTokens {
        agent,
        talk,
        title: name.map(|(title, _)| title.clone()),
        open: name.is_some_and(|(_, open)| *open),
        task: sum.task,
        at: rfc3339(sum.last),
        amount: sum.amount,
    }
}

fn most_tokens(amount: &Amount) -> std::cmp::Reverse<(u64, u64)> {
    std::cmp::Reverse((amount.all(), amount.requests))
}
