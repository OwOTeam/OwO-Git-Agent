//! Earlier conversations with the model about a project.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::get;
use owo_git_engine::workspace::{ChatSummary, ChatView};
use serde::Deserialize;

use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/chats", get(list))
        .route(
            "/projects/{id}/chats/{chat}",
            get(read).put(change).delete(remove),
        )
}

async fn list(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<ChatSummary>> {
    reply(app.workspace.chats(&id)?)
}

async fn read(State(app): State<App>, Path((id, chat)): Path<(String, String)>) -> Reply<ChatView> {
    reply(app.workspace.chat_view(&id, &chat)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    title: String,
    archived: bool,
}

async fn change(
    State(app): State<App>,
    Path((id, chat)): Path<(String, String)>,
    Json(body): Json<Change>,
) -> Reply<ChatSummary> {
    reply(
        app.workspace
            .change_chat(&id, &chat, &body.title, body.archived)?,
    )
}

async fn remove(State(app): State<App>, Path((id, chat)): Path<(String, String)>) -> Done {
    app.workspace.remove_chat(&id, &chat)?;
    DONE
}
