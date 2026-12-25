//! What agents do in a project.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::get;
use owo_git_domain::board::Agent;
use owo_git_engine::workspace::{Lately, Timeline, WorkPage, WorkView};
use serde::Deserialize;

use super::{App, Reply, reply};

const PAGE: usize = 500;
const MAX_PAGE: usize = 5_000;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/board/work", get(list))
        .route("/projects/{id}/board/work/{agent}/{actor}", get(read))
        .route("/projects/{id}/board/timeline", get(timeline))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Which {
    #[serde(default)]
    lately: Lately,
}

async fn list(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(which): Query<Which>,
) -> Reply<WorkView> {
    reply(app.workspace.work(&id, which.lately).await?)
}

async fn timeline(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(which): Query<Which>,
) -> Reply<Timeline> {
    reply(app.workspace.timeline(&id, which.lately).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    /// Only what happened or ended after this moment, and what still runs.
    since: Option<String>,
    limit: Option<usize>,
}

async fn read(
    State(app): State<App>,
    Path((id, agent, actor)): Path<(String, Agent, String)>,
    Query(part): Query<Part>,
) -> Reply<WorkPage> {
    let limit = part.limit.unwrap_or(PAGE).clamp(1, MAX_PAGE);
    let since = part.since.as_deref();
    let page = app.workspace.work_of(&id, agent, &actor, since, limit);
    reply(page.await?)
}
