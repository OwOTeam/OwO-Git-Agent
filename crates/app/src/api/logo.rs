//! The picture of a project.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use owo_git_engine::workspace::ProjectLogo;
use serde::Deserialize;

use super::{ApiError, App, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/logo", get(logo))
        .route("/projects/{id}/logo/picture", get(picture))
}

async fn logo(State(app): State<App>, Path(id): Path<String>) -> Reply<ProjectLogo> {
    reply(app.workspace.logo(&id).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PictureQuery {
    path: String,
}

async fn picture(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<PictureQuery>,
) -> Result<Response, ApiError> {
    let picture = app.workspace.logo_picture(&id, &query.path).await?;
    let headers = [(header::CONTENT_TYPE, picture.media_type)];
    Ok((headers, picture.bytes).into_response())
}
