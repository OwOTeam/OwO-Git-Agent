//! Rulesets: what applies to a branch now, and what is set up but asleep.

use owo_git_domain::branch_rules::{Demand, Exception, Match, Origin, PatternOf, PullRequest};
use reqwest::Method;
use serde::Serialize;
use serde_json::Value;
use tokio::task::JoinSet;

use super::{GitHub, Place, in_path, list, maybe, number, text};
use crate::error::{EngineError, Result};

/// The most that GitHub gives at once, and pages after which it is enough.
const AT_ONCE: usize = 100;
const MOST_PAGES: u32 = 10;
/// Options of a pull request that have words in this program.
const KNOWN_OPTIONS: [&str; 7] = [
    // Only about pull requests that Copilot opens on its own. GitHub switches
    // it on by itself, so every rule would seem to have something special.
    "require_extra_approval_for_unattributed_changes",
    "allowed_merge_methods",
    "dismiss_stale_reviews_on_push",
    "require_code_owner_review",
    "require_last_push_approval",
    "required_approving_review_count",
    "required_review_thread_resolution",
];

/// A ruleset that applies to a branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveSet {
    pub id: u64,
    pub origin: Origin,
    /// The organization or enterprise. Empty for the repository itself.
    pub owner: String,
    pub name: String,
    /// The page on GitHub, if it names one.
    pub page: Option<String>,
    pub exception: Exception,
    pub demands: Vec<Demand>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rest {
    /// Switched off.
    Off,
    /// Only counts what it would have stopped.
    Trial,
}

/// A ruleset that stops nothing at the moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RestingSet {
    pub id: u64,
    pub name: String,
    pub rest: Rest,
    pub origin: Origin,
    pub owner: String,
    pub page: String,
}

impl GitHub {
    /// Works for everybody who can read the repository, also for a branch that
    /// does not exist yet.
    pub async fn active_sets(&self, place: &Place, branch: &str) -> Result<Vec<ActiveSet>> {
        let path = format!("/rules/branches/{}?", in_one_part(branch));
        let (rules, _) = self.every(place, &path).await?;
        let mut sets: Vec<ActiveSet> = Vec::new();
        for rule in &rules {
            let id = number(&rule["ruleset_id"]);
            let at = sets.iter().position(|set| set.id == id);
            let at = at.unwrap_or_else(|| {
                let (origin, owner) = origin(&rule["ruleset_source_type"], &rule["ruleset_source"]);
                sets.push(ActiveSet {
                    id,
                    origin,
                    owner,
                    // Until its own page is read.
                    name: format!("#{id}"),
                    page: None,
                    exception: Exception::Unknown,
                    demands: Vec::new(),
                });
                sets.len() - 1
            });
            sets[at].demands.extend(demands(rule));
        }
        self.describe(place, &mut sets).await;
        Ok(sets)
    }

    /// Adds the name, and whether the account is an exception. A ruleset that
    /// cannot be read keeps its number.
    async fn describe(&self, place: &Place, sets: &mut [ActiveSet]) {
        let mut waiting = JoinSet::new();
        for (at, set) in sets.iter().enumerate() {
            let (github, place, id) = (self.clone(), place.clone(), set.id);
            waiting.spawn(async move {
                let request = github.at(Method::GET, &place, &format!("/rulesets/{id}"));
                (at, github.read(request).await)
            });
        }
        while let Some(done) = waiting.join_next().await {
            let Ok((at, Ok(answer))) = done else {
                continue;
            };
            let set = &mut sets[at];
            if let Some(name) = maybe(&answer["name"]) {
                set.name = name;
            }
            set.page = page(&answer);
            set.exception = match answer["current_user_can_bypass"].as_str() {
                Some("never") => Exception::Never,
                Some("pull_requests_only") => Exception::PullRequests,
                Some("always" | "exempt") => Exception::Always,
                _ => Exception::Unknown,
            };
        }
    }

    /// Rulesets for branches that are switched off or on trial. Which branches
    /// they are for is not in the list.
    pub async fn resting_sets(&self, place: &Place) -> Result<Vec<RestingSet>> {
        let (sets, _) = self.every(place, "/rulesets?targets=branch&").await?;
        let read = |set: &Value| {
            let rest = match set["enforcement"].as_str() {
                Some("disabled") => Rest::Off,
                Some("evaluate") => Rest::Trial,
                _ => return None,
            };
            let (origin, owner) = origin(&set["source_type"], &set["source"]);
            let fallback = format!(
                "https://github.com/{}/{}/rules/{}",
                place.0,
                place.1,
                number(&set["id"])
            );
            Some(RestingSet {
                id: number(&set["id"]),
                name: text(&set["name"]),
                rest,
                origin,
                owner,
                page: page(set).unwrap_or(fallback),
            })
        };
        let branches = sets.iter().filter(|set| {
            // Older answers do not say what a ruleset is for.
            set["target"]
                .as_str()
                .is_none_or(|target| target == "branch")
        });
        Ok(branches.filter_map(read).collect())
    }

    /// One question for all branches. Counts both kinds of protection. Also
    /// whether there are further ones.
    pub async fn protected_branches(&self, place: &Place) -> Result<(Vec<String>, bool)> {
        let (found, more) = self.every(place, "/branches?protected=true&").await?;
        let names = found.iter().map(|branch| text(&branch["name"]));
        Ok((names.collect(), more))
    }

    /// `path` ends where the page can be added. Also whether there is more.
    pub(super) async fn every(&self, place: &Place, path: &str) -> Result<(Vec<Value>, bool)> {
        let mut found = Vec::new();
        for page in 1..=MOST_PAGES {
            let path = format!("{path}per_page={AT_ONCE}&page={page}");
            let answer = self.read(self.at(Method::GET, place, &path)).await;
            let Value::Array(items) = answer.map_err(plan_missing)? else {
                return Err(EngineError::new("github_failed", "not a list"));
            };
            let full = items.len() >= AT_ONCE;
            found.extend(items);
            if !full {
                return Ok((found, false));
            }
        }
        Ok((found, true))
    }
}

/// `/` would begin the next part of the address.
pub(super) fn in_one_part(name: &str) -> String {
    in_path(name).replace('/', "%2F")
}

/// Private repositories need a paid plan for this.
fn plan_missing(error: EngineError) -> EngineError {
    // MATCHED: "Upgrade to GitHub Pro or make this repository public to enable this feature."
    if error.code == "github_refused" && error.detail.contains("Upgrade to GitHub") {
        return EngineError::new("branch_rules_plan", error.detail);
    }
    error
}

/// The source is `owner/name` for a repository, otherwise only the owner.
pub(super) fn origin(kind: &Value, source: &Value) -> (Origin, String) {
    match kind.as_str() {
        Some("Organization") => (Origin::Organization, text(source)),
        Some("Enterprise") => (Origin::Enterprise, text(source)),
        _ => (Origin::Repository, String::new()),
    }
}

/// The address comes from outside, so it must lead to GitHub.
pub(super) fn page(set: &Value) -> Option<String> {
    let page = maybe(&set["_links"]["html"]["href"])?;
    page.starts_with("https://github.com/").then_some(page)
}

pub(super) fn demands(rule: &Value) -> Vec<Demand> {
    let options = &rule["parameters"];
    let words = |name: &str| list(&options[name], text);
    // Lists of objects, of which one field is worth showing.
    let named = |name: &str, field: &str| list(&options[name], |item| text(&item[field]));
    let kind = rule["type"].as_str().unwrap_or_default();
    let one = match kind {
        "non_fast_forward" => Demand::NoForcePush,
        "deletion" => Demand::NoDeletion,
        "creation" => Demand::NoCreation,
        "update" => Demand::NoUpdate,
        "required_linear_history" => Demand::NoMergeCommits,
        "required_signatures" => Demand::Signatures,
        "pull_request" => return pull_request(options),
        "required_status_checks" => Demand::Checks {
            names: named("required_status_checks", "context"),
            up_to_date: options["strict_required_status_checks_policy"] == true,
            not_for_new: options["do_not_enforce_on_create"] == true,
        },
        "required_deployments" => Demand::Deployments {
            places: words("required_deployment_environments"),
        },
        "merge_queue" => Demand::MergeQueue,
        "workflows" => Demand::Workflows {
            files: named("workflows", "path"),
        },
        "code_scanning" => Demand::Scans {
            tools: named("code_scanning_tools", "tool"),
        },
        "code_quality" => Demand::Quality,
        "code_coverage" => Demand::Coverage,
        "license_compliance_scanning" => Demand::Licenses,
        "copilot_code_review" => Demand::CopilotReview,
        "file_path_restriction" => Demand::Paths {
            list: words("restricted_file_paths"),
        },
        "max_file_path_length" => Demand::PathLength {
            most: number(&options["max_file_path_length"]),
        },
        "file_extension_restriction" => Demand::Extensions {
            list: words("restricted_file_extensions"),
        },
        "max_file_size" => Demand::FileSize {
            most: number(&options["max_file_size"]),
        },
        _ => pattern(kind, options).unwrap_or_else(|| Demand::Unknown {
            name: kind.to_owned(),
        }),
    };
    vec![one]
}

/// One rule on GitHub, but up to three things to know.
fn pull_request(options: &Value) -> Vec<Demand> {
    let on = |name: &str| options[name] == true;
    let further = options.as_object().is_some_and(|all| {
        let mut others = all
            .iter()
            .filter(|(name, _)| !KNOWN_OPTIONS.contains(&name.as_str()));
        others.any(|(_, value)| is_on(value))
    });
    let mut found = vec![Demand::PullRequest(PullRequest {
        approvals: number(&options["required_approving_review_count"]),
        code_owners: on("require_code_owner_review"),
        last_push: on("require_last_push_approval"),
        again: on("dismiss_stale_reviews_on_push"),
        more: further,
    })];
    if on("required_review_thread_resolution") {
        found.push(Demand::Conversations);
    }
    let ways = list(&options["allowed_merge_methods"], text);
    // All three are as good as none.
    if (1..3).contains(&ways.len()) {
        found.push(Demand::MergeWays { ways });
    }
    found
}

/// An option without words here, that is not simply off.
fn is_on(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(on) => *on,
        Value::Array(items) => !items.is_empty(),
        Value::Object(fields) => fields.get("enabled").is_none_or(|on| on == true),
        _ => true,
    }
}

fn pattern(kind: &str, options: &Value) -> Option<Demand> {
    let of = match kind {
        "commit_message_pattern" => PatternOf::Message,
        "commit_author_email_pattern" => PatternOf::Author,
        "committer_email_pattern" => PatternOf::Committer,
        "branch_name_pattern" => PatternOf::Branch,
        _ => return None,
    };
    let how = match options["operator"].as_str()? {
        "starts_with" => Match::StartsWith,
        "ends_with" => Match::EndsWith,
        "contains" => Match::Contains,
        "regex" => Match::Regex,
        _ => return None,
    };
    Some(Demand::Pattern {
        of,
        how,
        text: text(&options["pattern"]),
        not: options["negate"] == true,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn keeps_the_name_of_what_it_does_not_know() {
        let unknown = |name: &str| {
            vec![Demand::Unknown {
                name: name.to_owned(),
            }]
        };
        assert_eq!(
            demands(&json!({ "type": "future_rule" })),
            unknown("future_rule")
        );
        // The kind is known, but not the way to compare.
        let rule = json!({ "type": "commit_message_pattern",
            "parameters": { "operator": "sounds_like", "pattern": "x" } });
        assert_eq!(demands(&rule), unknown("commit_message_pattern"));
    }

    #[test]
    fn a_pull_request_says_if_there_is_more_to_it() {
        let read =
            |options: Value| demands(&json!({ "type": "pull_request", "parameters": options }));
        let plain = read(json!({
            "required_approving_review_count": 2,
            "required_review_thread_resolution": true,
            "allowed_merge_methods": ["squash"],
            "dismissal_restriction": { "enabled": false, "allowed_actors": [] },
            "required_reviewers": [],
        }));
        let wanted = PullRequest {
            approvals: 2,
            ..PullRequest::default()
        };
        let ways = vec!["squash".to_owned()];
        assert_eq!(
            plain,
            [
                Demand::PullRequest(wanted),
                Demand::Conversations,
                Demand::MergeWays { ways }
            ]
        );
        let further = read(json!({ "future_option": { "minutes": 5 } }));
        let wanted = PullRequest {
            more: true,
            ..PullRequest::default()
        };
        assert_eq!(further, [Demand::PullRequest(wanted)]);
    }

    #[test]
    fn a_name_with_a_slash_stays_one_part_of_the_address() {
        assert_eq!(in_one_part("release/1.0 ü"), "release%2F1.0%20%C3%BC");
    }

    #[test]
    fn a_page_elsewhere_is_not_linked() {
        let set = |href: &str| json!({ "_links": { "html": { "href": href } } });
        assert!(page(&set("https://github.com/ann/demo/rules/1")).is_some());
        assert_eq!(page(&set("https://github.com.evil.example/x")), None);
        assert_eq!(page(&json!({ "_links": { "html": null } })), None);
    }
}
