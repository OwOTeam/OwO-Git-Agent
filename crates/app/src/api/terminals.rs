//! Shells in the folder of a project. Whoever may call this may run any
//! command, so it depends on the sign-in like everything else (ADR-0004).

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, State};
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use owo_git_engine::workspace::TerminalView;
use serde::Deserialize;
use tokio_stream::wrappers::ReceiverStream;

use super::{ApiError, App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/terminals", get(list).post(open))
        .route("/projects/{id}/terminals/{terminal}", delete(close))
        .route("/projects/{id}/terminals/{terminal}/input", post(input))
        .route("/projects/{id}/terminals/{terminal}/size", post(resize))
        .route("/projects/{id}/terminals/{terminal}/output", get(output))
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

async fn open(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(size): Json<Size>,
) -> Reply<TerminalView> {
    reply(app.workspace.open_terminal(&id, size.columns, size.rows)?)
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
