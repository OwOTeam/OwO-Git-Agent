//! What differs from the last commit, and committing it.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use owo_git_domain::diff::FileDiff;
use owo_git_domain::status::Status;
use owo_git_engine::git::Operation;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/status", get(status))
        .route("/projects/{id}/diff", get(diff))
        .route("/projects/{id}/stage", post(stage))
        .route("/projects/{id}/unstage", post(unstage))
        .route("/projects/{id}/hunk", post(hunk))
        .route("/projects/{id}/discard", post(discard))
        .route("/projects/{id}/commits", post(commit))
}

#[derive(Serialize)]
struct RepositoryState {
    #[serde(flatten)]
    status: Status,
    operation: Option<Operation>,
}

async fn status(State(app): State<App>, Path(id): Path<String>) -> Reply<RepositoryState> {
    let git = app.workspace.git(&id)?;
    let (status, operation) = tokio::try_join!(git.status(), git.operation())?;
    reply(RepositoryState { status, operation })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiffQuery {
    path: String,
    #[serde(default)]
    staged: bool,
    #[serde(default)]
    untracked: bool,
}

async fn diff(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<DiffQuery>,
) -> Reply<FileDiff> {
    let git = app.workspace.git(&id)?;
    let diff = git.file_diff(&query.path, query.staged, query.untracked);
    reply(diff.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Paths {
    paths: Vec<String>,
}

async fn stage(State(app): State<App>, Path(id): Path<String>, Json(body): Json<Paths>) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.stage(&body.paths).await?;
    DONE
}

async fn unstage(State(app): State<App>, Path(id): Path<String>, Json(body): Json<Paths>) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.unstage(&body.paths).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HunkRequest {
    path: String,
    fingerprint: String,
    /// The hunk is staged and goes back.
    unstage: bool,
}

async fn hunk(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<HunkRequest>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.apply_hunk(&body.path, &body.fingerprint, body.unstage)
        .await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiscardRequest {
    tracked: Vec<String>,
    untracked: Vec<String>,
}

async fn discard(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<DiscardRequest>,
) -> Reply<Value> {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    let folder = git.discard(&body.tracked, &body.untracked).await?;
    reply(json!({ "moved_to": folder }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommitRequest {
    message: String,
    #[serde(default)]
    amend: bool,
}

async fn commit(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<CommitRequest>,
) -> Reply<Value> {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    let commit = git.commit(&body.message, body.amend).await?;
    reply(json!({ "id": commit }))
}
