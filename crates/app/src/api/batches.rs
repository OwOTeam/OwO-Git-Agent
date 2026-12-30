//! Several pieces of work that begin one after the other.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use owo_git_domain::batch::Draft;
use owo_git_engine::workspace::{BatchChange, BatchStart, BatchView};
use serde::Deserialize;

use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/batches", get(list).post(create))
        .route("/projects/{id}/batches/{batch}", put(change).delete(remove))
        .route("/projects/{id}/batches/{batch}/start", post(start))
        .route("/projects/{id}/batches/{batch}/stop", post(stop))
}

type Place = Path<(String, String)>;

async fn list(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<BatchView>> {
    reply(app.workspace.batches(&id).await?)
}

async fn create(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(draft): Json<Draft>,
) -> Reply<BatchView> {
    reply(app.workspace.new_batch(&id, draft).await?)
}

async fn change(
    State(app): State<App>,
    Path((id, batch)): Place,
    Json(change): Json<BatchChange>,
) -> Reply<BatchView> {
    reply(app.workspace.change_batch(&id, &batch, change).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seen {
    version: u64,
}

async fn remove(
    State(app): State<App>,
    Path((id, batch)): Place,
    Query(seen): Query<Seen>,
) -> Done {
    app.workspace.remove_batch(&id, &batch, seen.version)?;
    DONE
}

async fn start(
    State(app): State<App>,
    Path((id, batch)): Place,
    Json(wish): Json<BatchStart>,
) -> Reply<BatchView> {
    reply(app.workspace.start_batch(&id, &batch, wish).await?)
}

async fn stop(State(app): State<App>, Path((id, batch)): Place) -> Reply<BatchView> {
    reply(app.workspace.stop_batch(&id, &batch).await?)
}
