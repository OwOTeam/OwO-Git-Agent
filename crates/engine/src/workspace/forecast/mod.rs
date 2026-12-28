//! What an operation of the user will do, before it happens (ADR-0025). It is
//! carried out in a copy first, by the same functions as later for real, so
//! both cannot differ. What talks to a remote is tried without sending
//! anything.

mod goal;
mod plan;
mod rules;

use std::sync::Arc;
use std::time::Duration;

use owo_git_domain::advice::Strategy;
use owo_git_domain::pushed::{Destination, Sent, tips};
use owo_git_domain::rehearsal::{Moment, Rehearsal};
use owo_git_domain::transfer::{Kind, Step};
use serde::Serialize;
use tokio::time::Instant;

use goal::Goal;
pub use goal::Target;
pub use plan::Plan;
pub use rules::{RulesAfter, RulesAhead, Told};

use super::{WikiPlace, Workspace};
use crate::error::{EngineError, Result};
use crate::git::{Git, Integration, Pending, PushMode};
use crate::transfer::Transfer;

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
    /// Where something is sent. A remote can have several addresses.
    pub to: Vec<Target>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending: Option<Pending>,
}

/// What came out of it.
struct Trial {
    nothing: bool,
    rehearsal: Option<Rehearsal>,
    sends: Option<Sends>,
}

/// What Git would send, as Git itself says. Nobody else can tell: it depends on
/// `push.default`, `remote.pushDefault` and more, and on what is there already.
struct Sends {
    remote: String,
    to: Vec<Destination>,
}

impl Trial {
    fn nothing() -> Self {
        Trial {
            nothing: true,
            rehearsal: None,
            sends: None,
        }
    }
}

impl Workspace {
    pub async fn forecast(&self, id: &str, plan: &Plan) -> Result<Forecast> {
        let kind = match plan {
            Plan::Pull => Kind::Pull,
            Plan::Push { .. } => Kind::Push,
            Plan::PushTags { .. } => Kind::Tag,
            _ => return self.look_ahead(id, plan, None).await,
        };
        let underway = self.transfers.begin(id, kind, true);
        let result = self.look_ahead(id, plan, Some(underway.handle())).await;
        underway.finish(result)
    }

    async fn look_ahead(
        &self,
        id: &str,
        plan: &Plan,
        transfer: Option<&Arc<Transfer>>,
    ) -> Result<Forecast> {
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
        let turn = async {
            let remote = match plan.meets_remote() {
                true => Some(self.lock_remote(&key).await),
                false => None,
            };
            let guard = match plan.only_asks() {
                true => None,
                false => Some(self.lock_changes(&key).await),
            };
            Ok((remote, guard))
        };
        let (_guards, git) = match transfer {
            Some(transfer) => {
                let guards = transfer.unless_stopped(turn).await?;
                (guards, git.reporting_to(transfer))
            }
            None => (turn.await?, git),
        };
        // A pull fetches first and is tried out afterwards.
        if !matches!(plan, Plan::Pull) {
            git.tell(Step::Rehearsing);
        }
        let look = self.settings().rehearse.wants(plan.operation(&git).await?);
        let mut pending = None;
        if let Plan::Step { step, decision, .. } = plan {
            pending = git.check_step(*step, decision.as_ref()).await?;
            if pending.is_some() && decision.is_none() {
                return Ok(Forecast {
                    seen: git.state().await?,
                    nothing: false,
                    rehearsal: None,
                    to: Vec::new(),
                    pending,
                });
            }
        }
        let trial = try_out(&git, plan, &folder, look).await?;
        if let Plan::Restore { backup } = plan
            && trial.rehearsal.as_ref().is_none_or(|r| r.unknown.is_some())
        {
            git.check_restore(backup).await?;
        }
        let to = match trial.nothing {
            true => Vec::new(),
            false => self.beyond(&git, plan, trial.sends).await,
        };
        Ok(Forecast {
            seen: git.state().await?,
            pending,
            nothing: trial.nothing,
            rehearsal: trial.rehearsal,
            to,
        })
    }

    /// Where it goes, who can see it there, and what GitHub will say to it.
    async fn beyond(&self, git: &Git, plan: &Plan, sends: Option<Sends>) -> Vec<Target> {
        let goals: Vec<Goal> = match sends {
            Some(Sends { remote, to }) => to
                .into_iter()
                .map(|there| Goal::of(&remote, there))
                .collect(),
            None => goal::wiki_goal(git, plan).await.into_iter().collect(),
        };
        // For all of them together. One is the usual number.
        let until = Instant::now() + PATIENCE;
        let mut found = Vec::new();
        for goal in goals {
            let (public, rules) = tokio::join!(
                self.is_public(&goal, until),
                self.rules_ahead(git, &goal, until)
            );
            found.push(Target {
                branches: goal.branches(),
                github: goal.place.is_some(),
                remote: goal.remote,
                url: goal.url,
                public,
                rules,
            });
        }
        found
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
    git.tell(Step::Rehearsing);
    match plan {
        Plan::Push { mode } => {
            let words = git.words_to_push(*mode).await?;
            let (remote, _) = git.push_goal().await?;
            return try_sending(git, remote, &[words], look).await;
        }
        Plan::PushTags { names, remote } => {
            let remote = git.chosen_remote(remote.as_deref()).await?;
            let commands = git.words_to_push_tags(names, Some(&remote)).await?;
            return try_sending(git, remote, &commands, look).await;
        }
        Plan::DeleteRemoteBranch { name } => {
            let (words, _, _) = git.words_to_delete(name).await?;
            let remote = words.get(1).cloned().unwrap_or_default();
            return try_sending(git, remote, &[words], look).await;
        }
        _ => {}
    }
    if !look {
        return Ok(Trial {
            nothing: false,
            rehearsal: None,
            sends: None,
        });
    }
    let before = git.moment().await?;
    match plan {
        Plan::Prune { name } => {
            let words = ["--prune", name].map(str::to_owned);
            fetched(git, &words, None, &before).await
        }
        Plan::FetchTags { names, remote } => {
            let (words, input) = git.words_to_fetch_tags(names, remote.as_deref()).await?;
            fetched(git, &words, Some(&input), &before).await
        }
        _ => in_copy(git, plan, folder, publishes, &before).await,
    }
}

/// Also without a preview, because the question says where it goes, and what
/// is missing there.
async fn try_sending(
    git: &Git,
    remote: String,
    commands: &[Vec<String>],
    look: bool,
) -> Result<Trial> {
    let mut to: Vec<Destination> = Vec::new();
    for words in commands {
        for there in git.try_push(words).await? {
            match to.iter_mut().find(|known| known.url == there.url) {
                Some(known) => known.refs.extend(there.refs),
                None => to.push(there),
            }
        }
    }
    git.tell(Step::Rehearsing);
    let unpushed = git.unpushed_submodules(&tips(&to)).await?;
    let rehearsal = if look {
        let before = git.moment().await?;
        let after = git.after_push(&before, Some(&remote), &to).await;
        let seen = git.compare_moments(&before, &after).await?;
        Some(Rehearsal { unpushed, ..seen })
    } else if unpushed.is_empty() {
        None
    } else {
        // This is no picture of what happens, but a reason not to do it.
        let still = Git::still(&git.moment().await?, None);
        Some(Rehearsal { unpushed, ..still })
    };
    Ok(Trial {
        nothing: !to.iter().flat_map(|there| &there.refs).any(Sent::changes),
        rehearsal,
        sends: Some(Sends { remote, to }),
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
        sends: None,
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
        sends: None,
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
    if let Plan::Restore { backup } = plan {
        git.copy_backup(backup, &stage.git).await?;
    }
    plan.carry_out(&stage.git, folder).await.map_err(here)?;
    let mut after = stage.git.moment().await?;
    if publishes {
        after = bring_together(git, &stage.git).await.map_err(here)?;
    }
    let rehearsal = git.outcome(stage, before, after).await?;
    let same = rehearsal.before == rehearsal.after
        && rehearsal.files.is_empty()
        && rehearsal.submodules.is_empty()
        && rehearsal.conflicts.is_empty();
    Ok(Trial {
        // The signature is new, although the tag stays where it is.
        nothing: same && !matches!(plan, Plan::SignTag { .. }),
        rehearsal: Some(rehearsal),
        sends: None,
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
