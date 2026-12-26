//! Tasks of the board in a to-do list of the project: what would be written,
//! writing it, and committing the file (ADR-0035).

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use owo_git_domain::leaks::Reach;
use owo_git_engine::workspace::{TaskPlan, TaskWish, WrittenTasks};
use serde::Deserialize;
use serde_json::{Value, json};

use super::forecast::Seen;
use super::numbering::SeenBoard;
use super::{App, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/board/tasks", post(write))
        .route("/projects/{id}/board/tasks/preview", post(preview))
        .route("/projects/{id}/board/files/commit", post(commit))
        .route("/projects/{id}/readers", get(readers))
}

async fn preview(
    State(app): State<App>,
    Path(id): Path<String>,
    SeenBoard(seen): SeenBoard,
    Json(wish): Json<TaskWish>,
) -> Reply<TaskPlan> {
    let wish = TaskWish { seen, ..wish };
    reply(app.workspace.plan_tasks(&id, &wish).await?)
}

async fn write(
    State(app): State<App>,
    Path(id): Path<String>,
    SeenBoard(seen): SeenBoard,
    Json(wish): Json<TaskWish>,
) -> Reply<WrittenTasks> {
    let wish = TaskWish { seen, ..wish };
    reply(app.workspace.write_tasks(&id, &wish).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileCommit {
    path: String,
    message: String,
    /// Secrets the user has seen and accepted.
    #[serde(default)]
    accepted: Vec<String>,
}

async fn commit(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<FileCommit>,
) -> Reply<Value> {
    let FileCommit {
        path,
        message,
        accepted,
    } = body;
    let workspace = &app.workspace;
    let commit = workspace.commit_list(&id, &path, &message, &accepted, seen.state());
    reply(json!({ "id": commit.await? }))
}

async fn readers(State(app): State<App>, Path(id): Path<String>) -> Reply<Reach> {
    reply(app.workspace.readers(&id).await?)
}
