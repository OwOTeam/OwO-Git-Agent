//! What the rules of a branch on GitHub have to say about it (ADR-0048). They
//! are only told. Nothing is held back because of them.

use owo_git_domain::address::github_repository;
use owo_git_domain::advice::Strategy;
use owo_git_domain::branch_rules::{
    Arrival, Candidate, Obstacle, RuleSet, before_merge, before_push,
};
use owo_git_domain::pushed::Sent;
use serde::Serialize;
use tokio::task::JoinSet;
use tokio::time::Instant;

use super::PATIENCE;
use super::goal::Goal;
use crate::error::Result;
use crate::git::Git;
use crate::github::{Place, Review, RunState};
use crate::workspace::Workspace;
use crate::workspace::branch_rules::{Applied, Sight, applied};

/// Several branches can go at once. The rules of further ones are not asked for.
const MOST_BRANCHES: usize = 10;
const NO_PLAN: &str = "branch_rules_plan";

/// How much GitHub told about the rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Told {
    All,
    /// There are more that this account does not get to know.
    Part,
    /// It did not answer in time, or not to this account.
    Nothing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RulesAhead {
    /// Name of the branch on GitHub. Empty if this is about tags.
    pub branch: String,
    pub told: Told,
    pub obstacles: Vec<Obstacle>,
}

/// What a later push meets, depending on how something is brought in now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RulesAfter {
    pub branch: String,
    pub told: Told,
    /// Also for a fast-forward.
    pub merge: Vec<Obstacle>,
    pub rebase: Vec<Obstacle>,
}

impl Workspace {
    /// Empty if this is not about branches or tags on GitHub.
    pub(super) async fn rules_ahead(
        &self,
        git: &Git,
        goal: &Goal,
        until: Instant,
    ) -> Vec<RulesAhead> {
        let Some(place) = goal.place.as_ref().filter(|_| !goal.is_wiki()) else {
            return Vec::new();
        };
        let named = |sent| Some((sent, Sent::branch(sent)?.to_owned()));
        let sent: Vec<(&Sent, String)> = goal.sent.iter().filter_map(named).collect();
        let names: Vec<String> = sent.iter().map(|(_, name)| name.clone()).collect();
        let (rules, for_tags) = tokio::join!(
            self.rules_in_time(place, &names, until),
            self.rules_for_tags(place, goal, until)
        );
        let mut found = Vec::new();
        for ((sent, branch), rules) in sent.into_iter().zip(rules) {
            let arrival = git.arrival(&goal.remote, sent).await;
            let (told, sets) = known(rules.filter(|_| arrival.is_ok()));
            found.push(RulesAhead {
                branch,
                told,
                obstacles: arrival.map_or(Vec::new(), |arrival| before_push(&sets, &arrival)),
            });
        }
        found.extend(for_tags);
        found
    }

    /// Only whether there are some: GitHub does not say which tags they are for.
    async fn rules_for_tags(
        &self,
        place: &Place,
        goal: &Goal,
        until: Instant,
    ) -> Option<RulesAhead> {
        goal.sent.iter().find(|sent| sent.is_tag())?;
        let ask = async { self.github_client().await?.tag_sets(place).await };
        let answer = tokio::time::timeout_at(until, ask).await;
        let (told, sets) = match answer {
            Ok(Ok(sets)) => (Told::All, sets),
            Ok(Err(error)) if error.code == NO_PLAN => (Told::All, Vec::new()),
            _ => (Told::Nothing, Vec::new()),
        };
        Some(RulesAhead {
            branch: String::new(),
            told,
            obstacles: before_push(&sets, &Arrival::default()),
        })
    }

    /// Merging and rebasing happen here, so nothing stops them. This is about
    /// the push that comes later. `None` if that does not go to GitHub.
    pub async fn rules_after(&self, id: &str, source: &str) -> Result<Option<RulesAfter>> {
        let git = self.git(id)?;
        let Ok((remote, branch)) = git.push_goal().await else {
            return Ok(None);
        };
        let address = git.push_address(&remote).await.unwrap_or_default();
        let Some(place) = github_repository(&address) else {
            return Ok(None);
        };
        let until = Instant::now() + PATIENCE;
        let names = [branch.clone()];
        let rules = self.rules_in_time(&place, &names, until).await;
        let rules = rules.into_iter().next().flatten();
        let there = rules.as_ref().is_some_and(|rules| rules.there);
        let after = |strategy| git.arrival_after(&remote, &branch, there, source, strategy);
        let merged = after(Strategy::Merge).await?;
        let rebased = after(Strategy::Rebase).await?;
        let (told, sets) = known(rules);
        Ok(Some(RulesAfter {
            told,
            merge: before_push(&sets, &merged),
            rebase: before_push(&sets, &rebased),
            branch,
        }))
    }

    /// Why GitHub does not merge a pull request, as far as rules can say it.
    pub async fn rules_of_pull(&self, id: &str, number: u64) -> Result<RulesAhead> {
        let (github, place) = self.on_github(id).await?;
        let pull = github.pull(&place, number).await?;
        let through = [RunState::Passed, RunState::Skipped];
        let passed = pull.check_list.into_iter();
        let passed = passed.filter(|check| through.contains(&check.state));
        let candidate = Candidate {
            approved: pull.entry.review == Some(Review::Approved),
            approvals: pull.approvals,
            changes: pull.entry.review == Some(Review::ChangesRequested),
            passed: passed.map(|check| check.context).collect(),
        };
        let names = [pull.entry.base.clone()];
        let until = Instant::now() + PATIENCE;
        let rules = self.rules_in_time(&place, &names, until).await;
        let (told, sets) = known(rules.into_iter().next().flatten());
        Ok(RulesAhead {
            branch: pull.entry.base,
            told,
            obstacles: before_merge(&sets, &candidate),
        })
    }

    /// For each name, in the same order. `None` for what was not answered.
    async fn rules_in_time(
        &self,
        place: &Place,
        names: &[String],
        until: Instant,
    ) -> Vec<Option<Applied>> {
        let mut found: Vec<Option<Applied>> = names.iter().map(|_| None).collect();
        let Ok(Ok(github)) = tokio::time::timeout_at(until, self.github_client()).await else {
            return found;
        };
        let mut asking = JoinSet::new();
        for (at, name) in names.iter().take(MOST_BRANCHES).enumerate() {
            let (github, place, name) = (github.clone(), place.clone(), name.clone());
            asking.spawn(async move {
                let ask = applied(&github, &place, &name);
                (at, tokio::time::timeout_at(until, ask).await)
            });
        }
        while let Some(done) = asking.join_next().await {
            match done {
                Ok((at, Ok(Ok(rules)))) => found[at] = Some(rules),
                // Without the plan for it, no rule is in force.
                Ok((at, Ok(Err(error)))) if error.code == NO_PLAN => {
                    found[at] = Some(Applied::nothing());
                }
                _ => {}
            }
        }
        found
    }
}

fn known(rules: Option<Applied>) -> (Told, Vec<RuleSet>) {
    let Some(Applied {
        mut sets,
        older,
        manages,
        unsure,
        ..
    }) = rules
    else {
        return (Told::Nothing, Vec::new());
    };
    sets.extend(older.set.map(|set| match manages {
        true => set,
        // Only administrators can open the settings.
        false => RuleSet {
            id: None,
            page: String::new(),
            ..set
        },
    }));
    match older.sight {
        Sight::Hidden | Sight::Part => (Told::Part, sets),
        Sight::None if unsure => (Told::Part, sets),
        Sight::None | Sight::All => (Told::All, sets),
    }
}
