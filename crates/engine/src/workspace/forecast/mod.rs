//! What an operation of the user will do, before it happens (ADR-0025). It is
//! carried out in a copy first, by the same functions as later for real, so
//! both cannot differ. What talks to a remote is tried without sending
//! anything.

mod goal;
mod plan;
mod rules;

use std::time::Duration;

use owo_git_domain::advice::Strategy;
use owo_git_domain::rehearsal::{Moment, Rehearsal};
use serde::Serialize;

pub use goal::Target;
pub use plan::Plan;
pub use rules::{RulesAfter, RulesAhead, Told};

use super::{WikiPlace, Workspace};
use crate::error::{EngineError, Result};
use crate::git::{Git, Integration, PushMode};

/// Nobody should wait longer to hear what GitHub knows about it.
const PATIENCE: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Forecast {
    /// The state it was made from. Whoever carries it out names it, and is
    /// refused if there is another one by then.
    pub seen: String,
    /// Everything is as it should be already.
    pub nothing: bool,
    /// `None` if the user does not want to see it for this kind of operation.
    pub rehearsal: Option<Rehearsal>,
    /// Where something is sent.
    pub to: Option<Target>,
    /// `None` if this is not about a branch on GitHub.
    pub rules: Option<RulesAhead>,
}

/// What came out of it.
struct Trial {
    nothing: bool,
    rehearsal: Option<Rehearsal>,
}

impl Trial {
    fn nothing() -> Self {
        Trial {
            nothing: true,
            rehearsal: None,
        }
    }
}

impl Workspace {
    pub async fn forecast(&self, id: &str, plan: &Plan) -> Result<Forecast> {
        let (git, folder, key) = match plan {
            Plan::CommitWiki { place, .. } => self.wiki_repository(id, *place).await?,
            Plan::SyncWiki => self.wiki_repository(id, WikiPlace::Github).await?,
            _ => (self.git(id)?, String::new(), id.to_owned()),
        };
        if !git.path().is_dir() {
            let folder = git.path().display().to_string();
            return Err(EngineError::new("folder_missing", folder));
        }
        // In this order, as everywhere else.
        let _remote = match plan.meets_remote() {
            true => Some(self.remote_locks.wait(&key).await),
            false => None,
        };
        let _guard = match plan.only_asks() {
            true => None,
            false => Some(self.locks.wait(&key).await),
        };
        let look = self.settings().rehearse.wants(plan.operation(&git).await?);
        // If Git refuses, nobody has to wait for GitHub.
        let beyond = async { Ok(self.beyond(&git, plan).await) };
        let (trial, (to, rules)) = tokio::try_join!(try_out(&git, plan, &folder, look), beyond)?;
        Ok(Forecast {
            seen: git.state().await?,
            nothing: trial.nothing,
            rehearsal: trial.rehearsal,
            to,
            rules,
        })
    }

    /// Where it goes, who can see it there, and what GitHub will say to it.
    async fn beyond(&self, git: &Git, plan: &Plan) -> (Option<Target>, Option<RulesAhead>) {
        let Some(goal) = goal::goal(git, plan).await else {
            return (None, None);
        };
        // At the same time, so that nobody waits twice.
        let (public, rules) =
            tokio::join!(self.is_public(&goal), self.rules_ahead(git, plan, &goal));
        let pushes = matches!(plan, Plan::Push { .. });
        let to = Target {
            remote: goal.remote,
            url: goal.url,
            branch: goal.branch.filter(|_| pushes),
            github: goal.place.is_some(),
            public,
        };
        (Some(to), rules)
    }
}

/// Failures are those that would come for real, and nothing has happened yet.
async fn try_out(git: &Git, plan: &Plan, folder: &str, look: bool) -> Result<Trial> {
    let publishes = match plan {
        Plan::SyncWiki => true,
        Plan::CommitWiki { place, .. } => *place == WikiPlace::Github,
        _ => false,
    };
    match plan {
        Plan::Pull if !git.look_for_news().await? => return Ok(Trial::nothing()),
        Plan::Push {
            mode: PushMode::Normal,
        } => {
            let status = git.status().await?;
            if status.upstream.is_some() && !status.upstream_gone && status.ahead == 0 {
                return Ok(Trial::nothing());
            }
        }
        _ if publishes => {
            git.fetch(false).await?;
            let status = git.status().await?;
            if *plan == Plan::SyncWiki {
                if status.ahead == 0 && status.behind == 0 {
                    return Ok(Trial::nothing());
                }
                if status.behind > 0 && status.has_tracked_changes() {
                    return Err(EngineError::code("git_dirty"));
                }
            }
        }
        _ => {}
    }
    if !look {
        return Ok(Trial {
            nothing: false,
            rehearsal: None,
        });
    }
    let before = git.moment().await?;
    let commands = match plan {
        Plan::Push { mode } => vec![git.words_to_push(*mode).await?],
        Plan::PushTags { names, remote } => {
            git.words_to_push_tags(names, remote.as_deref()).await?
        }
        Plan::DeleteRemoteBranch { name } => vec![git.words_to_delete(name).await?.0],
        Plan::Prune { name } => {
            let words = ["--prune", name].map(str::to_owned);
            return fetched(git, &words, None, &before).await;
        }
        Plan::FetchTags { names, remote } => {
            let (words, input) = git.words_to_fetch_tags(names, remote.as_deref()).await?;
            return fetched(git, &words, Some(&input), &before).await;
        }
        _ => return in_copy(git, plan, folder, publishes, &before).await,
    };
    let (mut after, mut sends) = (before.clone(), false);
    for words in &commands {
        let sent;
        (after, sent) = git.try_push(words, &after).await?;
        sends |= sent;
    }
    Ok(Trial {
        nothing: !sends,
        rehearsal: Some(git.compare_moments(&before, &after).await?),
    })
}

async fn fetched(
    git: &Git,
    words: &[String],
    input: Option<&str>,
    before: &Moment,
) -> Result<Trial> {
    let after = git.try_fetch(words, input, before).await?;
    Ok(Trial {
        nothing: after == *before,
        rehearsal: Some(git.compare_moments(before, &after).await?),
    })
}

async fn in_copy(
    git: &Git,
    plan: &Plan,
    folder: &str,
    publishes: bool,
    before: &Moment,
) -> Result<Trial> {
    let unknown = |why: &str| Trial {
        nothing: false,
        rehearsal: Some(Git::still(before, Some(why))),
    };
    if !git.goes_on_quietly().await? {
        return Ok(unknown("starts_programs"));
    }
    let Some(stage) = git.stage_for_trial(before).await? else {
        return Ok(unknown("too_large"));
    };
    let here = |error: EngineError| {
        // Nobody knows the copy, so its place says nothing.
        let detail = error
            .detail
            .replace(&stage.path(), &git.path().to_string_lossy());
        EngineError::new(error.code, detail)
    };
    plan.carry_out(&stage.git, folder).await.map_err(here)?;
    let mut after = stage.git.moment().await?;
    if publishes {
        after = bring_together(git, &stage.git).await.map_err(here)?;
    }
    let rehearsal = git.outcome(stage, before, after).await?;
    let same = rehearsal.before == rehearsal.after
        && rehearsal.files.is_empty()
        && rehearsal.conflicts.is_empty();
    Ok(Trial {
        // The signature is new, although the tag stays where it is.
        nothing: same && !matches!(plan, Plan::SignTag { .. }),
        rehearsal: Some(rehearsal),
    })
}

/// What the wiki of GitHub looks like once both sides have everything. The
/// news from there are here already.
async fn bring_together(git: &Git, copy: &Git) -> Result<Moment> {
    let status = copy.status().await?;
    let Some(upstream) = &status.upstream else {
        return copy.moment().await;
    };
    if status.behind > 0 && status.ahead == 0 {
        copy.forward().await?;
        return copy.moment().await;
    }
    if status.behind > 0 {
        let result = copy.integrate(upstream, Strategy::Rebase, false).await?;
        if result == Integration::Conflicts {
            let folder = git.path().display().to_string();
            return Err(EngineError::new("wiki_conflict", folder));
        }
    }
    let mut after = copy.moment().await?;
    let name = format!("refs/remotes/{upstream}");
    if let Some(head) = after.head.clone() {
        for pointer in &mut after.pointers {
            if pointer.name == name {
                pointer.commit.clone_from(&head);
            }
        }
    }
    Ok(after)
}
