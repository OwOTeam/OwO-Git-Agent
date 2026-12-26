//! What agents do in a project: everybody at a glance, and one of them in
//! detail. The rules are in `domain/work`, the reading in `talks/log`. Nothing
//! is saved, and nothing leaves this computer.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use owo_git_domain::board::{Agent, Step, Talk, shorten};
use owo_git_domain::time::rfc3339;
use owo_git_domain::work::apart::{Job, Tally, Took, jobs, tally, took};
use owo_git_domain::work::bonds::Bond;
use owo_git_domain::work::desks::State;
use owo_git_domain::work::desks::outcome::Outcome;
use owo_git_domain::work::presence::STILL_GOING;
use owo_git_domain::work::record::Record;
use owo_git_domain::work::scene::{Played, scene};
use owo_git_domain::work::totals::{Totals, totals};
use owo_git_domain::work::{Act, Actor, End, What};
use serde::{Deserialize, Serialize};

use super::board::now_seconds;
use super::desks::Seated;
use super::places::work_trees;
use super::trees::Look;
use super::{Followed, Workspace};
use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::true_path::real;

/// Older conversations are only counted, until somebody wants to see them.
const SHOWN_DAYS: i64 = 7;
const GOAL_CHARS: usize = 600;
/// Commands in the background that are listed. All of them are counted.
const SHOWN_JOBS: usize = 200;

/// Whose work is read. The fewer, the faster.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lately {
    /// Those that can still be at work.
    Now,
    #[default]
    Week,
    All,
}

impl Lately {
    pub(super) fn since(self) -> Option<String> {
        let seconds = match self {
            Lately::Now => STILL_GOING,
            Lately::Week => SHOWN_DAYS * 86_400,
            Lately::All => return None,
        };
        Some(rfc3339(now_seconds() - seconds))
    }
}

/// One conversation or helper, as it stands in a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ActorView {
    #[serde(flatten)]
    pub actor: Actor,
    /// Ids of the older records that it is made of.
    pub before: Vec<String>,
    /// It is worked on now.
    pub going: bool,
    /// The step or the command that runs. `None` at rest, and if nothing says so.
    pub doing: Option<String>,
    /// How a helper came out, as far as its conversation says so.
    pub end: Option<End>,
    /// Commands in the background and helpers.
    pub beside: Tally,
    pub totals: Totals,
    /// It is in the archive. In the list of those at work, nobody is.
    pub archived: bool,
    /// What its hook says. `None` if it is not followed right now.
    pub hook: Option<Followed>,
    /// How its last turn came out, the same as at its desk. `None` as long as it
    /// is at work.
    pub outcome: Option<Outcome>,
}

/// Everybody, whoever was active last first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorkView {
    pub actors: Vec<ActorView>,
    /// What two conversations have in common. Those that disturb each other
    /// come first.
    pub bonds: Vec<Bond>,
    /// How long the commands in the background took that began within a week,
    /// by category. What ran at the same time counts once, whoever ran it.
    pub week: Vec<Took>,
    /// Conversations without news for longer, which are not in the list.
    pub older: usize,
    /// Conversations in the trash. They are never in the list.
    pub trashed: usize,
    /// Those in the archive, which has a list of its own.
    pub archived: usize,
}

/// A file of the project that somebody changed with the tools for it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct ChangedPath {
    pub path: String,
    /// The work tree, if it is another one than the project that is open.
    pub elsewhere: Option<String>,
}

/// A commit of a conversation, with the first line of its message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamedCommit {
    pub id: String,
    pub subject: String,
}

/// One of them in detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorkPage {
    pub actor: ActorView,
    /// How the conversation begins. Empty for a helper.
    pub goal: String,
    /// Its task list, as it stands.
    pub steps: Vec<Step>,
    /// One that was changed in two work trees is there twice.
    pub files: Vec<ChangedPath>,
    pub commits: Vec<NamedCommit>,
    /// Commands in the background: what runs first, and then the latest.
    pub jobs: Vec<Job>,
    /// How long all of them took.
    pub took: Vec<Took>,
    /// There can be more: of some commands the record of an older version does
    /// not say whether they were in the background.
    pub jobs_unsaid: bool,
    /// The latest ones, in the order of time.
    pub acts: Vec<Arc<Act>>,
    /// How many there are, with those that were left out.
    pub total: usize,
}

impl Workspace {
    pub(super) async fn read_work(&self, id: &str, lately: Lately) -> Result<WorkView> {
        let found = self.lately_at_work(id, lately).await?;
        let bonds = self.bonds(id, found.shown()).await?;
        // Those in the archive are seated as well: whoever waits for one of them
        // is not at rest.
        let seated = self.seat(id, &found.everybody)?;
        let actors = seated.iter().take(found.shown);
        let actors: Vec<ActorView> = actors.map(|one| view(one, false)).collect();
        tracing::info!(
            actors = actors.len(),
            bonds = bonds.len(),
            older = found.older,
            "work read"
        );
        Ok(WorkView {
            actors,
            bonds,
            week: this_week(&found.everybody),
            older: found.older,
            trashed: found.trashed,
            archived: found.archived,
        })
    }

    pub(super) async fn read_work_of(
        &self,
        id: &str,
        agent: Agent,
        actor: &str,
        since: Option<&str>,
        limit: usize,
    ) -> Result<WorkPage> {
        let id = &self.project_id(id);
        // Claude Code stores helper files next to the file that contains them.
        let wanted = if agent == Agent::Claude {
            actor.split_once(':').map_or(actor, |(file, _)| file)
        } else {
            actor
        };
        let recent = Lately::Week.since();
        let mut found = self.talks_at_work(id, Look::Whole).await?;
        // The others say who started it, and who is meant by a message.
        let is_wanted = |talk: &Talk| talk.agent == agent && talk.is(wanted);
        found.keep_since(recent.as_deref(), is_wanted);
        let unknown = || EngineError::new("unknown_talk", actor);
        let records = self.whole_talks(&found).await?;
        let played = self.play(id, Look::Whole, records).await?;
        let is_it = |one: &Played| one.actor.agent == agent && one.is(actor);
        let place = played.iter().position(is_it).ok_or_else(unknown)?;
        let shown = {
            let seated = self.seat(id, &played)?;
            view(&seated[place], found.archive.holds(&played[place]))
        };
        let mut played = played.into_iter().nth(place).ok_or_else(unknown)?;
        let mut talks = found.talks.iter();
        let own = talks.find(|talk| talk.agent == agent && talk.id == played.actor.id);
        let own = own.filter(|_| played.actor.helper_parent().is_none());
        let files = changed(&played, &PathBuf::from(self.project(id)?.path));
        let mut jobs = jobs(&played.acts);
        let took = took(&jobs);
        jobs.truncate(SHOWN_JOBS);
        let is_later = |act: &Arc<Act>| {
            let last = act.to.as_ref().unwrap_or(&act.from);
            since.is_none_or(|since| last.as_str() > since) || act.end == End::Running
        };
        played.acts.retain(is_later);
        let total = played.acts.len();
        let acts = played.acts.split_off(total.saturating_sub(limit));
        let ids: Vec<&str> = shown.totals.commits.iter().map(String::as_str).collect();
        let subjects = self.git(id)?.subjects(&ids).await?;
        let commits = shown.totals.commits.iter().map(|id| NamedCommit {
            subject: subjects.get(id).cloned().unwrap_or_default(),
            id: id.clone(),
        });
        let commits = commits.collect();
        let steps = own.and_then(|talk| talk.requests.last());
        Ok(WorkPage {
            actor: shown,
            // A helper has no record of its own here, so both stay empty.
            goal: own.map_or_else(String::new, |talk| shorten(talk.opening(), GOAL_CHARS)),
            steps: steps.map(|ask| ask.steps.clone()).unwrap_or_default(),
            files,
            commits,
            jobs,
            took,
            jobs_unsaid: played.unsaid,
            acts,
            total,
        })
    }

    /// What was done in all files of these conversations.
    pub(super) async fn records(&self, talks: &[Talk]) -> Result<Vec<Record>> {
        let own = talks.iter().flat_map(|talk| {
            let files = talk.files();
            files.map(move |file| ((talk.agent, file.clone()), talk))
        });
        let own: Vec<((Agent, String), &Talk)> = own.collect();
        let names: Vec<(Agent, String)> = own.iter().map(|(name, _)| name.clone()).collect();
        let own: BTreeMap<(Agent, String), &Talk> = own.into_iter().collect();
        let found = self.boards.library.logs(&names).await?;
        let records = found
            .into_iter()
            .map(|found| {
                let own = own.get(&(found.agent, found.id.clone()));
                // Of Claude, it is known which one is a copy.
                let answers = own.filter(|talk| talk.agent == Agent::Codex);
                Record {
                    agent: found.agent,
                    title: own.map_or(found.title, |talk| talk.name()),
                    answers: answers.map_or_else(BTreeSet::new, |talk| talk.course.answers.clone()),
                    folder: found.folder.to_string_lossy().into_owned(),
                    id: found.id,
                    helps: found.helps,
                    open: found.open,
                    since: found.since,
                    log: found.log,
                    before: Vec::new(),
                    copied_until: String::new(),
                }
            })
            .collect();
        Ok(records)
    }

    /// After a brief look, there can be commits of other projects among them.
    pub(super) async fn play(
        &self,
        id: &str,
        look: Look,
        records: Vec<Record>,
    ) -> Result<Vec<Played>> {
        let id = &self.project_id(id);
        let roots = work_trees(self.folders_of(id, look).await?, &records);
        let mut played = scene(&records, &roots, now_seconds());
        drop(records);
        // Others wait for the same thread, and this was the longest step.
        tokio::task::yield_now().await;
        if look == Look::Whole {
            check_commits(&self.git(id)?, &mut played).await?;
        }
        Ok(played)
    }
}

fn this_week(played: &[Played]) -> Vec<Took> {
    let since = Lately::Week.since().unwrap_or_default();
    let mut jobs = jobs(played.iter().flat_map(|one| &one.acts));
    jobs.retain(|job| job.from >= since);
    took(&jobs)
}

/// Keeps the commits that exist in the project, with their full ids. Any text
/// can look like an answer of Git, and agents work in other projects, too.
async fn check_commits(git: &Git, played: &mut [Played]) -> Result<()> {
    let acts = played.iter().flat_map(|one| &one.acts);
    let named: BTreeSet<String> = acts
        .filter_map(|act| match &act.what {
            What::Committed { commit, .. } => Some(commit.clone()),
            _ => None,
        })
        .collect();
    let named: Vec<String> = named.into_iter().collect();
    let full = git.full_ids(&named).await?;
    for one in played {
        one.acts.retain_mut(|act| {
            let What::Committed { commit, .. } = &act.what else {
                return true;
            };
            let Some(id) = full.get(commit) else {
                return false;
            };
            // Most are named by the short id, and only those are copied.
            if id != commit
                && let What::Committed { commit, .. } = &mut Arc::make_mut(act).what
            {
                commit.clone_from(id);
            }
            true
        });
    }
    Ok(())
}

/// Every file with the work tree it was changed in.
fn changed(played: &Played, project: &Path) -> Vec<ChangedPath> {
    // Git tells where a folder really is, and the project may be named by a link.
    let here = real(project);
    let files: BTreeSet<ChangedPath> = played
        .acts
        .iter()
        .filter_map(|act| match &act.what {
            What::Edited {
                folder: Some(folder),
                path,
            } => Some(ChangedPath {
                path: path.clone(),
                elsewhere: (real(Path::new(folder)) != here).then(|| folder.clone()),
            }),
            _ => None,
        })
        .collect();
    files.into_iter().collect()
}

fn view(seated: &Seated, archived: bool) -> ActorView {
    let played = seated.played;
    let actor = &played.actor;
    let now = now_seconds();
    let going = actor.presence.is_going(&actor.active_at, now);
    let outcome = seated.outcome(now);
    let running = played.acts.iter().rev().find_map(|act| match &act.what {
        What::Ran { note, .. } if act.end == End::Running && !note.is_empty() => Some(note.clone()),
        _ => None,
    });
    // A step that is left is not one that it is at.
    let is_at_rest = outcome
        .as_ref()
        .is_some_and(|came| came.state != State::YourTurn);
    let doing = played.step.clone().or(running);
    ActorView {
        doing: doing.filter(|_| going && !is_at_rest),
        going,
        end: played.end,
        beside: tally(&played.acts),
        totals: totals(actor.agent, &played.acts, &played.endings),
        actor: actor.clone(),
        before: played.before.clone(),
        archived,
        hook: seated.followed(),
        outcome,
    }
}
