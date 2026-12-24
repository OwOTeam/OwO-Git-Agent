//! Commands that move or rebuild commits.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use owo_git_domain::tidy::TidyStep;
use owo_git_engine::git::{ResetMode, Unpublished};
use serde::Deserialize;
use serde_json::Value;

use super::forecast::Seen;
use super::integration::result_reply;
use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/pick", post(pick))
        .route("/projects/{id}/revert", post(revert))
        .route("/projects/{id}/reset", post(reset))
        .route("/projects/{id}/tidy", get(unpublished).post(tidy))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct One {
    commit: String,
}

async fn pick(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<One>,
) -> Reply<Value> {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.is_still(seen.state()).await?;
    result_reply(git.pick(&body.commit).await?)
}

async fn revert(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<One>,
) -> Reply<Value> {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.is_still(seen.state()).await?;
    result_reply(git.revert(&body.commit).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reset {
    commit: String,
    mode: ResetMode,
}

async fn reset(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<Reset>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.is_still(seen.state()).await?;
    git.reset(&body.commit, body.mode).await?;
    DONE
}

async fn unpublished(State(app): State<App>, Path(id): Path<String>) -> Reply<Unpublished> {
    reply(app.workspace.git(&id)?.unpublished().await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tidy {
    /// Commit the list was made for.
    head: String,
    /// Oldest first.
    steps: Vec<TidyStep>,
    #[serde(default)]
    autostash: bool,
}

async fn tidy(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<Tidy>,
) -> Reply<Value> {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.is_still(seen.state()).await?;
    result_reply(git.tidy(&body.head, &body.steps, body.autostash).await?)
}
