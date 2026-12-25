//! What GitHub demands of a branch, from both kinds of protection (ADR-0046).
//! Changes are in `rule_changes`.

use owo_git_domain::branch_rules::{Demand, Origin, Rule, RuleSet, repeated};
use serde::Serialize;

use super::Workspace;
use super::kept_rules::KeptRules;
use crate::error::{EngineError, Result};
use crate::github::{ActiveSet, GitHub, Place, Protected, RestingSet};

/// How much of the older protection this account gets to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Sight {
    /// There is no such protection.
    None,
    All,
    /// Only what everybody may know.
    Part,
    /// The branch is protected, but GitHub does not say how.
    Hidden,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OlderView {
    pub sight: Sight,
    pub set: Option<RuleSet>,
}

/// Pages where the rules can be changed or, without the right to do so, read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RulePages {
    pub rulesets: String,
    pub older: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BranchRules {
    pub branch: String,
    /// Rulesets that apply now.
    pub sets: Vec<RuleSet>,
    pub older: OlderView,
    /// Rulesets of the repository that stop nothing at the moment.
    pub resting: Vec<RestingSet>,
    /// What both kinds demand. It would still count without the older one.
    pub repeated: Vec<Demand>,
    /// Rulesets that were deleted here and can be made again.
    pub removed: Vec<KeptRules>,
    /// The account may change the rules of the repository.
    pub manages: bool,
    pub pages: RulePages,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProtectedBranches {
    /// What the repository on GitHub is called here, such as `origin`.
    pub remote: String,
    pub branches: Vec<String>,
    /// There are further ones.
    pub more: bool,
}

/// What applies to a branch, without what is only for show.
pub(super) struct Applied {
    pub sets: Vec<RuleSet>,
    pub older: OlderView,
    pub manages: bool,
    /// The branch exists on GitHub.
    pub there: bool,
    /// There could be older protection for a new branch that is not shown.
    pub unsure: bool,
}

impl Applied {
    pub fn nothing() -> Self {
        Applied {
            sets: Vec::new(),
            older: OlderView {
                sight: Sight::None,
                set: None,
            },
            manages: false,
            there: true,
            unsure: false,
        }
    }
}

impl Workspace {
    pub async fn branch_rules(&self, id: &str, branch: &str) -> Result<BranchRules> {
        if branch.is_empty() {
            return Err(EngineError::new("bad_request", "branch"));
        }
        let (github, place) = self.on_github(id).await?;
        let (applied, resting) = tokio::try_join!(
            applied(&github, &place, branch),
            github.resting_sets(&place)
        )?;
        let repository = format!("https://github.com/{}/{}", place.0, place.1);
        let settings = if applied.manages { "/settings" } else { "" };
        let older = applied.older.set.as_ref();
        let repeated = older.map(|older| repeated(older, &applied.sets));
        let mut there: Vec<u64> = applied.sets.iter().filter_map(|set| set.id).collect();
        there.extend(resting.iter().map(|set| set.id));
        let removed = match applied.manages {
            true => self.removed_rules(id, &there),
            false => Vec::new(),
        };
        Ok(BranchRules {
            branch: branch.to_owned(),
            repeated: repeated.unwrap_or_default(),
            removed,
            sets: applied.sets,
            older: applied.older,
            resting,
            manages: applied.manages,
            pages: RulePages {
                rulesets: format!("{repository}{settings}/rules"),
                older: format!("{repository}/settings/branches"),
            },
        })
    }

    /// Names of all protected branches, whatever protects them.
    pub async fn protected_branches(&self, id: &str) -> Result<ProtectedBranches> {
        let (github, place) = self.on_github(id).await?;
        let (branches, more) = github.protected_branches(&place).await?;
        Ok(ProtectedBranches {
            remote: self.git(id)?.default_remote().await?,
            branches,
            more,
        })
    }
}

pub(super) async fn applied(github: &GitHub, place: &Place, branch: &str) -> Result<Applied> {
    let (active, protected) = tokio::try_join!(
        github.active_sets(place, branch),
        github.older_protection(place, branch)
    )?;
    let (there, unsure) = (protected.there, protected.unsure);
    let manages = protected.manages;
    let older = older(place, protected, active.is_empty());
    let sets = active.into_iter().map(|set| ruleset(place, set, manages));
    Ok(Applied {
        sets: sets.collect(),
        older,
        manages,
        there,
        unsure,
    })
}

fn ruleset(place: &Place, set: ActiveSet, manages: bool) -> RuleSet {
    let repository = format!("https://github.com/{}/{}", place.0, place.1);
    let page = match set.origin {
        // Where it can be changed, and not only read.
        Origin::Repository if manages => format!("{repository}/settings/rules/{}", set.id),
        _ => set
            .page
            .unwrap_or_else(|| format!("{repository}/rules/{}", set.id)),
    };
    let rules = set.demands.into_iter().map(|demand| Rule {
        demand,
        exception: set.exception,
    });
    RuleSet {
        id: Some(set.id),
        origin: set.origin,
        owner: set.owner,
        name: set.name,
        page,
        rules: rules.collect(),
    }
}

/// Nothing found only means that there is nothing if GitHub says so, or if a
/// ruleset explains why the branch counts as protected.
fn older(place: &Place, protected: Protected, no_rulesets: bool) -> OlderView {
    let unexplained = protected.at_all && (no_rulesets || protected.kept_back);
    let Some(found) = protected.found else {
        let sight = match unexplained {
            true => Sight::Hidden,
            false => Sight::None,
        };
        return OlderView { sight, set: None };
    };
    OlderView {
        sight: if found.whole { Sight::All } else { Sight::Part },
        set: Some(RuleSet {
            id: None,
            origin: Origin::Older,
            owner: String::new(),
            name: found.pattern,
            page: format!(
                "https://github.com/{}/{}/settings/branches",
                place.0, place.1
            ),
            rules: found.rules,
        }),
    }
}
