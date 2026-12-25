//! Rulesets for tags. GitHub does not say which of them apply to one tag, so
//! only their names are read.

use owo_git_domain::branch_rules::{Demand, Exception, Rule, RuleSet};
use serde_json::Value;

use super::rulesets::{origin, page};
use super::{GitHub, Place, number, text};
use crate::error::Result;

impl GitHub {
    /// Those that are in force.
    pub async fn tag_sets(&self, place: &Place) -> Result<Vec<RuleSet>> {
        let (sets, _) = self.every(place, "/rulesets?targets=tag&").await?;
        let ours = sets.iter().filter(|set| {
            let target = set["target"].as_str();
            target.is_none_or(|target| target == "tag") && set["enforcement"] == "active"
        });
        Ok(ours.map(|set| ruleset(place, set)).collect())
    }
}

fn ruleset(place: &Place, set: &Value) -> RuleSet {
    let (origin, owner) = origin(&set["source_type"], &set["source"]);
    let fallback = || {
        let id = number(&set["id"]);
        format!("https://github.com/{}/{}/rules/{id}", place.0, place.1)
    };
    RuleSet {
        id: None,
        origin,
        owner,
        name: text(&set["name"]),
        page: page(set).unwrap_or_else(fallback),
        rules: vec![Rule {
            demand: Demand::ForTags,
            exception: Exception::Unknown,
        }],
    }
}
