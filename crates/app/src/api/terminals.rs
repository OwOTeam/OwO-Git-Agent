//! Shells in the folder of a project. Whoever may call this may run any
//! command, so it depends on the sign-in like everything else (ADR-0004).

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, State};
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use owo_git_engine::workspace::{ShellChoices, ShellId, TerminalView};
use serde::Deserialize;
use tokio_stream::wrappers::ReceiverStream;

use super::{ApiError, App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/terminal-shells", get(shells).put(save_shell))
        .route("/projects/{id}/terminals", get(list).post(open))
        .route("/projects/{id}/terminals/{terminal}", delete(close))
        .route("/projects/{id}/terminals/{terminal}/input", post(input))
        .route("/projects/{id}/terminals/{terminal}/size", post(resize))
        .route("/projects/{id}/terminals/{terminal}/output", get(output))
}

async fn shells(State(app): State<App>) -> Reply<ShellChoices> {
    reply(app.workspace.terminal_shells()?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShellSetting {
    // This field is required. null restores the system shell.
    #[serde(deserialize_with = "Deserialize::deserialize")]
    shell: Option<ShellId>,
}

async fn save_shell(
    State(app): State<App>,
    Json(change): Json<ShellSetting>,
) -> Reply<ShellChoices> {
    reply(app.workspace.save_terminal_shell(change.shell)?)
}

async fn list(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<TerminalView>> {
    reply(app.workspace.terminals(&id)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Size {
    columns: u16,
    rows: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    columns: u16,
    rows: u16,
    shell: Option<ShellId>,
}

async fn open(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(open): Json<Open>,
) -> Reply<TerminalView> {
    reply(
        app.workspace
            .open_terminal_with(&id, open.columns, open.rows, open.shell)?,
    )
}

async fn close(State(app): State<App>, Path((id, terminal)): Path<(String, String)>) -> Done {
    app.workspace.close_terminal(&id, &terminal)?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    text: String,
}

async fn input(
    State(app): State<App>,
    Path((id, terminal)): Path<(String, String)>,
    Json(input): Json<Input>,
) -> Done {
    app.workspace.terminal(&id, &terminal)?.write(&input.text)?;
    DONE
}

async fn resize(
    State(app): State<App>,
    Path((id, terminal)): Path<(String, String)>,
    Json(size): Json<Size>,
) -> Done {
    let terminal = app.workspace.terminal(&id, &terminal)?;
    terminal.resize(size.columns, size.rows)?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct From {
    /// Bytes that were read before.
    #[serde(default)]
    from: u64,
}

/// The output as it comes, until the shell ends or the window goes away.
async fn output(
    State(app): State<App>,
    Path((id, terminal)): Path<(String, String)>,
    Query(query): Query<From>,
) -> Result<Response, ApiError> {
    let terminal = app.workspace.terminal(&id, &terminal)?;
    let (sender, receiver) = tokio::sync::mpsc::channel::<Result<Bytes, std::io::Error>>(8);
    tokio::spawn(async move {
        let mut from = query.from;
        while let Some((bytes, end)) = terminal.read(from).await {
            from = end;
            // Nobody listens any more. The shell goes on.
            if sender.send(Ok(bytes.into())).await.is_err() {
                break;
            }
        }
    });
    let body = Body::from_stream(ReceiverStream::new(receiver));
    Ok(([(CONTENT_TYPE, "application/octet-stream")], body).into_response())
}
