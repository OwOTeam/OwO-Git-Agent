//! What the records of one conversation do not say by themselves: the line of
//! heavy work, tasks that wait for the user, what Git knows about merges, and
//! who gets in whose way.

use std::collections::{BTreeMap, BTreeSet};

use owo_git_domain::queue::{Run, Ticket};
use owo_git_domain::task;
use owo_git_domain::time::seconds;
use owo_git_domain::work::What;
use owo_git_domain::work::bonds::bonds;
use owo_git_domain::work::desks::events::{Event, merged};
use owo_git_domain::work::desks::merges::merges;
use owo_git_domain::work::desks::needs::{Need, Wish};
use owo_git_domain::work::desks::{Spell, watch};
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

    /// Conversations of tasks of this program that wait for a permission.
    pub(super) fn asking_conversations(&self, id: &str) -> Result<BTreeSet<String>> {
        let tasks = self.tasks(id)?.into_iter();
        let asking = tasks.filter(|task| task.state == task::State::Asking);
        let asking = asking.filter_map(|task| self.task(id, &task.id).ok()?.conversation);
        Ok(asking.collect())
    }

    /// When the commits of those who work for somebody came into a branch that
    /// none of them works on.
    pub(super) async fn merged(
        &self,
        git: &Git,
        seated: &[Seated<'_>],
        branches: &BTreeSet<String>,
        since: i64,
    ) -> Result<Vec<Event>> {
        let mut found: Vec<Event> = Vec::new();
        for lead in seated {
            let team: Vec<&Seated> = team(seated, lead.id());
            let commits = team.iter().flat_map(|one| {
                let acts = one.played.acts.iter();
                acts.filter_map(|act| match &act.what {
                    What::Committed { commit, branch } => Some((one.id(), commit, branch)),
                    _ => None,
                })
            });
            let commits: Vec<_> = commits.collect();
            if commits.is_empty() {
                continue;
            }
            let own: BTreeSet<&String> = commits
                .iter()
                .filter_map(|(_, _, on)| on.as_ref())
                .collect();
            let made: BTreeMap<String, String> = commits
                .iter()
                .map(|(whose, commit, _)| ((*commit).clone(), (*whose).to_owned()))
                .collect();
            let checkouts = git.checkouts().await?.into_iter();
            let checked_out = checkouts.filter_map(|one| one.branch);
            let mut targets: Vec<String> = Vec::new();
            for name in lead
                .played
                .actor
                .branch
                .clone()
                .into_iter()
                .chain(git.usual_branch().await)
                .chain(checked_out)
            {
                if branches.contains(&name) && !own.contains(&name) && !targets.contains(&name) {
                    targets.push(name);
                }
            }
            targets.truncate(MOST_TARGETS);
            let mut arrived: BTreeMap<(String, i64), Event> = BTreeMap::new();
            for branch in &targets {
                let (steps, parents) = git.moves(branch, since).await?;
                for event in merged(lead.id(), merges(&steps, &parents, &made)) {
                    arrived
                        .entry((event.from.clone(), event.at))
                        .or_insert(event);
                }
            }
            found.extend(arrived.into_values());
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

/// Whoever started conversations waits for them. What helpers do stands in the
/// record of the one who sent them, so nothing has to be added for them.
pub(super) fn watch_others(seated: &mut [Seated]) {
    let mut others: BTreeMap<String, Vec<Vec<Spell>>> = BTreeMap::new();
    for one in seated.iter().filter(|one| !one.is_helper()) {
        if let Some(chief) = one.chief {
            let spells = others.entry(chief.to_owned()).or_default();
            spells.push(one.spells.clone());
        }
    }
    for one in seated {
        if let Some(others) = others.get(one.id()) {
            let others: Vec<&[Spell]> = others.iter().map(Vec::as_slice).collect();
            one.spells = watch(std::mem::take(&mut one.spells), &others);
        }
    }
}

/// Those who did something since then or are still at it, and whoever they work
/// for. Helpers of helpers are only counted.
pub(super) fn chosen(seated: Vec<Seated>, since: i64) -> Vec<Seated> {
    let is_nested = |one: &Seated| one.is_helper() && one.chief.is_some_and(|id| id.contains(':'));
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
