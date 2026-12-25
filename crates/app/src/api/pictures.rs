//! Pictures from the internet that a document mentions.

use axum::Router;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde::Deserialize;

use super::{ApiError, App};

pub fn routes() -> Router<App> {
    Router::new().route("/online-picture", get(picture))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PictureQuery {
    address: String,
}

async fn picture(
    State(app): State<App>,
    Query(query): Query<PictureQuery>,
) -> Result<Response, ApiError> {
    let picture = app.workspace.online_picture(&query.address).await?;
    let headers = [
        (header::CONTENT_TYPE, picture.media_type),
        // The browser would write it to the disk.
        (header::CACHE_CONTROL, "no-store"),
    ];
    Ok((headers, picture.bytes.clone()).into_response())
}
