//! Accounts and servers behind the AI features: ChatGPT, and the MCP servers
//! the user has added.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use owo_git_engine::mcp::RemoteTool;
use owo_git_engine::workspace::{ChatGptView, ContextLimit, NewServer, ServerChange, ServerView};
use serde::{Deserialize, Serialize};

use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/projects/{id}/chat-context-limit",
            get(context_limit).put(set_context_limit),
        )
        .route("/chatgpt", get(chatgpt).delete(sign_out))
        .route("/chatgpt/sign-in", post(sign_in).delete(cancel))
        .route("/mcp-servers", get(servers).post(add))
        .route("/mcp-servers/{server}", put(change).delete(remove))
        .route("/mcp-servers/{server}/test", post(test).delete(stop))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Model {
    provider: String,
    model: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Limit {
    provider: String,
    model: String,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    limit: Option<u32>,
}

async fn context_limit(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(model): Query<Model>,
) -> Reply<ContextLimit> {
    reply(
        app.workspace
            .chat_context_limit(&id, &model.provider, &model.model)
            .await?,
    )
}

async fn set_context_limit(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(choice): Json<Limit>,
) -> Reply<ContextLimit> {
    reply(
        app.workspace
            .set_chat_context_limit(&id, &choice.provider, &choice.model, choice.limit)
            .await?,
    )
}

async fn chatgpt(State(app): State<App>) -> Reply<ChatGptView> {
    reply(app.workspace.chatgpt().await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignIn {
    /// Another account than the last one.
    #[serde(default)]
    other: bool,
}

#[derive(Serialize)]
struct Page {
    url: String,
}

async fn sign_in(State(app): State<App>, Json(body): Json<SignIn>) -> Reply<Page> {
    let url = app.workspace.chatgpt_sign_in(body.other).await?;
    reply(Page { url })
}

async fn cancel(State(app): State<App>) -> Done {
    app.workspace.chatgpt_cancel();
    DONE
}

#[derive(Serialize)]
struct Ended {
    /// OpenAI has confirmed it. Here it has ended in any case.
    everywhere: bool,
}

async fn sign_out(State(app): State<App>) -> Reply<Ended> {
    let everywhere = app.workspace.chatgpt_sign_out().await?;
    reply(Ended { everywhere })
}

async fn servers(State(app): State<App>) -> Reply<Vec<ServerView>> {
    reply(app.workspace.tool_servers().await)
}

async fn add(State(app): State<App>, Json(new): Json<NewServer>) -> Reply<ServerView> {
    reply(app.workspace.add_tool_server(new).await?)
}

async fn change(
    State(app): State<App>,
    Path(server): Path<String>,
    Json(change): Json<ServerChange>,
) -> Reply<ServerView> {
    reply(app.workspace.change_tool_server(&server, change).await?)
}

async fn remove(State(app): State<App>, Path(server): Path<String>) -> Done {
    app.workspace.remove_tool_server(&server).await?;
    DONE
}

async fn test(State(app): State<App>, Path(server): Path<String>) -> Reply<Vec<RemoteTool>> {
    reply(app.workspace.test_tool_server(&server).await?)
}

/// Also while the first start is still downloading.
async fn stop(State(app): State<App>, Path(server): Path<String>) -> Done {
    app.workspace.stop_tool_server(&server)?;
    DONE
}
