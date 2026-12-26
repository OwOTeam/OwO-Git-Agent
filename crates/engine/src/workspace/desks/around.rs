//! What the records of one conversation do not say by themselves: the line of
//! heavy work, tasks that wait for the user, what Git knows about merges, and
//! who gets in whose way.

use std::collections::{BTreeMap, BTreeSet};

use owo_git_domain::board::Agent;
use owo_git_domain::queue::{Run, Ticket};
use owo_git_domain::task;
use owo_git_domain::time::seconds;
use owo_git_domain::work::What;
use owo_git_domain::work::bonds::bonds;
use owo_git_domain::work::desks::events::{Event, merged};
use owo_git_domain::work::desks::merges::{Made, Span, Target, merges};
use owo_git_domain::work::desks::needs::{Need, Wish};
use owo_git_domain::work::desks::{OwnTask, Spell, watch};
use owo_git_domain::work::scene::Played;
use owo_git_domain::work::times::rows;

use super::super::bonds::reaches;
use super::super::{Lately, Workspace};
use super::Seated;
use crate::error::Result;
use crate::git::Git;

/// Work is merged into few branches. Each of them costs a look at Git.
const MOST_TARGETS: usize = 4;

impl Workspace {
    /// Who waits in the line, and what ran within a week. Without them, the
    /// desks only cannot say that something waits.
    pub(super) fn line_of_work(&self, now: i64) -> (Vec<Ticket>, Vec<Run>) {
        let since = Lately::Week.since().as_deref().and_then(seconds);
        let tickets = self.queue.look().map(|(queue, _)| queue.tickets);
        let runs = self.queue.runs_since(since.unwrap_or(now));
        for error in [tickets.as_ref().err(), runs.as_ref().err()]
            .into_iter()
            .flatten()
        {
            tracing::warn!(%error, "the desks cannot read the line");
        }
        (tickets.unwrap_or_default(), runs.unwrap_or_default())
    }

    /// Conversations of tasks of this program that are at work.
    pub(super) fn conversations_of_tasks(&self, id: &str) -> Result<BTreeMap<String, OwnTask>> {
        let tasks = self.tasks(id)?.into_iter();
        let active = tasks.filter(|task| task.state.is_active());
        let conversations = active.filter_map(|task| {
            let state = match task.state {
                task::State::Asking => OwnTask::Waits,
                _ => OwnTask::Works,
            };
            Some((self.task(id, &task.id).ok()?.conversation?, state))
        });
        Ok(conversations.collect())
    }

    /// When the commits of those who work for somebody came into a branch that
    /// work is merged into. Whoever leads, but works for somebody else, is a
    /// part of that team.
    pub(super) async fn merged(
        &self,
        git: &Git,
        seated: &[Seated<'_>],
        played: &[Played],
        branches: &BTreeSet<String>,
        since: i64,
    ) -> Result<Vec<Event>> {
        let ids: BTreeSet<&str> = seated.iter().map(Seated::id).collect();
        let mut found: Vec<Event> = Vec::new();
        for lead in seated {
            if lead.chief.is_some_and(|chief| ids.contains(chief)) {
                continue;
            }
            let made: BTreeMap<String, Made> = team(seated, lead.id())
                .iter()
                .flat_map(|one| commits(one.played))
                .map(|(whose, commit, on)| {
                    let (whose, on) = (whose.to_owned(), on.clone());
                    (commit.clone(), Made { whose, on })
                })
                .collect();
            if made.is_empty() {
                continue;
            }
            let commits: Vec<&str> = made.keys().map(String::as_str).collect();
            let mut targets = targets(git, lead.played, played, branches).await?;
            targets.truncate(MOST_TARGETS);
            for target in &mut targets {
                (target.steps, target.parents) = git.moves(&target.branch, since).await?;
                let first = target.steps.last();
                let first = first.filter(|step| seconds(&step.date) < Some(since));
                // A branch on which others work has commits that were not
                // handed in anywhere.
                if let Some(first) = first.filter(|_| target.others.is_empty()) {
                    target.before = git.holds(&first.commit, &commits).await?;
                }
            }
            let merges = merges(&targets, &made, &ran(lead.played));
            found.extend(merged(lead.id(), merges));
        }
        Ok(found)
    }

    /// Two that change the same. If both work for the same one, it is told
    /// there first.
    pub(super) async fn clashes(
        &self,
        id: &str,
        played: &[Played],
        seated: &[Seated<'_>],
        now: i64,
    ) -> Result<Vec<Need>> {
        let reaches = reaches(played, &self.load_board(id)?);
        let going: Vec<[String; 2]> = bonds(&reaches, None)
            .into_iter()
            .filter(|bond| bond.clash)
            .map(|bond| bond.between.map(|party| party.id))
            .collect();
        let chief = |id: &str| {
            let one = seated.iter().find(|one| one.id() == id)?;
            Some(one.chief)
        };
        let mut found = Vec::new();
        for row in rows(&reaches, now) {
            let who = &row.who.id;
            let Some(own) = chief(who) else { continue };
            // Each pair is there twice.
            for clash in row.clashes.iter().filter(|clash| clash.with.id > *who) {
                let with = &clash.with.id;
                let Some(other) = chief(with) else { continue };
                if own.is_some() && own == other {
                    continue;
                }
                let goes_on = going
                    .iter()
                    .any(|pair| pair.contains(who) && pair.contains(with));
                let count = clash.times.len();
                for (at, span) in clash.times.iter().enumerate() {
                    let (Some(from), Some(to)) = (seconds(&span.from), seconds(&span.to)) else {
                        continue;
                    };
                    let wish = Wish::Clash { with: with.clone() };
                    found.push(Need {
                        who: who.clone(),
                        from,
                        to: (!goes_on || at + 1 < count).then_some(to),
                        wish,
                    });
                }
            }
        }
        Ok(found)
    }
}

/// Where work can be merged to: the branches of the one who leads, the usual
/// one, and what else is checked out, first of all where nobody else works.
async fn targets(
    git: &Git,
    lead: &Played,
    played: &[Played],
    branches: &BTreeSet<String>,
) -> Result<Vec<Target>> {
    let checkouts = git.checkouts().await?.into_iter();
    let mut names: Vec<String> = lead.actor.branch.clone().into_iter().collect();
    names.extend(commits(lead).filter_map(|(_, _, on)| on.clone()));
    names.extend(git.usual_branch().await);
    let own = names.len();
    names.extend(checkouts.filter_map(|one| one.branch));
    let mut targets: Vec<Target> = Vec::new();
    for (at, branch) in names.into_iter().enumerate() {
        if !branches.contains(&branch) || targets.iter().any(|known| known.branch == branch) {
            continue;
        }
        let works_there = |one: &&Played| {
            one.actor.id != lead.actor.id
                && commits(one).any(|(_, _, on)| on.as_ref() == Some(&branch))
        };
        let others = played.iter().filter(|_| at >= own).filter(works_there);
        targets.push(Target {
            others: others.flat_map(ran).collect(),
            branch,
            ..Target::default()
        });
    }
    // The order stays otherwise.
    targets.sort_by_key(|target| !target.others.is_empty());
    Ok(targets)
}

/// Whose they are, the commits, and the branches they were made on.
fn commits(played: &Played) -> impl Iterator<Item = (&str, &String, &Option<String>)> {
    played.acts.iter().filter_map(|act| match &act.what {
        What::Committed { commit, branch } => Some((&played.actor.id[..], commit, branch)),
        _ => None,
    })
}

/// When it waited for a command.
fn ran(played: &Played) -> Vec<Span> {
    let acts = played.acts.iter().filter_map(|act| match &act.what {
        What::Ran {
            background: false, ..
        } => Some((seconds(&act.from)?, act.to.as_deref().and_then(seconds)?)),
        _ => None,
    });
    acts.collect()
}

/// Everybody who works for somebody, directly or through others.
fn team<'a, 'b>(seated: &'a [Seated<'b>], lead: &str) -> Vec<&'a Seated<'b>> {
    let mut known: BTreeSet<&str> = [lead].into();
    let mut team = Vec::new();
    loop {
        let before = team.len();
        for one in seated {
            let is_under = one.chief.is_some_and(|chief| known.contains(chief));
            if is_under && !known.contains(one.id()) {
                team.push(one);
            }
        }
        known.extend(team[before..].iter().map(|one| one.id()));
        if team.len() == before {
            return team;
        }
    }
}

/// Whoever started conversations waits for them, and for whoever those wait for
/// in turn. What helpers do stands in the record of the one who sent them, so
/// only those are added that were called again later.
pub(super) fn watch_others(seated: &mut [Seated]) {
    let chiefs: BTreeMap<String, String> = seated
        .iter()
        .filter_map(|one| Some((one.id().to_owned(), one.chief?.to_owned())))
        .collect();
    let depth = |id: &str| {
        let above = std::iter::successors(chiefs.get(id), |chief| chiefs.get(&chief[..]));
        // Two that started each other would never end.
        above.take(chiefs.len()).count()
    };
    let mut order: Vec<usize> = (0..seated.len()).collect();
    // From below, so that what is above sees what became of it.
    order.sort_by_key(|at| std::cmp::Reverse(depth(seated[*at].id())));
    for at in order {
        let id = seated[at].id();
        let counts = |one: &&Seated| !one.is_helper() || one.played.end.is_none() && one.is_going();
        let others = seated.iter().filter(|one| one.chief == Some(id));
        let others: Vec<Vec<Spell>> = others
            .filter(counts)
            .map(|one| one.spells.clone())
            .collect();
        if !others.is_empty() {
            let others: Vec<&[Spell]> = others.iter().map(Vec::as_slice).collect();
            seated[at].spells = watch(std::mem::take(&mut seated[at].spells), &others);
        }
    }
}

/// Those who did something since then or are still at it, and whoever they work
/// for. Helpers of helpers are only counted.
pub(super) fn chosen(seated: Vec<Seated>, since: i64) -> Vec<Seated> {
    let helpers: BTreeSet<(Agent, &str)> = seated
        .iter()
        .filter(|one| one.is_helper())
        .map(|one| (one.played.actor.agent, one.id()))
        .collect();
    let is_nested = |one: &Seated| {
        one.is_helper()
            && one
                .chief
                .is_some_and(|id| helpers.contains(&(one.played.actor.agent, id)))
    };
    let is_new = |one: &Seated| {
        let active = seconds(&one.played.actor.active_at);
        active.is_some_and(|at| at >= since) || one.is_going()
    };
    let kept = seated.iter().filter(|one| !is_nested(one) && is_new(one));
    let mut kept: BTreeSet<String> = kept
        .flat_map(|one| [Some(one.id()), one.chief])
        .flatten()
        .map(str::to_owned)
        .collect();
    let mut seated: Vec<Seated> = seated
        .into_iter()
        .filter(|one| !one.spells.is_empty() && kept.remove(one.id()))
        .collect();
    seated.sort_by(|a, b| {
        let began = |one: &Seated| one.played.actor.began_at.clone();
        (began(a), a.id()).cmp(&(began(b), b.id()))
    });
    seated
}
