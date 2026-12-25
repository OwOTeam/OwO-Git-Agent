//! What GitHub demands of a branch, in words of this program. GitHub has two
//! ways to protect a branch: rulesets, and the older branch protection. Both
//! apply at the same time, so both are told with the same words (ADR-0046).

mod ahead;
#[cfg(test)]
mod ahead_tests;
mod name_pattern;
mod older;
mod overlap;
mod wish;

use serde::Serialize;

pub use ahead::{Arrival, Candidate, Obstacle, Verdict, before_merge, before_push};
pub use name_pattern::fits;
pub use older::{Account, Older};
pub use overlap::repeated;
pub use wish::{MOST_APPROVALS, Surroundings, Warning, Wish, can_change, warnings};

/// One thing that is demanded or forbidden.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Demand {
    NoForcePush,
    NoDeletion,
    NoCreation,
    /// Nobody may push, except for those with an exception.
    NoUpdate,
    /// There is a list of those who may push.
    ChosenPeople,
    /// Can only be read.
    Locked,
    NoMergeCommits,
    Signatures,
    PullRequest(PullRequest),
    /// What one pull request still lacks of that. Never part of a ruleset.
    Reviews(Reviews),
    /// Everything that was discussed has to be settled.
    Conversations,
    /// Ways to merge that are allowed: `merge`, `squash`, `rebase`.
    MergeWays {
        ways: Vec<String>,
    },
    Checks {
        names: Vec<String>,
        /// The branch must have everything from the target first.
        up_to_date: bool,
        /// Not looked at when a branch is new.
        not_for_new: bool,
    },
    Deployments {
        places: Vec<String>,
    },
    MergeQueue,
    Workflows {
        files: Vec<String>,
    },
    /// Results of tools that look for weak spots in the code.
    Scans {
        tools: Vec<String>,
    },
    Quality,
    Coverage,
    Licenses,
    /// Only asks for a review. It does not stop anything.
    CopilotReview,
    Pattern {
        of: PatternOf,
        how: Match,
        text: String,
        /// It must not match.
        not: bool,
    },
    Paths {
        list: Vec<String>,
    },
    PathLength {
        most: u64,
    },
    Extensions {
        list: Vec<String>,
    },
    FileSize {
        /// In megabytes.
        most: u64,
    },
    /// There are rules for tags. What they say is not looked at.
    ForTags,
    /// Something this program has no words for. Never left out, since it can
    /// stop a push as well.
    Unknown {
        name: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PullRequest {
    /// People who have to agree. With 0, the pull request alone is enough.
    pub approvals: u64,
    /// Also those who are responsible for the files.
    pub code_owners: bool,
    /// Somebody else than the last person who pushed.
    pub last_push: bool,
    /// New commits make an approval void.
    pub again: bool,
    /// There are further options. The page on GitHub has them.
    pub more: bool,
}

/// What has to happen before a pull request counts as approved.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Reviews {
    /// Somebody wants changes, and has not agreed since.
    pub changes: bool,
    /// How many more people have to agree.
    pub approvals: u64,
    /// Those who are responsible for the files have to agree.
    pub code_owners: bool,
    /// Somebody else than the last person who pushed has to agree.
    pub last_push: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PatternOf {
    Message,
    Author,
    Committer,
    Branch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Match {
    StartsWith,
    EndsWith,
    Contains,
    /// A regular expression.
    Regex,
}

/// Whether the signed-in account may do it anyway.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Exception {
    Never,
    /// Only by merging a pull request, not by pushing.
    PullRequests,
    Always,
    /// GitHub did not tell.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rule {
    #[serde(flatten)]
    pub demand: Demand,
    pub exception: Exception,
}

/// Where rules come from, and so who can change them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Repository,
    Organization,
    Enterprise,
    /// The older protection of the repository.
    Older,
}

/// Rules that were set up together: a ruleset, or the older protection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuleSet {
    /// Its number on GitHub. The older protection has none.
    pub id: Option<u64>,
    pub origin: Origin,
    /// The organization or enterprise. Empty for the repository itself.
    pub owner: String,
    /// For the older protection, the pattern of the branches it is for.
    pub name: String,
    pub page: String,
    pub rules: Vec<Rule>,
}
