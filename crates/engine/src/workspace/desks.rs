//! The desks: everybody who works in the project now or did so lately, what
//! they do, what passed between them, and what the user has to do. The rules
//! are in `domain/work/desks`. This file collects what they need. Words are
//! only given for one desk that somebody opens (ADR-0055), and nothing of them
//! gets into the log.

mod around;
mod at_desks;
mod seated;
mod seen;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use owo_git_domain::board::{Agent, title};
use owo_git_domain::time::seconds;
use owo_git_domain::work::desks::events::{Event, passed, turned};
use owo_git_domain::work::desks::items::Item;
use owo_git_domain::work::desks::needs::{Need, Wish, needs};
use owo_git_domain::work::desks::{Doing, Spell};
use owo_git_domain::work::links::How;
use owo_git_domain::work::quotes::Quote;
use owo_git_domain::work::scene::Played;
use owo_git_domain::work::{End, What};
use serde::Serialize;

use around::chosen;
pub use seated::Followed;
pub(super) use seated::Seated;
pub(super) use seen::LastSeen;

use super::Workspace;
use super::board::now_seconds;
use super::trees::Look;
use super::work::NamedCommit;
use crate::error::{EngineError, Result};

/// Of what one of them said, so much is given at once.
const MOST_WORDS: usize = 200;

/// One conversation, or a helper that a conversation sent out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Desk {
    pub agent: Agent,
    pub id: String,
    /// Ids of the older records that it is made of. A conversation gets a new id
    /// when its agent goes on in a new record.
    pub before: Vec<String>,
    /// With the marks in front. Empty if a helper was sent without a name.
    pub title: String,
    /// From the marks of the title, as in `[WIP-Test]`.
    pub role: Option<String>,
    pub is_helper: bool,
    /// Whom it works for.
    pub chief: Option<String>,
    /// It leads others: it says so in its title, or has started conversations.
    pub leads: bool,
    /// So many helpers of its own that have no desk.
    pub below: usize,
    /// Of a conversation. `None` if nobody can say.
    pub model: Option<String>,
    /// Where it works, as far as its changes say so.
    pub folder: String,
    pub branch: Option<String>,
    /// When it was asked for something. What went on beside it belongs to the
    /// last of them.
    pub asked: Vec<i64>,
    pub spells: Vec<Spell>,
    pub items: Vec<Item>,
    /// Its hooks say what it does at once. Otherwise it is some seconds old.
    pub live: bool,
}

/// Times are seconds since 1970. Whoever began first comes first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DesksView {
    pub desks: Vec<Desk>,
    /// What passed between them, in the order of time.
    pub events: Vec<Event>,
    /// Whoever waits longest comes first.
    pub needs: Vec<Need>,
    /// Id of the project. News are told by it, also if a work tree is open.
    pub project: String,
    /// The user wants to follow agents in this project, so there can be news.
    pub followed: bool,
}

/// What was said at one desk. Every text is short and without secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeskPage {
    /// What it was given to do. Empty if nobody but the user asked for it.
    pub task: String,
    /// By the agent, the latest last.
    pub said: Vec<Quote>,
    /// The words of the events, by their ids.
    pub letters: BTreeMap<String, String>,
    pub commits: Vec<NamedCommit>,
    /// Of some commands the record of an older version does not say whether
    /// they were in the background.
    pub jobs_unsaid: bool,
}

impl Seated<'_> {
    /// Keep the history for replay. For today's open questions the conversation
    /// list decides whether we can still ask the user to answer.
    fn needs(&self, now: i64) -> Vec<Need> {
        let id = self.id();
        let chief = self.chief.is_some();
        let mut all = needs(id, chief, self.is_open, &self.spells, &self.items, now);
        let Some(last) = self.spells.last() else {
            return all;
        };
        let wish = match &last.doing {
            Doing::Asks { text } | Doing::Asked { text } => Wish::Question { text: text.clone() },
            Doing::ShowsPlan => Wish::Plan,
            _ => return all,
        };
        all.retain(|one| {
            one.to.is_some() || !matches!(one.wish, Wish::Question { .. } | Wish::Plan)
        });
        if self.outcome(now).is_some_and(|outcome| outcome.waits) {
            all.push(Need {
                who: id.to_owned(),
                from: last.from,
                to: None,
                wish,
            });
        }
        all
    }
}

impl Workspace {
    pub(super) async fn read_desks(&self, id: &str, since: &str) -> Result<DesksView> {
        let since = seconds(since).ok_or_else(|| EngineError::new("bad_request", "since"))?;
        // The commands of a week say how long one usually takes.
        let played = Arc::new(self.at_desks(id, Look::Whole).await?);
        self.seen.keep(id, self.allowed_agents(), &played);
        let now = now_seconds();
        let seated = chosen(self.seat(id, &played)?, since);

        let mut events: Vec<Event> = Vec::new();
        let mut wanted: Vec<Need> = Vec::new();
        for one in &seated {
            let (id, chief) = (one.id(), one.chief);
            events.extend(passed(id, &one.played.acts));
            events.extend(turned(id, chief, &one.spells));
            wanted.extend(one.needs(now));
        }
        let git = self.git(&self.project_id(id))?;
        let branches = git.branch_names().await?;
        events.extend(
            self.merged(&git, &seated, &played, &branches, since)
                .await?,
        );
        wanted.extend(self.clashes(id, &played, &seated, now).await?);

        let ids: BTreeSet<&str> = seated.iter().map(Seated::id).collect();
        let is_here = |event: &Event| {
            let to = event.to.as_deref();
            event.at >= since
                && ids.contains(&event.from[..])
                && to.is_none_or(|to| ids.contains(to))
        };
        events.retain(is_here);
        events.sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        wanted.retain(|need| need.to.is_none_or(|to| to >= since));
        wanted.sort_by(|a, b| (a.from, &a.who).cmp(&(b.from, &b.who)));
        let desks: Vec<Desk> = seated
            .iter()
            .map(|one| desk(one, &seated, &played, &branches, since))
            .collect();
        tracing::debug!(desks = desks.len(), needs = wanted.len(), "desks read");
        Ok(DesksView {
            desks,
            events,
            needs: wanted,
            followed: self.is_followed(&self.project_id(id)),
            project: self.project_id(id),
        })
    }

    pub(super) async fn read_desk(
        &self,
        id: &str,
        agent: Agent,
        actor: &str,
        since: &str,
    ) -> Result<DeskPage> {
        let from = seconds(since).ok_or_else(|| EngineError::new("bad_request", "since"))?;
        // The page has just asked for all desks. The card shows the same.
        let played = match self.seen.get(id, &self.allowed_agents()) {
            Some(played) => played,
            None => Arc::new(self.at_desks(id, Look::Whole).await?),
        };
        // The page can still know it by the id of an older record.
        let is_it = |one: &&Played| one.actor.agent == agent && one.is(actor);
        let own = played
            .iter()
            .find(is_it)
            .ok_or_else(|| EngineError::new("unknown_talk", actor))?;
        let actor = &own.actor.id[..];
        let is_new = |at: &str| seconds(at).is_some_and(|at| at >= from);

        let mut letters = BTreeMap::new();
        for one in played.iter() {
            for act in one.acts.iter().filter(|act| is_new(&act.from)) {
                let (What::Started { whom, .. } | What::Told { whom }) = &act.what else {
                    continue;
                };
                let concerns = one.actor.id == actor || whom.as_deref() == Some(actor);
                if let Some(text) = one.words.acts.get(&act.id).filter(|_| concerns) {
                    letters.insert(act.id.clone(), text.clone());
                }
            }
        }
        let said = own.words.said.iter();
        let mut said: Vec<Quote> = said
            .filter(|quote| quote.at > own.copied_until && is_new(&quote.at))
            .cloned()
            .collect();
        said.drain(..said.len().saturating_sub(MOST_WORDS));

        let commits: Vec<&str> = own
            .acts
            .iter()
            .filter_map(|act| match &act.what {
                What::Committed { commit, .. } if is_new(&act.from) => Some(&commit[..]),
                _ => None,
            })
            .collect();
        let git = self.git(&self.project_id(id))?;
        let subjects = git.subjects(&commits).await?;
        let commits = commits.iter().map(|id| NamedCommit {
            subject: subjects.get(*id).cloned().unwrap_or_default(),
            id: (*id).to_owned(),
        });
        Ok(DeskPage {
            task: match chief(own) {
                Some(_) => own.words.opening.clone(),
                None => String::new(),
            },
            said,
            letters,
            commits: commits.collect(),
            jobs_unsaid: own.unsaid,
        })
    }
}

/// Whom it works for. A copy works for nobody.
fn chief(played: &Played) -> Option<&str> {
    let parent = played.actor.parent.as_ref();
    let parent = parent.filter(|parent| parent.how != How::Copy);
    parent.map(|parent| &parent.actor[..])
}

fn desk(
    one: &Seated,
    seated: &[Seated],
    played: &[Played],
    branches: &BTreeSet<String>,
    since: i64,
) -> Desk {
    let actor = &one.played.actor;
    let read = title::read(&actor.title);
    let role = read.labels.first();
    let role = role.map(|label| label.trim_start_matches('!').to_owned());
    let is_named_lead = read.labels.iter().any(|label| {
        let label = label.trim_start_matches('!');
        label.eq_ignore_ascii_case("pm")
    });
    let started = seated
        .iter()
        .any(|other| !other.is_helper() && other.chief == Some(one.id()));
    let is_shown = |id: &str| seated.iter().any(|other| other.id() == id);
    let below = played.iter().filter(|other| {
        let id = &other.actor.id;
        other.actor.helper_parent() == Some(one.id()) && !is_shown(id)
    });
    let acts = one.played.acts.iter().rev();
    let folder = acts.clone().find_map(|act| match &act.what {
        What::Edited {
            folder: Some(folder),
            ..
        } => Some(folder.clone()),
        _ => None,
    });
    // An agent can work on another branch than the one its folder is on.
    let branch = acts.clone().find_map(|act| match &act.what {
        What::Committed {
            branch: Some(branch),
            ..
        } if branches.contains(branch) => Some(branch.clone()),
        _ => None,
    });
    let asked = one.played.acts.iter().filter_map(|act| match act.what {
        What::Asked { .. } => seconds(&act.from),
        _ => None,
    });
    let is_new = |to: Option<i64>| to.is_none_or(|to| to >= since);
    Desk {
        live: one.is_live,
        agent: actor.agent,
        id: actor.id.clone(),
        before: one.played.before.clone(),
        title: actor.title.clone(),
        role: role.filter(|_| !one.is_helper()),
        is_helper: one.is_helper(),
        chief: one.chief.filter(|chief| is_shown(chief)).map(str::to_owned),
        leads: is_named_lead || started,
        below: below.count(),
        model: actor.model.clone().filter(|_| !one.is_helper()),
        folder: folder.unwrap_or_else(|| actor.folder.clone()),
        branch: branch.or_else(|| actor.branch.clone()),
        asked: asked.collect(),
        spells: one
            .spells
            .iter()
            .filter(|spell| is_new(spell.to))
            .cloned()
            .collect(),
        items: one
            .items
            .iter()
            .filter(|item| match item.end {
                End::Unclear => item.from >= since,
                _ => is_new(item.to),
            })
            .cloned()
            .collect(),
    }
}
