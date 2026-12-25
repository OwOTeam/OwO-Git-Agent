//! Folders without Git, and their way to the first commit.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use owo_git_domain::model::RepoEntry;
use owo_git_engine::store::typed_folder;
use owo_git_engine::workspace::{Outlook, Preparation};
use serde::Deserialize;

use super::{App, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/takeover", post(take_over))
        .route("/takeover/look", post(look))
        .route("/projects/{id}/first-commit", get(prepare))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LookRequest {
    folder: String,
}

/// Changes nothing.
async fn look(State(app): State<App>, Json(body): Json<LookRequest>) -> Reply<Outlook> {
    let folder = typed_folder(&body.folder);
    reply(app.workspace.look_at_folder(&folder).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TakeoverRequest {
    folder: String,
    branch: String,
}

async fn take_over(State(app): State<App>, Json(body): Json<TakeoverRequest>) -> Reply<RepoEntry> {
    let folder = typed_folder(&body.folder);
    reply(app.workspace.take_over(&folder, &body.branch).await?)
}

async fn prepare(State(app): State<App>, Path(id): Path<String>) -> Reply<Preparation> {
    reply(app.workspace.prepare_commit(&id).await?)
}
