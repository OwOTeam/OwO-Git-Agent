//! The board of a project. Rules: `docs/DESIGN.md`, section 5.9.

use std::collections::BTreeMap;

use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::routing::{delete, get, post, put};
use axum::{Extension, Router};
use owo_git_domain::board::lookup::Hit;
use owo_git_domain::board::order::Rule;
use owo_git_domain::model::Language;
use owo_git_engine::workspace::BoardView;
use serde::Deserialize;

use super::numbering::SeenBoard;
use super::stream::stream;
use super::{App, Json, Reply, reply};
use crate::trace::TraceId;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/board", get(show))
        .route("/projects/{id}/board/scan", post(scan))
        .route("/projects/{id}/board/lookup", get(look_up))
        .route("/projects/{id}/board/order", put(arrange))
        .route("/projects/{id}/board/summary", delete(forget))
        .route("/projects/{id}/assist/board", post(summarize))
}

async fn show(State(app): State<App>, Path(id): Path<String>) -> Reply<BoardView> {
    reply(app.workspace.board(&id)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scan {
    /// Whether to include the folder above. `None` keeps the last decision.
    above: Option<bool>,
    /// Whether to read single files. The others stay as they are.
    files: Option<BTreeMap<String, bool>>,
}

async fn scan(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Scan>,
) -> Reply<BoardView> {
    let board = app.workspace.scan_board(&id, body.above, body.files);
    reply(board.await?)
}

#[derive(Deserialize)]
struct LookUp {
    text: String,
}

async fn look_up(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<LookUp>,
) -> Reply<Vec<Hit>> {
    reply(app.workspace.look_up(&id, &query.text).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Arrange {
    rule: Rule,
    /// Ids of all cards. Without it, the order of the user stays as it is.
    mine: Option<Vec<String>>,
}

async fn arrange(
    State(app): State<App>,
    Path(id): Path<String>,
    SeenBoard(seen): SeenBoard,
    Json(body): Json<Arrange>,
) -> Reply<BoardView> {
    let Arrange { rule, mine } = body;
    reply(app.workspace.arrange_board(&id, rule, mine, seen)?)
}

async fn forget(State(app): State<App>, Path(id): Path<String>) -> Reply<BoardView> {
    reply(app.workspace.forget_summary(&id)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SummaryRequest {
    language: Language,
}

async fn summarize(
    State(app): State<App>,
    Path(id): Path<String>,
    Extension(trace): Extension<TraceId>,
    Json(body): Json<SummaryRequest>,
) -> Response {
    stream(app.answers.clone(), trace, async move |progress| {
        let board = app.workspace.summarize_board(&id, body.language, &progress);
        board.await
    })
}
