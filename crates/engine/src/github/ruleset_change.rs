//! Making, changing and deleting rulesets, and what has to be known before.

use std::collections::BTreeSet;

use reqwest::Method;
use serde_json::{Value, json};

use super::rulesets::in_one_part;
use super::{GitHub, Place, list, number, text};
use crate::error::{EngineError, Result};

/// Pull requests whose checks are looked at. Many checks never run for a branch
/// itself.
const LATEST: usize = 5;

/// How many parts a ruleset has, as the other interface of GitHub counts them.
const PARTS: &str = "query($owner: String!, $name: String!, $after: String) {
  repository(owner: $owner, name: $name) {
    rulesets(first: 100, after: $after, includeParents: false) {
      pageInfo { hasNextPage endCursor }
      nodes { databaseId rules { totalCount } }
    }
  }
}";

impl GitHub {
    /// The whole text, so that nothing in it gets lost.
    pub async fn ruleset(&self, place: &Place, id: u64) -> Result<Value> {
        let path = format!("/rulesets/{id}");
        let found = self.read(self.at(Method::GET, place, &path)).await;
        found.map_err(|error| match error.code {
            // Somebody has deleted it.
            "github_not_found" => EngineError::new("branch_rules_changed", error.detail),
            _ => error,
        })
    }

    /// Whether the text holds all rules. Changing it would delete the others.
    pub async fn is_whole(&self, place: &Place, set: &Value) -> Result<bool> {
        let listed = set["rules"].as_array().map_or(0, Vec::len) as u64;
        let mut after = Value::Null;
        loop {
            let variables = json!({ "owner": place.0, "name": place.1, "after": after });
            let answer = self.graphql(PARTS, variables).await?;
            let sets = &answer["repository"]["rulesets"];
            let nodes = sets["nodes"].as_array();
            let mut nodes = nodes.into_iter().flatten();
            if let Some(found) = nodes.find(|node| node["databaseId"] == set["id"]) {
                return Ok(number(&found["rules"]["totalCount"]) == listed);
            }
            if sets["pageInfo"]["hasNextPage"] != true {
                // It says nothing about this one, so nobody knows.
                return Ok(false);
            }
            after = sets["pageInfo"]["endCursor"].clone();
        }
    }

    pub async fn create_ruleset(&self, place: &Place, body: &Value) -> Result<Value> {
        let request = self.at(Method::POST, place, "/rulesets").json(body);
        self.read(request).await.map_err(refused)
    }

    pub async fn change_ruleset(&self, place: &Place, id: u64, body: &Value) -> Result<Value> {
        let path = format!("/rulesets/{id}");
        let request = self.at(Method::PUT, place, &path).json(body);
        self.read(request).await.map_err(refused)
    }

    pub async fn delete_ruleset(&self, place: &Place, id: u64) -> Result<()> {
        let request = self.at(Method::DELETE, place, &format!("/rulesets/{id}"));
        self.send(request).await.map_err(refused)?;
        Ok(())
    }

    /// Names of all rulesets of the repository, with their numbers.
    pub async fn ruleset_names(&self, place: &Place) -> Result<Vec<(u64, String)>> {
        let path = "/rulesets?includes_parents=false&";
        let (sets, _) = self.every(place, path).await?;
        let name = |set: &Value| (number(&set["id"]), text(&set["name"]));
        Ok(sets.iter().map(name).collect())
    }

    /// Numbers of the rulesets that count for a branch now.
    pub async fn sets_at_work(&self, place: &Place, branch: &str) -> Result<BTreeSet<u64>> {
        let path = format!("/rules/branches/{}?", in_one_part(branch));
        let (rules, _) = self.every(place, &path).await?;
        Ok(rules
            .iter()
            .map(|rule| number(&rule["ruleset_id"]))
            .collect())
    }

    /// Names of the checks that have run lately, for the branch and for pull
    /// requests.
    pub async fn check_names(&self, place: &Place, branch: &str) -> Result<BTreeSet<String>> {
        let latest = format!("/pulls?state=all&sort=updated&direction=desc&per_page={LATEST}");
        let pulls = self.read(self.at(Method::GET, place, &latest)).await?;
        let mut commits = vec![in_one_part(branch)];
        commits.extend(list(&pulls, |pull| text(&pull["head"]["sha"])));
        let mut names = BTreeSet::new();
        for commit in commits {
            let runs = format!("/commits/{commit}/check-runs?per_page=100");
            let older = format!("/commits/{commit}/status?per_page=100");
            let (runs, older) = tokio::join!(
                self.read(self.at(Method::GET, place, &runs)),
                self.read(self.at(Method::GET, place, &older))
            );
            // A branch that is not there yet has none.
            let (runs, older) = (runs.unwrap_or_default(), older.unwrap_or_default());
            names.extend(list(&runs["check_runs"], |run| text(&run["name"])));
            names.extend(list(&older["statuses"], |one| text(&one["context"])));
        }
        names.remove("");
        Ok(names)
    }

    /// How many people may push. Beyond a hundred, the exact number does not matter.
    pub async fn people_who_push(&self, place: &Place) -> Result<u64> {
        let path = "/collaborators?permission=push&per_page=100";
        let people = self.read(self.at(Method::GET, place, path)).await?;
        Ok(people.as_array().map_or(0, Vec::len) as u64)
    }
}

fn refused(error: EngineError) -> EngineError {
    let code = match error.code {
        // Whoever may not change it is told that it is not there.
        "github_refused" | "github_not_found" => "branch_rules_no_right",
        // MATCHED: "Name must be unique"
        "github_invalid" if error.detail.contains("Name must be unique") => "branch_rules_name",
        _ => return error,
    };
    EngineError::new(code, error.detail)
}
