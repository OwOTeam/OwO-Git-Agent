//! Signing settings and keys.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use owo_git_engine::workspace::{SigningChange, SigningState};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{App, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/signing", get(read).put(save))
        .route("/signing/keys", post(create_key))
        .route("/signing/keys/{fingerprint}/public", get(public_key))
}

/// Without a project, the settings for all projects.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    project: Option<String>,
}

async fn read(State(app): State<App>, Query(place): Query<Place>) -> Reply<SigningState> {
    reply(app.workspace.signing(place.project.as_deref()).await?)
}

async fn save(
    State(app): State<App>,
    Query(place): Query<Place>,
    Json(change): Json<SigningChange>,
) -> Reply<SigningState> {
    let project = place.project.as_deref();
    reply(app.workspace.save_signing(project, change).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewKey {
    name: String,
    email: String,
    /// GnuPG asks for a passphrase in its own window.
    passphrase: bool,
}

async fn create_key(State(app): State<App>, Json(body): Json<NewKey>) -> Reply<Value> {
    let fingerprint = app
        .workspace
        .create_signing_key(&body.name, &body.email, body.passphrase)
        .await?;
    reply(json!({ "fingerprint": fingerprint }))
}

async fn public_key(State(app): State<App>, Path(fingerprint): Path<String>) -> Reply<Value> {
    let text = app.workspace.public_key(&fingerprint).await?;
    reply(json!({ "public_key": text }))
}
