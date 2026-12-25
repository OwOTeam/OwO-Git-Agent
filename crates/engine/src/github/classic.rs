//! The older branch protection. Only read: GitHub itself offers to turn it
//! into rulesets (ADR-0046).

use owo_git_domain::branch_rules::{Account, Older, PullRequest, Rule};
use reqwest::Method;
use serde_json::{Value, json};

use super::rulesets::in_one_part;
use super::{GitHub, Place, list, number, text};
use crate::error::Result;

/// The second part is for those who are not administrators. It tells less, but
/// only what counts for the account itself.
const QUESTION: &str = "query($owner: String!, $name: String!, $ref: String!) { \
    repository(owner: $owner, name: $name) { viewerCanAdminister ref(qualifiedName: $ref) { \
    branchProtectionRule { pattern isAdminEnforced allowsForcePushes allowsDeletions \
    blocksCreations lockBranch restrictsPushes requiresApprovingReviews \
    requiredApprovingReviewCount requiresCodeOwnerReviews requireLastPushApproval \
    dismissesStaleReviews requiresStatusChecks requiresStrictStatusChecks \
    requiredStatusCheckContexts requiresCommitSignatures requiresLinearHistory \
    requiresConversationResolution requiresDeployments requiredDeploymentEnvironments \
    bypassPullRequestAllowances(first: 1) { totalCount } \
    bypassForcePushAllowances(first: 1) { totalCount } } \
    refUpdateRule { pattern allowsForcePushes allowsDeletions blocksCreations \
    requiredApprovingReviewCount requiredStatusCheckContexts requiresCodeOwnerReviews \
    requiresConversationResolution requiresLinearHistory requiresSignatures viewerCanPush } } } }";

const REFUSALS: [&str; 3] = ["github_refused", "github_not_found", "github_failed"];

/// What is known about the older protection of one branch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Protected {
    /// GitHub says that something protects the branch, also if it is a ruleset.
    pub at_all: bool,
    /// The account can change it.
    pub manages: bool,
    /// Something was kept back, so nothing found does not mean there is nothing.
    pub kept_back: bool,
    pub found: Option<Found>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The branches it is for, such as `release/*`.
    pub pattern: String,
    /// Otherwise only the part that everybody may know.
    pub whole: bool,
    pub rules: Vec<Rule>,
}

impl GitHub {
    pub async fn older_protection(&self, place: &Place, branch: &str) -> Result<Protected> {
        let variables = json!({
            "owner": place.0, "name": place.1, "ref": format!("refs/heads/{branch}"),
        });
        let (at_all, answer) = tokio::join!(
            self.is_protected(place, branch),
            self.graphql_with_gaps(QUESTION, variables)
        );
        let at_all = at_all?;
        let (data, kept_back) = match answer {
            Ok(answer) => answer,
            // The account may not ask this. Rulesets can still be shown.
            Err(error) if REFUSALS.contains(&error.code) => (Value::Null, true),
            Err(error) => return Err(error),
        };
        let repository = &data["repository"];
        let manages = repository["viewerCanAdminister"] == true;
        Ok(Protected {
            at_all,
            manages,
            kept_back,
            found: found(&repository["ref"], manages),
        })
    }

    /// A branch that does not exist is not protected.
    async fn is_protected(&self, place: &Place, branch: &str) -> Result<bool> {
        let path = format!("/branches/{}", in_one_part(branch));
        match self.read(self.at(Method::GET, place, &path)).await {
            Ok(answer) => Ok(answer["protected"] == true),
            Err(error) if error.code == "github_not_found" => Ok(false),
            Err(error) => Err(error),
        }
    }
}

fn found(branch: &Value, administrator: bool) -> Option<Found> {
    let (whole, part) = (&branch["branchProtectionRule"], &branch["refUpdateRule"]);
    let account = Account {
        administrator,
        can_push: part["viewerCanPush"].as_bool(),
    };
    let (rule, older) = if whole.is_object() {
        (whole, whole_rule(whole))
    } else if part.is_object() {
        (part, part_of_rule(part))
    } else {
        return None;
    };
    Some(Found {
        pattern: text(&rule["pattern"]),
        whole: whole.is_object(),
        rules: older.rules(account),
    })
}

fn whole_rule(rule: &Value) -> Older {
    let on = |name: &str| rule[name] == true;
    let any = |name: &str| number(&rule[name]["totalCount"]) > 0;
    let words = |wanted: &str, name: &str| match on(wanted) {
        true => list(&rule[name], text),
        false => Vec::new(),
    };
    Older {
        allows_force_pushes: on("allowsForcePushes"),
        allows_deletions: on("allowsDeletions"),
        blocks_creations: on("blocksCreations"),
        locked: on("lockBranch"),
        restricts_pushes: on("restrictsPushes"),
        linear_history: on("requiresLinearHistory"),
        signatures: on("requiresCommitSignatures"),
        conversations: on("requiresConversationResolution"),
        pull_request: on("requiresApprovingReviews").then(|| PullRequest {
            approvals: number(&rule["requiredApprovingReviewCount"]),
            code_owners: on("requiresCodeOwnerReviews"),
            last_push: on("requireLastPushApproval"),
            again: on("dismissesStaleReviews"),
            more: false,
        }),
        checks: words("requiresStatusChecks", "requiredStatusCheckContexts"),
        up_to_date: on("requiresStrictStatusChecks"),
        deployments: words("requiresDeployments", "requiredDeploymentEnvironments"),
        binds_administrators: on("isAdminEnforced"),
        some_without_pull_request: any("bypassPullRequestAllowances"),
        some_with_force: any("bypassForcePushAllowances"),
    }
}

/// Only holds what counts for the account, so there are no exceptions left.
fn part_of_rule(rule: &Value) -> Older {
    let on = |name: &str| rule[name] == true;
    let approvals = rule["requiredApprovingReviewCount"].as_u64();
    Older {
        allows_force_pushes: on("allowsForcePushes"),
        allows_deletions: on("allowsDeletions"),
        blocks_creations: on("blocksCreations"),
        restricts_pushes: rule["viewerCanPush"] == false,
        linear_history: on("requiresLinearHistory"),
        signatures: on("requiresSignatures"),
        conversations: on("requiresConversationResolution"),
        pull_request: approvals.map(|approvals| PullRequest {
            approvals,
            code_owners: on("requiresCodeOwnerReviews"),
            ..PullRequest::default()
        }),
        checks: list(&rule["requiredStatusCheckContexts"], text),
        binds_administrators: true,
        ..Older::default()
    }
}
