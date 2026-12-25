//! Repositories inside of a project, each at the commit that the project notes.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use owo_git_engine::workspace::{SubmoduleView, Turn, Updated, Walk, Wanted, Way};
use serde::Deserialize;

use super::{App, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/submodules", get(list))
        .route("/projects/{id}/submodules/update", post(update))
        .route("/projects/{id}/submodules/turns", get(turns))
        .route("/projects/{id}/submodules/commits", get(commits))
}

async fn list(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<SubmoduleView>> {
    reply(app.workspace.submodules(&id).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateRequest {
    submodules: Vec<Wanted>,
}

async fn update(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<UpdateRequest>,
) -> Reply<Vec<Updated>> {
    reply(
        app.workspace
            .update_submodules(&id, &body.submodules)
            .await?,
    )
}

/// What a commit would move away from newer commits.
async fn turns(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<Turn>> {
    reply(app.workspace.turns(&id).await?)
}

/// What lies between two commits of a submodule.
async fn commits(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(way): Query<Way>,
) -> Reply<Walk> {
    reply(app.workspace.submodule_walk(&id, &way).await?)
}
