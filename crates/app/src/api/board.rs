//! The board of a project. Rules: `docs/DESIGN.md`, section 5.9.

use std::collections::BTreeMap;

use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::routing::{delete, get, post, put};
use axum::{Extension, Router};
use owo_git_domain::board::Stage;
use owo_git_domain::board::lookup::Hit;
use owo_git_domain::model::Language;
use owo_git_engine::workspace::BoardView;
use serde::Deserialize;

use super::stream::stream;
use super::{App, Json, Reply, reply};
use crate::trace::TraceId;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/board", get(show))
        .route("/projects/{id}/board/scan", post(scan))
        .route("/projects/{id}/board/lookup", get(look_up))
        .route("/projects/{id}/board/cards", post(add))
        .route(
            "/projects/{id}/board/cards/{card}",
            put(change).delete(remove),
        )
        .route("/projects/{id}/board/cards/{card}/tick", put(tick))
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
struct Words {
    title: String,
    note: String,
    stage: Stage,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    title: String,
    note: String,
    stage: Stage,
    /// Back above the columns, whatever the stage.
    #[serde(default)]
    unsorted: bool,
}

async fn add(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Words>,
) -> Reply<BoardView> {
    reply(
        app.workspace
            .add_card(&id, &body.title, &body.note, body.stage)?,
    )
}

async fn change(
    State(app): State<App>,
    Path((id, card)): Path<(String, String)>,
    Json(body): Json<Change>,
) -> Reply<BoardView> {
    let workspace = &app.workspace;
    reply(workspace.change_card(
        &id,
        &card,
        &body.title,
        &body.note,
        body.stage,
        body.unsorted,
    )?)
}

async fn remove(
    State(app): State<App>,
    Path((id, card)): Path<(String, String)>,
) -> Reply<BoardView> {
    reply(app.workspace.remove_card(&id, &card)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tick {
    ticked: bool,
}

/// Changes one box in a file of the project.
async fn tick(
    State(app): State<App>,
    Path((id, card)): Path<(String, String)>,
    Json(body): Json<Tick>,
) -> Reply<BoardView> {
    reply(app.workspace.tick_card(&id, &card, body.ticked).await?)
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
