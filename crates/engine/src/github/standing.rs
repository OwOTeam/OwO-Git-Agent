//! Whether repositories are public, and what the signed-in account has to do
//! with them. One question for all of them, so a long list costs one request.

use serde::Serialize;
use serde_json::{Value, json};

use super::{GitHub, text};
use crate::error::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    /// In the account itself, or in an organization that the account runs.
    Own,
    /// In an organization where the account is only a member.
    Organization,
    /// Owned by somebody else.
    External,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Standing {
    pub owner: String,
    pub name: String,
    pub private: bool,
    /// `None` if GitHub does not tell the role in the organization.
    pub relation: Option<Relation>,
    /// `owner/name` of the repository this one was copied from.
    pub fork_of: Option<String>,
}

const FIELDS: &str = "name isPrivate parent { nameWithOwner } owner { __typename login \
     ... on Organization { viewerCanAdminister viewerIsAMember } }";
/// More than this in one question would be refused as too expensive.
const AT_ONCE: usize = 50;

impl GitHub {
    /// In the order of `places`. `None` where the account cannot see one.
    pub async fn standings(&self, places: &[(String, String)]) -> Result<Vec<Option<Standing>>> {
        let mut found = Vec::new();
        for part in places.chunks(AT_ONCE) {
            found.extend(self.ask_standings(part).await?);
        }
        Ok(found)
    }

    async fn ask_standings(&self, places: &[(String, String)]) -> Result<Vec<Option<Standing>>> {
        let mut names = Vec::new();
        let mut questions = String::new();
        let mut variables = json!({});
        for (index, (owner, name)) in places.iter().enumerate() {
            names.push(format!("$o{index}: String!, $n{index}: String!"));
            questions.push_str(&format!(
                "r{index}: repository(owner: $o{index}, name: $n{index}) {{ {FIELDS} }} "
            ));
            variables[format!("o{index}")] = json!(owner);
            variables[format!("n{index}")] = json!(name);
        }
        let query = format!(
            "query({}) {{ viewer {{ login }} {questions}}}",
            names.join(", ")
        );
        // A repository that is gone is only missing next to the other answers.
        let data = self.graphql(&query, variables).await?;
        let account = text(&data["viewer"]["login"]);
        let standing = |index| {
            let repository = &data[format!("r{index}")];
            (!repository.is_null()).then(|| read(repository, &account))
        };
        Ok((0..places.len()).map(standing).collect())
    }
}

fn read(repository: &Value, account: &str) -> Standing {
    let owner = &repository["owner"];
    let login = text(&owner["login"]);
    let role = (
        owner["viewerCanAdminister"].as_bool(),
        owner["viewerIsAMember"].as_bool(),
    );
    let relation = if login.eq_ignore_ascii_case(account) {
        Some(Relation::Own)
    } else if owner["__typename"] != "Organization" {
        Some(Relation::External)
    } else {
        match role {
            (Some(true), _) => Some(Relation::Own),
            (_, Some(true)) => Some(Relation::Organization),
            (Some(false), Some(false)) => Some(Relation::External),
            _ => None,
        }
    };
    Standing {
        name: text(&repository["name"]),
        private: repository["isPrivate"] == true,
        relation,
        fork_of: repository["parent"]["nameWithOwner"]
            .as_str()
            .map(str::to_owned),
        owner: login,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relation(owner: Value) -> Option<Relation> {
        read(&json!({ "owner": owner, "name": "x" }), "ann").relation
    }

    #[test]
    fn an_organization_belongs_to_those_who_run_it() {
        let organization = |runs: bool, member: bool| {
            relation(json!({
                "__typename": "Organization",
                "login": "OwOTeam",
                "viewerCanAdminister": runs,
                "viewerIsAMember": member,
            }))
        };
        assert_eq!(organization(true, true), Some(Relation::Own));
        assert_eq!(organization(false, true), Some(Relation::Organization));
        assert_eq!(organization(false, false), Some(Relation::External));
    }

    #[test]
    fn people_own_what_is_in_their_account() {
        let person = |login| relation(json!({ "__typename": "User", "login": login }));
        assert_eq!(person("Ann"), Some(Relation::Own));
        assert_eq!(person("bob"), Some(Relation::External));
    }

    #[test]
    fn does_not_guess_a_role_that_is_not_told() {
        let hidden = json!({ "__typename": "Organization", "login": "OwOTeam" });
        assert_eq!(relation(hidden), None);
    }
}
