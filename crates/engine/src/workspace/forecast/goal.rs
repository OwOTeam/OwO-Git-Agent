//! Where a plan sends something.

use owo_git_domain::signature::github_repository;
use serde::Serialize;

use super::{PATIENCE, Plan};
use crate::git::Git;
use crate::github::Place;
use crate::workspace::{WikiPlace, Workspace};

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

/// The same as far as it is known without asking anybody.
pub(super) struct Goal {
    pub remote: String,
    pub url: String,
    /// On GitHub, also if it is only the wiki there.
    pub place: Option<Place>,
    /// The branch of the project that changes there.
    pub branch: Option<String>,
}

pub(super) async fn goal(git: &Git, plan: &Plan) -> Option<Goal> {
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
    let remotes = git.remotes().await.ok()?;
    let (name, branch) = match plan {
        Plan::DeleteRemoteBranch { name } => {
            let (words, branch, _) = git.words_to_delete(name).await.ok()?;
            (words.get(1)?.clone(), Some(branch))
        }
        Plan::PushTags { remote, .. } => (git.chosen_remote(remote.as_deref()).await.ok()?, None),
        _ => {
            let status = git.status().await.ok()?;
            let upstream = status.upstream.filter(|_| !status.upstream_gone);
            let follows = remotes.iter().find_map(|remote| {
                let there = upstream.as_ref()?.strip_prefix(&remote.name)?;
                Some((remote.name.clone(), there.strip_prefix('/')?.to_owned()))
            });
            let (name, there) = match follows {
                Some((name, there)) => (name, Some(there)),
                None => (git.default_remote().await.ok()?, status.branch),
            };
            let pushes = matches!(plan, Plan::Push { .. });
            (name, there.filter(|_| pushes))
        }
    };
    let remote = remotes.iter().find(|remote| remote.name == name)?;
    let url = remote.push_url.as_ref().unwrap_or(&remote.url);
    Some(Goal {
        place: github_repository(url.strip_suffix(".wiki.git").unwrap_or(url)),
        remote: name,
        url: url.clone(),
        branch,
    })
}

impl Workspace {
    pub(super) async fn is_public(&self, goal: &Goal) -> Option<bool> {
        let place = goal.place.as_ref()?;
        let ask = async {
            let github = self.github_client().await.ok()?;
            github.repository(place).await.ok()
        };
        let answer = tokio::time::timeout(PATIENCE, ask).await.ok().flatten();
        answer.map(|repository| !repository.private)
    }
}
