//! What agents do in a project: everybody at a glance, and one of them in
//! detail. The rules are in `domain/work`, the reading in `talks/log`. Nothing
//! is saved, and nothing leaves this computer.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use owo_git_domain::board::{Agent, Step, Talk, shorten};
use owo_git_domain::follow::{Now, Seen};
use owo_git_domain::time::rfc3339;
use owo_git_domain::work::apart::{Job, Tally, Took, jobs, tally, took};
use owo_git_domain::work::bonds::Bond;
use owo_git_domain::work::presence::STILL_GOING;
use owo_git_domain::work::record::Record;
use owo_git_domain::work::scene::{Played, scene};
use owo_git_domain::work::totals::{Totals, totals};
use owo_git_domain::work::{Act, Actor, End, What};
use serde::{Deserialize, Serialize};

use super::Workspace;
use super::board::now_seconds;
use crate::error::{EngineError, Result};
use crate::git::Git;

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
    /// It is worked on now.
    pub going: bool,
    /// The step or the command that runs. `None` if nothing says so.
    pub doing: Option<String>,
    /// How a helper came out, as far as its conversation says so.
    pub end: Option<End>,
    /// Commands in the background and helpers.
    pub beside: Tally,
    pub totals: Totals,
    /// What its hook says. `None` if it is not followed right now.
    pub hook: Option<Followed>,
}

/// As much of a hook as a list needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Followed {
    /// It has asked the user, and nothing has been heard of it since.
    Asks,
    Goes,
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
    /// The latest ones, in the order of time.
    pub acts: Vec<Act>,
    /// How many there are, with those that were left out.
    pub total: usize,
}

/// What the conversations of a while did, and how many others there are.
pub(super) struct AtWork {
    pub played: Vec<Played>,
    pub older: usize,
    pub trashed: usize,
}

impl Workspace {
    pub(super) async fn lately_at_work(&self, id: &str, lately: Lately) -> Result<AtWork> {
        let since = lately.since();
        let (talks, trashed) = self.talks_at_work(id).await?;
        let known = talks.len();
        let talks: Vec<Talk> = talks
            .into_iter()
            .filter(|talk| since.as_ref().is_none_or(|since| talk.updated_at >= *since))
            .collect();
        let older = known - talks.len();
        Ok(AtWork {
            played: self.play(id, &talks).await?,
            older,
            trashed,
        })
    }

    /// Who worked in the project lately.
    pub async fn work(&self, id: &str, lately: Lately) -> Result<WorkView> {
        let found = self.lately_at_work(id, lately).await?;
        let AtWork {
            played,
            older,
            trashed,
        } = found;
        let bonds = self.bonds(id, &played).await?;
        let heard = self.followed_now(&self.project_id(id));
        tracing::info!(
            actors = played.len(),
            bonds = bonds.len(),
            older,
            "work read"
        );
        Ok(WorkView {
            actors: played.iter().map(|one| view(one, &heard)).collect(),
            bonds,
            week: this_week(&played),
            older,
            trashed,
        })
    }

    /// What one of them did, up to `limit` acts. With `since`, only what
    /// happened or ended later, and what still runs.
    pub async fn work_of(
        &self,
        id: &str,
        agent: Agent,
        actor: &str,
        since: Option<&str>,
        limit: usize,
    ) -> Result<WorkPage> {
        let id = &self.project_id(id);
        // Helpers are named after their conversation.
        let wanted = actor.split(':').next().unwrap_or(actor);
        let recent = Lately::Week.since().unwrap_or_default();
        let (talks, _) = self.talks_at_work(id).await?;
        let is_wanted = |talk: &Talk| talk.agent == agent && talk.id == wanted;
        let talks: Vec<Talk> = talks
            .into_iter()
            .filter(|talk| is_wanted(talk) || talk.updated_at >= recent)
            .collect();
        let unknown = || EngineError::new("unknown_talk", actor);
        let talk = talks
            .iter()
            .find(|talk| is_wanted(talk))
            .ok_or_else(unknown)?;
        // The others say who started it, and who is meant by a message.
        let played = self.play(id, &talks).await?;
        let mut played = played
            .into_iter()
            .find(|one| one.actor.agent == agent && one.actor.id == actor)
            .ok_or_else(unknown)?;
        let shown = view(&played, &self.followed_now(id));
        let files = changed(&played, &PathBuf::from(self.project(id)?.path));
        let mut jobs = jobs(&played.acts);
        let took = took(&jobs);
        jobs.truncate(SHOWN_JOBS);
        let is_later = |act: &Act| {
            let last = act.to.as_ref().unwrap_or(&act.from);
            since.is_none_or(|since| last.as_str() > since) || act.end == End::Running
        };
        played.acts.retain(is_later);
        let total = played.acts.len();
        let acts = played.acts.split_off(total.saturating_sub(limit));
        let own = actor == talk.id;
        let ids: Vec<&str> = shown.totals.commits.iter().map(String::as_str).collect();
        let subjects = self.git(id)?.subjects(&ids).await?;
        let commits = shown.totals.commits.iter().map(|id| NamedCommit {
            subject: subjects.get(id).cloned().unwrap_or_default(),
            id: id.clone(),
        });
        let commits = commits.collect();
        let steps = talk.requests.last().map(|ask| ask.steps.clone());
        Ok(WorkPage {
            actor: shown,
            goal: match own {
                true => shorten(talk.opening(), GOAL_CHARS),
                false => String::new(),
            },
            steps: steps.filter(|_| own).unwrap_or_default(),
            files,
            commits,
            jobs,
            took,
            acts,
            total,
        })
    }

    /// The conversations that came to something, and the number of the others.
    async fn talks_at_work(&self, id: &str) -> Result<(Vec<Talk>, usize)> {
        let mut board = self.load_board(id)?;
        let (mut talks, trash) = self.sorted_talks(id, &mut board).await?;
        // A conversation that was moved has two files. The newer one counts.
        talks.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        let mut known = BTreeSet::new();
        talks.retain(|talk| known.insert(talk.id.clone()));
        Ok((talks, trash.len()))
    }

    async fn play(&self, id: &str, talks: &[Talk]) -> Result<Vec<Played>> {
        let id = &self.project_id(id);
        let names: Vec<_> = talks
            .iter()
            .map(|talk| (talk.agent, talk.id.clone()))
            .collect();
        let found = self.boards.library.logs(&names).await?;
        let records: Vec<Record> = found
            .into_iter()
            .map(|found| {
                let own = talks.iter().find(|talk| talk.id == found.id);
                Record {
                    agent: found.agent,
                    title: own.map_or(found.title, Talk::name),
                    answers: own.map_or_else(BTreeSet::new, |talk| talk.course.answers.clone()),
                    folder: found.folder.to_string_lossy().into_owned(),
                    id: found.id,
                    helps: found.helps,
                    open: found.open,
                    log: found.log,
                }
            })
            .collect();
        let git = self.git(id)?;
        let roots = roots(&git, self.project(id)?.path.into(), &records).await?;
        let mut played = scene(&records, &roots, now_seconds());
        check_commits(&git, &mut played).await?;
        Ok(played)
    }
}

fn this_week(played: &[Played]) -> Vec<Took> {
    let since = Lately::Week.since().unwrap_or_default();
    let mut jobs = jobs(played.iter().flat_map(|one| &one.acts));
    jobs.retain(|job| job.from >= since);
    took(&jobs)
}

/// The work trees, also those that are gone.
async fn roots(git: &Git, project: PathBuf, records: &[Record]) -> Result<Vec<PathBuf>> {
    let mut roots = git.worktrees().await?;
    roots.push(project);
    let folders: BTreeSet<PathBuf> = records.iter().map(|one| (&one.folder).into()).collect();
    // A folder that still exists can be a part of a work tree.
    roots.extend(folders.into_iter().filter(|folder| !folder.exists()));
    Ok(roots)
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
        one.acts.retain_mut(|act| match &mut act.what {
            What::Committed { commit, .. } => match full.get(commit) {
                Some(id) => {
                    commit.clone_from(id);
                    true
                }
                None => false,
            },
            _ => true,
        });
    }
    Ok(())
}

/// Every file with the work tree it was changed in.
fn changed(played: &Played, project: &Path) -> Vec<ChangedPath> {
    // Git tells where a folder really is, and the project may be named by a link.
    let real = |folder: &Path| folder.canonicalize().unwrap_or_else(|_| folder.into());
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

fn view(played: &Played, heard: &[Seen]) -> ActorView {
    let actor = &played.actor;
    let going = actor.presence.is_going(&actor.active_at, now_seconds());
    let running = played.acts.iter().rev().find_map(|act| match &act.what {
        What::Ran { note, .. } if act.end == End::Running && !note.is_empty() => Some(note.clone()),
        _ => None,
    });
    ActorView {
        doing: played.step.clone().or(running).filter(|_| going),
        going,
        end: played.end,
        beside: tally(&played.acts),
        totals: totals(actor.agent, &played.acts),
        actor: actor.clone(),
        hook: heard
            .iter()
            .find(|seen| seen.who.is_at(actor.agent, &actor.id))
            .and_then(followed),
    }
}

/// At rest, the records say more. Without news for long, nobody knows.
fn followed(seen: &Seen) -> Option<Followed> {
    match seen.now {
        Now::Asks { .. } => Some(Followed::Asks),
        Now::Thinks | Now::Does { .. } => Some(Followed::Goes),
        _ => None,
    }
}
