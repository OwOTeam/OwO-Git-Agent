//! Issues and the talk below issues and pull requests.

use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::pulls::Review;
use super::{GitHub, PAGE, Place, list, maybe, number, text};
use crate::error::{EngineError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListState {
    Open,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueState {
    Open,
    Completed,
    /// Closed without doing it.
    NotPlanned,
}

/// What a person does with an issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verb {
    Complete,
    Dismiss,
    Reopen,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IssueEntry {
    pub number: u64,
    pub title: String,
    pub state: IssueState,
    pub author: String,
    pub created_at: String,
    pub updated_at: String,
    pub comments: u64,
    pub labels: Vec<String>,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IssuePage {
    pub issues: Vec<IssueEntry>,
    pub total: u64,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IssueDetail {
    #[serde(flatten)]
    pub entry: IssueEntry,
    pub body: String,
    /// The latest ones, oldest first.
    pub talk: Vec<Comment>,
    /// How many earlier ones are only on GitHub.
    pub earlier: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Comment {
    pub author: String,
    pub body: String,
    pub created_at: String,
    pub url: String,
    /// Set for a verdict on a pull request.
    pub review: Option<Review>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewIssue {
    pub title: String,
    #[serde(default)]
    pub body: String,
}

const ENTRY: &str = "number title state stateReason url createdAt updatedAt author { login } \
    comments { totalCount } labels(first: 10) { nodes { name } }";
/// Comments that are shown here.
pub(super) const TALK: &str =
    "talk: comments(last: 50) { nodes { author { login } body createdAt url } }";
pub(super) const TALK_SHOWN: u64 = 50;

impl GitHub {
    pub async fn issues(
        &self,
        (owner, name): &Place,
        state: ListState,
        cursor: Option<&str>,
    ) -> Result<IssuePage> {
        let states = match state {
            ListState::Open => "OPEN",
            ListState::Closed => "CLOSED",
        };
        let query = format!(
            "query Issues($owner: String!, $name: String!, $after: String) {{ \
             repository(owner: $owner, name: $name) {{ issues(first: {PAGE}, after: $after, \
             states: [{states}], orderBy: {{ field: CREATED_AT, direction: DESC }}) {{ \
             totalCount pageInfo {{ hasNextPage endCursor }} nodes {{ {ENTRY} }} }} }} }}"
        );
        let variables = json!({ "owner": owner, "name": name, "after": cursor });
        let answer = self.graphql(&query, variables).await?;
        let found = &answer["repository"]["issues"];
        Ok(IssuePage {
            issues: list(&found["nodes"], entry),
            total: number(&found["totalCount"]),
            next_cursor: next_cursor(found),
        })
    }

    pub async fn issue(&self, (owner, name): &Place, id: u64) -> Result<IssueDetail> {
        let query = format!(
            "query Issue($owner: String!, $name: String!, $number: Int!) {{ \
             repository(owner: $owner, name: $name) {{ issue(number: $number) {{ \
             {ENTRY} body {TALK} }} }} }}"
        );
        let variables = json!({ "owner": owner, "name": name, "number": id });
        let answer = self.graphql(&query, variables).await?;
        let found = &answer["repository"]["issue"];
        if found.is_null() {
            return Err(EngineError::new("github_not_found", id.to_string()));
        }
        let entry = entry(found);
        Ok(IssueDetail {
            body: text(&found["body"]),
            talk: list(&found["talk"]["nodes"], comment),
            earlier: entry.comments.saturating_sub(TALK_SHOWN),
            entry,
        })
    }

    /// Returns the number of the new issue.
    pub async fn create_issue(&self, place: &Place, new: &NewIssue) -> Result<u64> {
        need_words(&new.title)?;
        let content = json!({ "title": new.title, "body": new.body });
        let request = self.at(Method::POST, place, "/issues").json(&content);
        Ok(number(&self.read(request).await?["number"]))
    }

    pub async fn change_issue(&self, place: &Place, id: u64, verb: Verb) -> Result<()> {
        let (state, reason) = match verb {
            Verb::Complete => ("closed", "completed"),
            Verb::Dismiss => ("closed", "not_planned"),
            Verb::Reopen => ("open", "reopened"),
        };
        let request = self.at(Method::PATCH, place, &format!("/issues/{id}"));
        let content = json!({ "state": state, "state_reason": reason });
        self.send(request.json(&content)).await?;
        Ok(())
    }

    /// Works for pull requests too: GitHub counts them as issues here.
    pub async fn add_comment(&self, place: &Place, id: u64, words: &str) -> Result<()> {
        need_words(words)?;
        let request = self.at(Method::POST, place, &format!("/issues/{id}/comments"));
        self.send(request.json(&json!({ "body": words }))).await?;
        Ok(())
    }
}

pub(super) fn need_words(words: &str) -> Result<()> {
    match words.trim().is_empty() {
        true => Err(EngineError::code("bad_request")),
        false => Ok(()),
    }
}

pub(super) fn next_cursor(found: &Value) -> Option<String> {
    let page = &found["pageInfo"];
    maybe(&page["endCursor"]).filter(|_| page["hasNextPage"] == true)
}

pub(super) fn comment(value: &Value) -> Comment {
    Comment {
        author: author(value),
        body: text(&value["body"]),
        created_at: text(&value["createdAt"]),
        url: text(&value["url"]),
        review: None,
    }
}

/// Deleted accounts have none. GitHub shows them as "ghost".
pub(super) fn author(value: &Value) -> String {
    let login = value["author"]["login"].as_str();
    login.unwrap_or("ghost").to_owned()
}

fn entry(value: &Value) -> IssueEntry {
    IssueEntry {
        number: number(&value["number"]),
        title: text(&value["title"]),
        state: match (value["state"].as_str(), value["stateReason"].as_str()) {
            (Some("CLOSED"), Some("NOT_PLANNED" | "DUPLICATE")) => IssueState::NotPlanned,
            (Some("CLOSED"), _) => IssueState::Completed,
            _ => IssueState::Open,
        },
        author: author(value),
        created_at: text(&value["createdAt"]),
        updated_at: text(&value["updatedAt"]),
        comments: number(&value["comments"]["totalCount"]),
        labels: list(&value["labels"]["nodes"], |label| text(&label["name"])),
        url: text(&value["url"]),
    }
}
