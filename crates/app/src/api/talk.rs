//! Issues and pull requests.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use owo_git_engine::github::{
    IssueDetail, IssuePage, ListState, Merge, NewIssue, NewPull, PullDetail, PullPage, Verb,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/projects/{id}/github/issues",
            get(issues).post(create_issue),
        )
        .route("/projects/{id}/github/issues/{number}", get(issue))
        .route(
            "/projects/{id}/github/issues/{number}/state",
            post(change_issue),
        )
        // GitHub treats a pull request as an issue here, so this is for both.
        .route(
            "/projects/{id}/github/issues/{number}/comments",
            post(comment),
        )
        .route("/projects/{id}/github/pulls", get(pulls).post(create_pull))
        .route("/projects/{id}/github/pulls/{number}", get(pull))
        .route("/projects/{id}/github/pulls/{number}/merge", post(merge))
        .route(
            "/projects/{id}/github/pulls/{number}/state",
            post(change_pull),
        )
        .route("/projects/{id}/github/pulls/{number}/ready", post(ready))
}

type Numbered = Path<(String, u64)>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListQuery {
    state: ListState,
    cursor: Option<String>,
}

async fn issues(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<ListQuery>,
) -> Reply<IssuePage> {
    let (github, place) = app.workspace.on_github(&id).await?;
    let page = github.issues(&place, query.state, query.cursor.as_deref());
    reply(page.await?)
}

async fn issue(State(app): State<App>, Path((id, number)): Numbered) -> Reply<IssueDetail> {
    let (github, place) = app.workspace.on_github(&id).await?;
    reply(github.issue(&place, number).await?)
}

async fn create_issue(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(new): Json<NewIssue>,
) -> Reply<Value> {
    let (github, place) = app.workspace.on_github(&id).await?;
    reply(json!({ "number": github.create_issue(&place, &new).await? }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IssueChange {
    verb: Verb,
}

async fn change_issue(
    State(app): State<App>,
    Path((id, number)): Numbered,
    Json(change): Json<IssueChange>,
) -> Done {
    let (github, place) = app.workspace.on_github(&id).await?;
    github.change_issue(&place, number, change.verb).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Words {
    body: String,
}

async fn comment(
    State(app): State<App>,
    Path((id, number)): Numbered,
    Json(words): Json<Words>,
) -> Done {
    let (github, place) = app.workspace.on_github(&id).await?;
    github.add_comment(&place, number, &words.body).await?;
    DONE
}

async fn pulls(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<ListQuery>,
) -> Reply<PullPage> {
    let (github, place) = app.workspace.on_github(&id).await?;
    let page = github.pulls(&place, query.state, query.cursor.as_deref());
    reply(page.await?)
}

async fn pull(State(app): State<App>, Path((id, number)): Numbered) -> Reply<PullDetail> {
    let (github, place) = app.workspace.on_github(&id).await?;
    reply(github.pull(&place, number).await?)
}

async fn create_pull(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(new): Json<NewPull>,
) -> Reply<Value> {
    reply(json!({ "number": app.workspace.create_pull(&id, &new).await? }))
}

async fn merge(
    State(app): State<App>,
    Path((id, number)): Numbered,
    Json(merge): Json<Merge>,
) -> Reply<Value> {
    let (github, place) = app.workspace.on_github(&id).await?;
    let deleted = github.merge_pull(&place, number, &merge).await?;
    reply(json!({ "branch_deleted": deleted }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PullChange {
    open: bool,
}

async fn change_pull(
    State(app): State<App>,
    Path((id, number)): Numbered,
    Json(change): Json<PullChange>,
) -> Done {
    let (github, place) = app.workspace.on_github(&id).await?;
    github.set_pull_open(&place, number, change.open).await?;
    DONE
}

async fn ready(State(app): State<App>, Path((id, number)): Numbered) -> Done {
    let (github, place) = app.workspace.on_github(&id).await?;
    github.finish_draft(&place, number).await?;
    DONE
}
