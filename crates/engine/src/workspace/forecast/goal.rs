//! Where a plan sends something.

use owo_git_domain::pushed::{Destination, Sent};
use owo_git_domain::signature::github_repository;
use serde::Serialize;
use tokio::time::Instant;

use super::{Plan, RulesAhead};
use crate::git::Git;
use crate::github::Place;
use crate::workspace::{WikiPlace, Workspace};

const WIKI: &str = ".wiki.git";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    pub remote: String,
    /// Without a password, if the address contains one.
    pub url: String,
    /// Branches of the project that get something new there.
    pub branches: Vec<String>,
    pub github: bool,
    /// `None` if nobody knows.
    pub public: Option<bool>,
    /// For each branch on GitHub, what its rules say to it.
    pub rules: Vec<RulesAhead>,
}

/// The same before GitHub is asked about it.
pub(super) struct Goal {
    pub remote: String,
    pub url: String,
    /// On GitHub, also if it is only the wiki there.
    pub place: Option<Place>,
    pub sent: Vec<Sent>,
}

impl Goal {
    pub fn of(remote: &str, destination: Destination) -> Self {
        let Destination { url, refs } = destination;
        Goal {
            remote: remote.to_owned(),
            place: github_repository(url.strip_suffix(WIKI).unwrap_or(&url)),
            sent: refs.into_iter().filter(Sent::changes).collect(),
            url,
        }
    }

    /// A wiki has no rules.
    pub fn is_wiki(&self) -> bool {
        self.url.ends_with(WIKI)
    }

    /// Those that get something new, and not those that disappear.
    pub fn branches(&self) -> Vec<String> {
        let stays = self.sent.iter().filter(|sent| !sent.from.is_empty());
        stays.filter_map(Sent::branch).map(str::to_owned).collect()
    }
}

/// `git` is the repository of the wiki.
pub(super) async fn wiki_goal(git: &Git, plan: &Plan) -> Option<Goal> {
    let goes_to_github = matches!(
        plan,
        Plan::SyncWiki
            | Plan::CommitWiki {
                place: WikiPlace::Github,
                ..
            }
    );
    if !goes_to_github {
        return None;
    }
    let name = git.default_remote().await.ok()?;
    let remotes = git.remotes().await.ok()?;
    let remote = remotes.into_iter().find(|remote| remote.name == name)?;
    let destination = Destination {
        url: remote.push_url.unwrap_or(remote.url),
        refs: Vec::new(),
    };
    Some(Goal::of(&name, destination))
}

impl Workspace {
    pub(super) async fn is_public(&self, goal: &Goal, until: Instant) -> Option<bool> {
        let place = goal.place.as_ref()?;
        let ask = async {
            let github = self.github_client().await.ok()?;
            github.repository(place).await.ok()
        };
        let answer = tokio::time::timeout_at(until, ask).await.ok().flatten();
        answer.map(|repository| !repository.private)
    }
}
