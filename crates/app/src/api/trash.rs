//! The trash of the board. Deleting takes two requests: the first says what
//! would happen, the second does it. Rules: ADR-0034.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{post, put};
use owo_git_engine::talks::Removal;
use owo_git_engine::workspace::{BoardView, RemovedTalks, SeenTalk};
use serde::Deserialize;

use super::{App, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/board/trash", put(put_back))
        .route("/projects/{id}/board/trash/told", put(told))
        .route("/projects/{id}/board/trash/move", post(bin))
        .route("/projects/{id}/board/trash/preview", post(preview))
        .route("/projects/{id}/board/trash/delete", post(delete))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PutBack {
    talks: Vec<String>,
    /// Without it, the rules decide again.
    back: bool,
}

async fn put_back(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<PutBack>,
) -> Reply<BoardView> {
    let board = app.workspace.put_talks_back(&id, &body.talks, body.back);
    reply(board.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chosen {
    talks: Vec<String>,
}

/// No file changes, and `put_back` undoes it.
async fn bin(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Chosen>,
) -> Reply<BoardView> {
    reply(app.workspace.bin_talks(&id, &body.talks).await?)
}

/// The user has heard that these are in the trash, or back from there. It
/// changes nothing else.
async fn told(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Chosen>,
) -> Reply<BoardView> {
    reply(app.workspace.tell_trash(&id, &body.talks)?)
}

async fn preview(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Chosen>,
) -> Reply<Vec<Removal>> {
    reply(app.workspace.plan_removal(&id, &body.talks).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seen {
    talks: Vec<SeenTalk>,
}

async fn delete(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Seen>,
) -> Reply<RemovedTalks> {
    reply(app.workspace.remove_talks(&id, &body.talks).await?)
}
