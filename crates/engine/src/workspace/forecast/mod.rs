//! What an operation of the user will do, before it happens (ADR-0025). It is
//! carried out in a copy first, by the same functions as later for real, so
//! both cannot differ. What talks to a remote is tried without sending
//! anything.

mod plan;

use std::time::Duration;

use owo_git_domain::advice::Strategy;
use owo_git_domain::rehearsal::{Moment, Rehearsal};
use owo_git_domain::signature::github_repository;
use serde::Serialize;

pub use plan::Plan;

use super::{WikiPlace, Workspace};
use crate::error::{EngineError, Result};
use crate::git::{Git, Integration, PushMode};

/// Nobody should wait longer to hear whether a repository is public.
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    pub remote: String,
    /// Without a password, if the address contains one.
    pub url: String,
    pub branch: Option<String>,
    pub github: bool,
    /// `None` if nobody knows.
    pub public: Option<bool>,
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
        let (trial, to) = tokio::join!(try_out(&git, plan, &folder, look), self.target(&git, plan));
        let trial = trial?;
        Ok(Forecast {
            seen: git.state().await?,
            nothing: trial.nothing,
            rehearsal: trial.rehearsal,
            to,
        })
    }

    async fn target(&self, git: &Git, plan: &Plan) -> Option<Target> {
        let wiki = matches!(
            plan,
            Plan::SyncWiki
                | Plan::CommitWiki {
                    place: WikiPlace::Github,
                    ..
                }
        );
        if !plan.sends_only() && !wiki {
            return None;
        }
        let status = git.status().await.ok()?;
        let upstream = status.upstream.filter(|_| !status.upstream_gone);
        let remotes = git.remotes().await.ok()?;
        let follows = remotes.iter().find(|remote| {
            let start = format!("{}/", remote.name);
            upstream.as_ref().is_some_and(|up| up.starts_with(&start))
        });
        let usual = git.default_remote().await.ok();
        let usual = remotes.iter().find(|one| Some(&one.name) == usual.as_ref());
        // Each goes where its own command sends it. Only `git push` without a
        // name asks the current branch.
        let remote = match plan {
            Plan::PushTags {
                remote: Some(name), ..
            } => remotes.iter().find(|one| one.name == *name),
            Plan::PushTags { .. } => usual,
            Plan::DeleteRemoteBranch { name } => {
                let (words, ..) = git.words_to_delete(name).await.ok()?;
                remotes.iter().find(|one| words.contains(&one.name))
            }
            _ => follows.or(usual),
        }?;
        let url = remote.push_url.as_ref().unwrap_or(&remote.url);
        let place = github_repository(url.strip_suffix(".wiki.git").unwrap_or(url));
        let public = match &place {
            Some(place) => {
                let ask = async {
                    self.github_client()
                        .await
                        .ok()?
                        .repository(place)
                        .await
                        .ok()
                };
                let answer = tokio::time::timeout(PATIENCE, ask).await.ok().flatten();
                answer.map(|repository| !repository.private)
            }
            None => None,
        };
        let branch = match (plan, &upstream) {
            (Plan::Push { .. }, Some(up)) => up.strip_prefix(&format!("{}/", remote.name)),
            (Plan::Push { .. }, None) => status.branch.as_deref(),
            _ => None,
        };
        Some(Target {
            remote: remote.name.clone(),
            url: url.clone(),
            branch: branch.map(str::to_owned),
            github: place.is_some(),
            public,
        })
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
