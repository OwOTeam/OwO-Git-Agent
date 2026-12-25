//! Which packages of other people a project uses.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::get;
use owo_git_domain::packages::Overview;

use super::{App, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new().route("/projects/{id}/packages", get(packages))
}

async fn packages(State(app): State<App>, Path(id): Path<String>) -> Reply<Overview> {
    reply(app.workspace.packages(&id).await?)
}
