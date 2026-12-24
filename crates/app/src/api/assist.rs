//! AI features. Each answer is a stream, see `stream.rs`.

use axum::extract::{Path, State};
use axum::response::Response;
use axum::routing::post;
use axum::{Extension, Router};
use owo_git_domain::chat::Consent;
use owo_git_domain::model::Language;
use owo_git_engine::workspace::Rewriting;
use serde::Deserialize;

use super::stream::stream;
use super::{App, DONE, Done, Json};
use crate::trace::TraceId;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/assist/commit-message", post(commit_message))
        .route("/projects/{id}/assist/conflict", post(conflict))
        .route("/projects/{id}/assist/integration", post(integration))
        .route("/projects/{id}/assist/chat", post(chat))
        .route("/projects/{id}/assist/rewrite", post(rewrite))
        .route("/chat-questions/{question}", post(answer))
}

async fn rewrite(
    State(app): State<App>,
    Path(id): Path<String>,
    Extension(trace): Extension<TraceId>,
    Json(body): Json<Rewriting>,
) -> Response {
    stream(app.answers.clone(), trace, async move |progress| {
        app.workspace.rewrite(&id, body, &progress).await
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    consent: Consent,
}

/// The model asked something while it was writing its answer.
async fn answer(
    State(app): State<App>,
    Path(question): Path<String>,
    Json(body): Json<Answer>,
) -> Done {
    app.workspace.answer_chat(&question, body.consent)?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MessageRequest {
    language: Language,
}

async fn commit_message(
    State(app): State<App>,
    Path(id): Path<String>,
    Extension(trace): Extension<TraceId>,
    Json(body): Json<MessageRequest>,
) -> Response {
    stream(app.answers.clone(), trace, async move |progress| {
        let message = app
            .workspace
            .write_commit_message(&id, body.language, &progress);
        message.await
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConflictRequest {
    path: String,
    language: Language,
}

async fn conflict(
    State(app): State<App>,
    Path(id): Path<String>,
    Extension(trace): Extension<TraceId>,
    Json(body): Json<ConflictRequest>,
) -> Response {
    stream(app.answers.clone(), trace, async move |progress| {
        let suggestion =
            app.workspace
                .suggest_resolution(&id, &body.path, body.language, &progress);
        suggestion.await
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IntegrationRequest {
    source: String,
    language: Language,
}

async fn integration(
    State(app): State<App>,
    Path(id): Path<String>,
    Extension(trace): Extension<TraceId>,
    Json(body): Json<IntegrationRequest>,
) -> Response {
    stream(app.answers.clone(), trace, async move |progress| {
        let explanation =
            app.workspace
                .explain_integration(&id, &body.source, body.language, &progress);
        explanation.await
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChatRequest {
    /// The conversation it belongs to. Without it, a new one begins.
    chat: Option<String>,
    text: String,
    language: Language,
}

async fn chat(
    State(app): State<App>,
    Path(id): Path<String>,
    Extension(trace): Extension<TraceId>,
    Json(body): Json<ChatRequest>,
) -> Response {
    stream(app.answers.clone(), trace, async move |progress| {
        let chat = body.chat.as_deref();
        app.workspace
            .ask_about(&id, chat, &body.text, body.language, &progress)
            .await
    })
}
