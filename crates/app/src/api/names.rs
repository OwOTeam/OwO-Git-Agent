//! Titles by a model: first what it would send and cost, then the proposals,
//! and only what the user agreed to is taken over.

use axum::extract::{Path, State};
use axum::response::Response;
use axum::routing::{post, put};
use axum::{Extension, Router};
use owo_git_domain::board::naming::Named;
use owo_git_domain::model::Language;
use owo_git_engine::workspace::{BoardView, NamingCost};
use serde::Deserialize;

use super::stream::stream;
use super::{App, Json, Reply, reply};
use crate::trace::TraceId;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/board/names", put(name))
        .route("/projects/{id}/board/names/preview", post(preview))
        .route("/projects/{id}/assist/names", post(propose))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Names {
    names: Vec<Named>,
}

async fn name(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Names>,
) -> Reply<BoardView> {
    reply(app.workspace.name_cards(&id, &body.names)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Picked {
    cards: Vec<String>,
    language: Language,
}

async fn preview(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Picked>,
) -> Reply<NamingCost> {
    let cost = app.workspace.plan_names(&id, &body.cards, body.language);
    reply(cost.await?)
}

async fn propose(
    State(app): State<App>,
    Path(id): Path<String>,
    Extension(trace): Extension<TraceId>,
    Json(body): Json<Picked>,
) -> Response {
    stream(app.answers.clone(), trace, async move |progress| {
        let (cards, language) = (&body.cards, body.language);
        let names = app.workspace.propose_names(&id, cards, language, &progress);
        names.await
    })
}
