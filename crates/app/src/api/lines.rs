//! Lines in files of the project: ticking a box and writing labels. A request
//! says which line the user has seen, and not which card. Rules:
//! `docs/DESIGN.md`, section 5.107.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{post, put};
use owo_git_domain::board::lines::SeenLine;
use owo_git_engine::workspace::{LabelChange, WrittenLine};
use serde::Deserialize;

use super::{App, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/board/lines/tick", put(tick))
        .route("/projects/{id}/board/lines/labels", put(label))
        .route("/projects/{id}/board/lines/labels/preview", post(preview))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tick {
    line: SeenLine,
    ticked: bool,
}

async fn tick(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Tick>,
) -> Reply<WrittenLine> {
    let written = app.workspace.tick_line(&id, &body.line, body.ticked);
    reply(written.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Label {
    line: SeenLine,
    labels: Vec<String>,
}

async fn preview(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Label>,
) -> Reply<LabelChange> {
    let change = app.workspace.plan_labels(&id, &body.line, &body.labels);
    reply(change.await?)
}

async fn label(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Label>,
) -> Reply<WrittenLine> {
    let written = app.workspace.write_labels(&id, &body.line, &body.labels);
    reply(written.await?)
}
