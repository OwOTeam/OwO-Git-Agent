//! Conversations behind the cards of the board: reading and reopening.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use owo_git_domain::board::Agent;
use owo_git_engine::talks::Source;
use owo_git_engine::workspace::TalkPage;
use serde::Deserialize;

use super::{App, DONE, Done, Reply, reply};

const PAGE: usize = 40;
const MAX_PAGE: usize = 200;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/talk-sources", get(sources))
        .route("/projects/{id}/board/talks/{agent}/{talk}", get(read))
        .route("/projects/{id}/board/talks/{agent}/{talk}/open", post(open))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    /// Messages before this one. Without it, the latest ones.
    before: Option<usize>,
    limit: Option<usize>,
}

async fn sources(State(app): State<App>) -> Reply<Vec<Source>> {
    reply(app.workspace.talk_sources().await?)
}

async fn read(
    State(app): State<App>,
    Path((id, agent, talk)): Path<(String, Agent, String)>,
    Query(part): Query<Part>,
) -> Reply<TalkPage> {
    let limit = part.limit.unwrap_or(PAGE).clamp(1, MAX_PAGE);
    let page = app
        .workspace
        .read_talk(&id, agent, &talk, part.before, limit);
    reply(page.await?)
}

async fn open(
    State(app): State<App>,
    Path((id, agent, talk)): Path<(String, Agent, String)>,
) -> Done {
    app.workspace.open_talk(&id, agent, &talk).await?;
    DONE
}
