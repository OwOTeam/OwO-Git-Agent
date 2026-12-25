//! Pull requests: list, detail, creating and merging.

use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::actions::{RunState, state};
use super::issues::{
    Comment, ListState, TALK, TALK_SHOWN, author, comment, need_words, next_cursor,
};
use super::{GitHub, PAGE, Place, in_path, list, maybe, number, text};
use crate::error::{EngineError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PullState {
    Open,
    Merged,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Review {
    Approved,
    ChangesRequested,
    /// The rules of the repository want one.
    Required,
    Commented,
}

/// Whether GitHub would merge, and if not, why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeState {
    Ready,
    /// Possible, although a check that is not required failed or still runs.
    Unstable,
    Conflicts,
    /// The target has new commits and the rules want them first.
    Behind,
    /// A required review or check is missing.
    Blocked,
    Draft,
    /// GitHub is still working it out.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeMethod {
    Merge,
    Squash,
    Rebase,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PullEntry {
    pub number: u64,
    pub title: String,
    pub state: PullState,
    pub draft: bool,
    pub author: String,
    pub created_at: String,
    pub head: String,
    pub base: String,
    /// The last commit. Merging takes it along, so nothing newer slips in.
    pub commit: String,
    pub from_fork: bool,
    pub checks: Option<RunState>,
    pub review: Option<Review>,
    pub comments: u64,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PullPage {
    pub pulls: Vec<PullEntry>,
    pub total: u64,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub name: String,
    /// What rules call it: without the name of the workflow.
    #[serde(skip)]
    pub context: String,
    pub state: RunState,
    /// Run of GitHub Actions, if it is one.
    pub run: Option<u64>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PullDetail {
    #[serde(flatten)]
    pub entry: PullEntry,
    pub body: String,
    pub merge: MergeState,
    pub files: u64,
    pub added: u64,
    pub removed: u64,
    pub check_list: Vec<Check>,
    pub talk: Vec<Comment>,
    pub earlier: u64,
    /// People with the right to write whose last word was to agree.
    #[serde(skip)]
    pub approvals: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewPull {
    pub head: String,
    pub base: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub draft: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Merge {
    pub method: MergeMethod,
    /// The last commit the user saw.
    pub commit: String,
    #[serde(default)]
    pub delete_branch: bool,
}

const ENTRY: &str = "number title state isDraft url createdAt author { login } headRefName \
    baseRefName headRefOid isCrossRepository reviewDecision comments { totalCount }";
const ROLLUP: &str = "commits(last: 1) { nodes { commit { statusCheckRollup { state } } } }";
const DETAIL: &str = "body mergeStateStatus changedFiles additions deletions \
    commits(last: 1) { nodes { commit { statusCheckRollup { state contexts(first: 100) { nodes { \
    __typename ... on CheckRun { name status conclusion detailsUrl \
    checkSuite { workflowRun { databaseId workflow { name } } } } \
    ... on StatusContext { context state targetUrl } } } } } } } \
    latestOpinionatedReviews(first: 100, writersOnly: true) { nodes { state } } \
    reviews(last: 30) { nodes { author { login } body state submittedAt url } }";

impl GitHub {
    pub async fn pulls(
        &self,
        (owner, name): &Place,
        state: ListState,
        cursor: Option<&str>,
    ) -> Result<PullPage> {
        let states = match state {
            ListState::Open => "OPEN",
            ListState::Closed => "CLOSED, MERGED",
        };
        let query = format!(
            "query Pulls($owner: String!, $name: String!, $after: String) {{ \
             repository(owner: $owner, name: $name) {{ pullRequests(first: {PAGE}, \
             after: $after, states: [{states}], \
             orderBy: {{ field: CREATED_AT, direction: DESC }}) {{ \
             totalCount pageInfo {{ hasNextPage endCursor }} nodes {{ {ENTRY} {ROLLUP} }} }} }} }}"
        );
        let variables = json!({ "owner": owner, "name": name, "after": cursor });
        let answer = self.graphql(&query, variables).await?;
        let found = &answer["repository"]["pullRequests"];
        Ok(PullPage {
            pulls: list(&found["nodes"], entry),
            total: number(&found["totalCount"]),
            next_cursor: next_cursor(found),
        })
    }

    pub async fn pull(&self, place: &Place, id: u64) -> Result<PullDetail> {
        let found = self
            .find_pull(place, id, &format!("{ENTRY} {DETAIL} {TALK}"))
            .await?;
        let mut talk = list(&found["talk"]["nodes"], comment);
        // A verdict without words still counts; an empty remark does not.
        let reviews = list(&found["reviews"]["nodes"], review);
        let worth = |item: &Comment| {
            !item.body.is_empty() || !matches!(item.review, Some(Review::Commented) | None)
        };
        talk.extend(reviews.into_iter().filter(worth));
        talk.sort_by(|one, two| one.created_at.cmp(&two.created_at));
        let entry = entry(&found);
        let opinions = &found["latestOpinionatedReviews"]["nodes"];
        let opinions = list(opinions, |review| text(&review["state"]));
        Ok(PullDetail {
            approvals: opinions.iter().filter(|state| *state == "APPROVED").count() as u64,
            body: text(&found["body"]),
            merge: merge_state(found["mergeStateStatus"].as_str()),
            files: number(&found["changedFiles"]),
            added: number(&found["additions"]),
            removed: number(&found["deletions"]),
            check_list: list(&rollup(&found)["contexts"]["nodes"], check),
            talk,
            earlier: entry.comments.saturating_sub(TALK_SHOWN),
            entry,
        })
    }

    /// Returns the number of the new pull request.
    pub async fn create_pull(&self, place: &Place, new: &NewPull) -> Result<u64> {
        need_words(&new.title)?;
        let request = self.at(Method::POST, place, "/pulls").json(&json!({
            "head": new.head,
            "base": new.base,
            "title": new.title,
            "body": new.body,
            "draft": new.draft,
        }));
        Ok(number(&self.read(request).await?["number"]))
    }

    /// Returns whether the branch was deleted as well.
    pub async fn merge_pull(&self, place: &Place, id: u64, merge: &Merge) -> Result<bool> {
        let request = self.at(Method::PUT, place, &format!("/pulls/{id}/merge"));
        let content = json!({ "merge_method": merge.method, "sha": merge.commit });
        self.send(request.json(&content)).await?;
        if !merge.delete_branch {
            return Ok(false);
        }
        // The merge happened. What follows must not look like its failure.
        let Ok(found) = self.find_pull(place, id, ENTRY).await else {
            return Ok(false);
        };
        let entry = entry(&found);
        if entry.from_fork {
            return Ok(false);
        }
        let path = format!("/git/refs/heads/{}", in_path(&entry.head));
        let deleted = self.send(self.at(Method::DELETE, place, &path)).await;
        Ok(deleted.is_ok())
    }

    pub async fn set_pull_open(&self, place: &Place, id: u64, open: bool) -> Result<()> {
        let request = self.at(Method::PATCH, place, &format!("/pulls/{id}"));
        let state = if open { "open" } else { "closed" };
        self.send(request.json(&json!({ "state": state }))).await?;
        Ok(())
    }

    /// Ends the draft. REST has nothing for this.
    pub async fn finish_draft(&self, place: &Place, id: u64) -> Result<()> {
        let found = self.find_pull(place, id, "id").await?;
        let query = "mutation Ready($id: ID!) { markPullRequestReadyForReview(\
                     input: { pullRequestId: $id }) { pullRequest { number } } }";
        self.graphql(query, json!({ "id": found["id"] })).await?;
        Ok(())
    }

    async fn find_pull(&self, (owner, name): &Place, id: u64, fields: &str) -> Result<Value> {
        let query = format!(
            "query Pull($owner: String!, $name: String!, $number: Int!) {{ \
             repository(owner: $owner, name: $name) {{ pullRequest(number: $number) {{ \
             {fields} }} }} }}"
        );
        let variables = json!({ "owner": owner, "name": name, "number": id });
        let mut answer = self.graphql(&query, variables).await?;
        let found = answer["repository"]["pullRequest"].take();
        match found.is_null() {
            true => Err(EngineError::new("github_not_found", id.to_string())),
            false => Ok(found),
        }
    }
}

fn rollup(value: &Value) -> &Value {
    &value["commits"]["nodes"][0]["commit"]["statusCheckRollup"]
}

fn entry(value: &Value) -> PullEntry {
    PullEntry {
        number: number(&value["number"]),
        title: text(&value["title"]),
        state: match value["state"].as_str() {
            Some("MERGED") => PullState::Merged,
            Some("CLOSED") => PullState::Closed,
            _ => PullState::Open,
        },
        draft: value["isDraft"] == true,
        author: author(value),
        created_at: text(&value["createdAt"]),
        head: text(&value["headRefName"]),
        base: text(&value["baseRefName"]),
        commit: text(&value["headRefOid"]),
        from_fork: value["isCrossRepository"] == true,
        checks: rollup(value)["state"].as_str().map(plain_state),
        review: match value["reviewDecision"].as_str() {
            Some("APPROVED") => Some(Review::Approved),
            Some("CHANGES_REQUESTED") => Some(Review::ChangesRequested),
            Some("REVIEW_REQUIRED") => Some(Review::Required),
            _ => None,
        },
        comments: number(&value["comments"]["totalCount"]),
        url: text(&value["url"]),
    }
}

fn review(value: &Value) -> Comment {
    Comment {
        created_at: text(&value["submittedAt"]),
        review: Some(match value["state"].as_str() {
            Some("APPROVED") => Review::Approved,
            Some("CHANGES_REQUESTED") => Review::ChangesRequested,
            _ => Review::Commented,
        }),
        ..comment(value)
    }
}

/// Checks come from GitHub Actions or, in an older form, from other services.
fn check(value: &Value) -> Check {
    if value["__typename"] == "StatusContext" {
        return Check {
            name: text(&value["context"]),
            context: text(&value["context"]),
            state: plain_state(value["state"].as_str().unwrap_or_default()),
            run: None,
            url: maybe(&value["targetUrl"]),
        };
    }
    let run = &value["checkSuite"]["workflowRun"];
    let name = text(&value["name"]);
    Check {
        name: match run["workflow"]["name"].as_str() {
            Some(workflow) => format!("{workflow} / {name}"),
            None => name.clone(),
        },
        context: name,
        state: state(value),
        run: run["databaseId"].as_u64(),
        url: maybe(&value["detailsUrl"]),
    }
}

fn plain_state(name: &str) -> RunState {
    match name {
        "SUCCESS" => RunState::Passed,
        "FAILURE" | "ERROR" => RunState::Failed,
        _ => RunState::Running,
    }
}

fn merge_state(name: Option<&str>) -> MergeState {
    match name {
        Some("CLEAN" | "HAS_HOOKS") => MergeState::Ready,
        Some("UNSTABLE") => MergeState::Unstable,
        Some("DIRTY") => MergeState::Conflicts,
        Some("BEHIND") => MergeState::Behind,
        Some("BLOCKED") => MergeState::Blocked,
        Some("DRAFT") => MergeState::Draft,
        _ => MergeState::Unknown,
    }
}
