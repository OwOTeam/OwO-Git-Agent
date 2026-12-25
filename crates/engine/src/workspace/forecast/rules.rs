//! What the rules of a branch on GitHub have to say about it (ADR-0048). They
//! are only told. Nothing is held back because of them.

use owo_git_domain::advice::Strategy;
use owo_git_domain::branch_rules::{
    Arrival, Candidate, Obstacle, RuleSet, before_merge, before_push,
};
use serde::Serialize;

use super::goal::{Goal, goal};
use super::{PATIENCE, Plan};
use crate::error::Result;
use crate::git::{Git, PushMode};
use crate::github::{Place, Review, RunState};
use crate::workspace::Workspace;
use crate::workspace::branch_rules::{Applied, Sight, applied};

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
    /// Name of the branch on GitHub.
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
    /// `None` if this is not about a branch on GitHub.
    pub(super) async fn rules_ahead(
        &self,
        git: &Git,
        plan: &Plan,
        goal: &Goal,
    ) -> Option<RulesAhead> {
        let (place, branch) = (goal.place.as_ref()?, goal.branch.as_ref()?);
        let arrival = async {
            if matches!(plan, Plan::DeleteRemoteBranch { .. }) {
                return Ok(Arrival {
                    branch: branch.clone(),
                    deletes: true,
                    ..Arrival::default()
                });
            }
            git.arrival(&goal.remote, branch).await
        };
        let (rules, arrival) = tokio::join!(self.rules_in_time(place, branch), arrival);
        let (told, sets) = known(rules.filter(|_| arrival.is_ok()));
        Some(RulesAhead {
            branch: branch.clone(),
            told,
            obstacles: arrival.map_or(Vec::new(), |arrival| before_push(&sets, &arrival)),
        })
    }

    /// Merging and rebasing happen here, so nothing stops them. This is about
    /// the push that comes later. `None` if the branch is not on GitHub.
    pub async fn rules_after(&self, id: &str, source: &str) -> Result<Option<RulesAfter>> {
        let git = self.git(id)?;
        let push = Plan::Push {
            mode: PushMode::Normal,
        };
        let Some(goal) = goal(&git, &push).await else {
            return Ok(None);
        };
        let (Some(place), Some(branch)) = (goal.place, goal.branch) else {
            return Ok(None);
        };
        let after = |strategy| git.arrival_after(&goal.remote, &branch, source, strategy);
        let Some(merged) = after(Strategy::Merge).await? else {
            return Ok(None);
        };
        let rebased = after(Strategy::Rebase).await?.unwrap_or_default();
        let (told, sets) = known(self.rules_in_time(&place, &branch).await);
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
            passed: passed.map(|check| check.context).collect(),
        };
        let rules = self.rules_in_time(&place, &pull.entry.base).await;
        let (told, sets) = known(rules);
        Ok(RulesAhead {
            branch: pull.entry.base,
            told,
            obstacles: before_merge(&sets, &candidate),
        })
    }

    async fn rules_in_time(&self, place: &Place, branch: &str) -> Option<Applied> {
        let ask = async {
            let github = self.github_client().await?;
            applied(&github, place, branch).await
        };
        match tokio::time::timeout(PATIENCE, ask).await {
            Ok(Ok(rules)) => Some(rules),
            // Without the plan for it, no rule is in force.
            Ok(Err(error)) if error.code == "branch_rules_plan" => Some(Applied::nothing()),
            _ => None,
        }
    }
}

fn known(rules: Option<Applied>) -> (Told, Vec<RuleSet>) {
    let Some(Applied {
        mut sets,
        older,
        manages,
    }) = rules
    else {
        return (Told::Nothing, Vec::new());
    };
    sets.extend(older.set.map(|set| match manages {
        true => set,
        // Only administrators can open the settings.
        false => RuleSet {
            page: String::new(),
            ..set
        },
    }));
    match older.sight {
        Sight::Hidden => (Told::Part, sets),
        _ => (Told::All, sets),
    }
}
