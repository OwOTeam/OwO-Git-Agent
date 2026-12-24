//! Secrets in what is already committed. Answers never hold one.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, post, put};
use owo_git_domain::leaks::Answer;
use owo_git_domain::model::Language;
use owo_git_engine::github::Protection;
use owo_git_engine::workspace::{Alarm, LeaksView};
use serde::Deserialize;

use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/leaks/check", post(check_all))
        .route("/leaks/alarms", post(alarms))
        .route("/projects/{id}/leaks", get(leaks))
        .route("/projects/{id}/leaks/check", post(check))
        .route("/projects/{id}/leaks/{leak}", put(answer))
        .route("/projects/{id}/github/protection", get(protection))
}

async fn leaks(State(app): State<App>, Path(id): Path<String>) -> Reply<LeaksView> {
    reply(app.workspace.leaks(&id).await?)
}

/// Returns at once. The list says when it is done.
async fn check(State(app): State<App>, Path(id): Path<String>) -> Done {
    app.workspace.repo(&id)?;
    app.workspace.look_back(&id, true);
    DONE
}

async fn check_all(State(app): State<App>) -> Done {
    for repo in app.workspace.repos().iter().rev() {
        app.workspace.look_back(&repo.id, true);
    }
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerRequest {
    answer: Answer,
}

async fn answer(
    State(app): State<App>,
    Path((id, leak)): Path<(String, String)>,
    Json(body): Json<AnswerRequest>,
) -> Done {
    app.workspace.answer_leak(&id, &leak, body.answer).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AlarmRequest {
    language: Language,
}

/// For a window that can show messages of the system. What it takes, it has to
/// show.
async fn alarms(State(app): State<App>, Json(body): Json<AlarmRequest>) -> Reply<Vec<Alarm>> {
    reply(app.workspace.take_alarms(body.language)?)
}

async fn protection(State(app): State<App>, Path(id): Path<String>) -> Reply<Option<Protection>> {
    reply(app.workspace.protection(&id).await?)
}
