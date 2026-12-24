//! What looks like a secret before a commit or a push. Answers never hold one.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use owo_git_engine::git::Hook;
use owo_git_engine::workspace::{Before, Mark, Screening};
use serde::Deserialize;

use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/secrets/check", post(check))
        .route("/projects/{id}/secrets/marks", get(marks).post(mark))
        .route("/projects/{id}/secrets/marks/remove", post(unmark))
        .route("/projects/{id}/secrets/hook", get(hook).put(set_hook))
}

/// Only reads. Commits and pushes check again themselves.
async fn check(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(before): Json<Before>,
) -> Reply<Screening> {
    reply(app.workspace.look_for_secrets(&id, &before).await?)
}

async fn marks(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<Mark>> {
    reply(app.workspace.not_secret(&id)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewMarks {
    marks: Vec<Mark>,
}

async fn mark(State(app): State<App>, Path(id): Path<String>, Json(body): Json<NewMarks>) -> Done {
    app.workspace.mark_not_secret(&id, body.marks).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ids {
    ids: Vec<String>,
}

async fn unmark(State(app): State<App>, Path(id): Path<String>, Json(body): Json<Ids>) -> Done {
    app.workspace.mark_secret_again(&id, &body.ids).await?;
    DONE
}

async fn hook(State(app): State<App>, Path(id): Path<String>) -> Reply<Hook> {
    reply(app.workspace.git(&id)?.hook().await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HookRequest {
    on: bool,
}

async fn set_hook(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<HookRequest>,
) -> Reply<Hook> {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    let program = std::env::current_exe().map_err(owo_git_engine::EngineError::from)?;
    reply(git.set_hook(body.on.then_some(program.as_path())).await?)
}
