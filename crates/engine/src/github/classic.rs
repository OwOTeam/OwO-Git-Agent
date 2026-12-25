//! The older branch protection. Only read: GitHub itself offers to turn it
//! into rulesets (ADR-0046).

use owo_git_domain::branch_rules::{Account, Older, PullRequest, Rule, fits};
use reqwest::Method;
use serde_json::{Value, json};

use super::rulesets::in_one_part;
use super::{GitHub, Place, list, number, text};
use crate::error::Result;

/// All that an administrator can read about one rule.
const WHOLE: &str = "pattern isAdminEnforced allowsForcePushes allowsDeletions \
    blocksCreations lockBranch restrictsPushes requiresApprovingReviews \
    requiredApprovingReviewCount requiresCodeOwnerReviews requireLastPushApproval \
    dismissesStaleReviews requiresStatusChecks requiresStrictStatusChecks \
    requiredStatusCheckContexts requiresCommitSignatures requiresLinearHistory \
    requiresConversationResolution requiresDeployments requiredDeploymentEnvironments \
    bypassPullRequestAllowances(first: 1) { totalCount } \
    bypassForcePushAllowances(first: 1) { totalCount }";

/// The second part is for those who are not administrators. It tells less.
const PART: &str = "pattern allowsForcePushes allowsDeletions blocksCreations \
    requiredApprovingReviewCount requiredStatusCheckContexts requiresCodeOwnerReviews \
    requiresConversationResolution requiresLinearHistory requiresSignatures viewerCanPush";

const REFUSALS: [&str; 3] = ["github_refused", "github_not_found", "github_failed"];

/// What is known about the older protection of one branch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Protected {
    /// The branch exists on GitHub.
    pub there: bool,
    /// GitHub says that something protects the branch, also if it is a ruleset.
    pub at_all: bool,
    /// The account can change it.
    pub manages: bool,
    /// Something was kept back, so nothing found does not mean there is nothing.
    pub kept_back: bool,
    /// The branch is new, and a rule could already be waiting for its name.
    pub unsure: bool,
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
        let question = format!(
            "query($owner: String!, $name: String!, $ref: String!) {{ \
             repository(owner: $owner, name: $name) {{ viewerCanAdminister \
             ref(qualifiedName: $ref) {{ branchProtectionRule {{ {WHOLE} }} \
             refUpdateRule {{ {PART} }} }} }} }}"
        );
        let variables = json!({
            "owner": place.0, "name": place.1, "ref": format!("refs/heads/{branch}"),
        });
        let (state, answer) = tokio::join!(
            self.branch_state(place, branch),
            self.graphql_with_gaps(&question, variables)
        );
        let state = state?;
        let (data, kept_back) = allowed(answer)?;
        let repository = &data["repository"];
        let mut protected = Protected {
            there: state.is_some(),
            at_all: state == Some(true),
            manages: repository["viewerCanAdminister"] == true,
            kept_back,
            unsure: false,
            found: None,
        };
        if protected.there {
            protected.found = found(&repository["ref"], protected.manages);
        } else {
            (protected.found, protected.unsure) = self.waiting_for(place, branch).await?;
        }
        Ok(protected)
    }

    /// Whether the branch is protected. `None` if it does not exist.
    async fn branch_state(&self, place: &Place, branch: &str) -> Result<Option<bool>> {
        let path = format!("/branches/{}", in_one_part(branch));
        match self.read(self.at(Method::GET, place, &path)).await {
            Ok(answer) => Ok(Some(answer["protected"] == true)),
            Err(error) if error.code == "github_not_found" => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// A rule for `release/*` also counts for a branch that is not there yet,
    /// but then GitHub does not say which one it is. Also whether there could
    /// be one that this account does not get to see.
    async fn waiting_for(&self, place: &Place, branch: &str) -> Result<(Option<Found>, bool)> {
        let question = format!(
            "query($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ \
             viewerCanAdminister branchProtectionRules(first: 100) {{ totalCount \
             nodes {{ databaseId {WHOLE} }} }} }} }}"
        );
        let variables = json!({ "owner": place.0, "name": place.1 });
        let (data, kept_back) = allowed(self.graphql_with_gaps(&question, variables).await)?;
        let repository = &data["repository"];
        let administrator = repository["viewerCanAdminister"] == true;
        let all = &repository["branchProtectionRules"];
        let rules = all["nodes"].as_array().map_or(&[][..], Vec::as_slice);
        let pattern = |rule: &&Value| text(&rule["pattern"]);
        // The name itself comes first, then the oldest rule. Only one counts.
        let fitting = rules.iter().filter(|rule| fits(&pattern(rule), branch));
        let first =
            fitting.min_by_key(|rule| (pattern(rule) != branch, number(&rule["databaseId"])));
        let complete = number(&all["totalCount"]) == rules.len() as u64;
        let unsure = kept_back || !administrator || !complete;
        let account = Account {
            administrator,
            can_push: None,
        };
        let found = first.map(|rule| Found {
            pattern: text(&rule["pattern"]),
            whole: true,
            rules: whole_rule(rule).rules(account),
        });
        Ok((found, unsure))
    }
}

/// The account may not ask everything. Then rulesets can still be shown.
fn allowed(answer: Result<(Value, bool)>) -> Result<(Value, bool)> {
    match answer {
        Err(error) if REFUSALS.contains(&error.code) => Ok((Value::Null, true)),
        other => other,
    }
}

fn found(branch: &Value, administrator: bool) -> Option<Found> {
    let (whole, part) = (&branch["branchProtectionRule"], &branch["refUpdateRule"]);
    let (rule, older) = if whole.is_object() {
        (whole, whole_rule(whole))
    } else if part.is_object() {
        (part, part_of_rule(part))
    } else {
        return None;
    };
    let account = Account {
        // The part does not say whether it binds administrators.
        administrator: administrator && whole.is_object(),
        can_push: part["viewerCanPush"].as_bool(),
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

/// It is said to be what counts for the account. Whether exceptions are left out
/// of it is not written down.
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
        ..Older::default()
    }
}
