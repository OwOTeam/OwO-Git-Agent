//! Prepares and sends feedback for OwO! Git Agent itself.

use axum::Router;
use axum::extract::State;
use axum::routing::{get, post};
use owo_git_domain::feedback::{Draft, Issue, Platform};
use owo_git_engine::EngineError;
use owo_git_engine::workspace::{FEEDBACK_PLATFORM, preview_feedback};
use serde::{Deserialize, Serialize};

use super::{ApiError, App, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/feedback", get(platform).post(publish))
        .route("/feedback/preview", post(preview))
}

async fn platform() -> Reply<Platform> {
    reply(FEEDBACK_PLATFORM)
}

fn read<T>(body: Result<Json<T>, ApiError>) -> Result<T, EngineError> {
    // A JSON rejection can quote untrusted values or field names.
    body.map(|Json(body)| body)
        .map_err(|_| EngineError::code("bad_request"))
}

async fn preview(body: Result<Json<Draft>, ApiError>) -> Reply<Issue> {
    reply(preview_feedback(&read(body)?)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submission {
    draft: Draft,
    login: String,
}

#[derive(Serialize)]
struct Published {
    url: String,
}

async fn publish(
    State(app): State<App>,
    body: Result<Json<Submission>, ApiError>,
) -> Reply<Published> {
    let body = read(body)?;
    let url = app
        .workspace
        .publish_feedback(&body.draft, &body.login)
        .await?;
    reply(Published { url })
}
