//! Conversations behind the cards of the board: reading and reopening.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use owo_git_domain::board::Agent;
use owo_git_domain::board::archived::ArchivedTalk;
use owo_git_domain::board::claim::Known;
use owo_git_engine::error::EngineError;
use owo_git_engine::talks::Source;
use owo_git_engine::workspace::{Mention, TalkPage};
use serde::Deserialize;

use super::{App, DONE, Done, Json, Reply, reply};

const PAGE: usize = 40;
const MAX_PAGE: usize = 200;
const MAX_WORDS: usize = 12;
const MAX_SEARCH: usize = 400;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/talk-sources", get(sources))
        .route("/projects/{id}/board/mentions", get(search))
        .route("/projects/{id}/board/talks", get(list))
        .route("/projects/{id}/board/archive", get(archive).put(put_away))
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

async fn list(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<Known>> {
    reply(app.workspace.known_talks(&id)?)
}

async fn archive(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<ArchivedTalk>> {
    reply(app.workspace.archive(&id).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PutAway {
    talks: Vec<String>,
    /// Without it, they are taken out.
    archived: bool,
}

/// Only this program notes it, never the agents or the desktop app.
async fn put_away(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<PutAway>,
) -> Reply<Vec<ArchivedTalk>> {
    let archive = app.workspace.archive_talks(&id, &body.talks, body.archived);
    reply(archive.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    /// One on each line. All of them have to be said.
    words: String,
}

async fn search(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<Search>,
) -> Reply<Vec<Mention>> {
    let words = query.words.lines().map(str::trim);
    let words: Vec<String> = words
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect();
    if words.is_empty() || words.len() > MAX_WORDS || query.words.len() > MAX_SEARCH {
        return Err(EngineError::code("bad_request").into());
    }
    reply(app.workspace.mentions(&id, &words).await?)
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
