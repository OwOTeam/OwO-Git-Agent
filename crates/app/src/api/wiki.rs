//! Files of a project and the pages of its wiki.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use owo_git_engine::workspace::{WikiPlace, WikiView};
use serde::Deserialize;
use serde_json::{Value, json};

use super::forecast::Seen;
use super::{ApiError, App, DONE, Done, Json, Reply, reply};

/// A tree with more files than this would not be usable anyway.
const MOST_FILES: usize = 50_000;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/files", get(files))
        .route("/projects/{id}/wiki", get(read))
        .route("/projects/{id}/wiki/file", get(file))
        .route("/projects/{id}/wiki/pages", post(create).put(save))
        .route("/projects/{id}/wiki/pages/rename", post(rename))
        .route("/projects/{id}/wiki/pages/delete", post(delete_page))
        .route("/projects/{id}/wiki/commit", post(commit))
        .route("/projects/{id}/wiki/sync", post(sync))
}

async fn files(State(app): State<App>, Path(id): Path<String>) -> Reply<Value> {
    let (files, truncated) = app.workspace.git(&id)?.files("", MOST_FILES).await?;
    reply(json!({ "files": files, "truncated": truncated }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Where {
    place: WikiPlace,
}

async fn read(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(at): Query<Where>,
) -> Reply<WikiView> {
    reply(app.workspace.wiki(&id, at.place).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileAt {
    place: WikiPlace,
    path: String,
}

/// Raw bytes without a type, like `/content`.
async fn file(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(at): Query<FileAt>,
) -> Result<impl IntoResponse, ApiError> {
    let content = app.workspace.wiki_file(&id, at.place, &at.path).await?;
    let kind = [(header::CONTENT_TYPE, "application/octet-stream")];
    Ok((StatusCode::OK, kind, content))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewPage {
    place: WikiPlace,
    name: String,
    text: String,
}

async fn create(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(page): Json<NewPage>,
) -> Reply<Value> {
    let made = app
        .workspace
        .create_page(&id, page.place, &page.name, &page.text)
        .await?;
    reply(json!({ "path": made }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PageLines {
    place: WikiPlace,
    path: String,
    /// The whole page as the user saw it.
    old: Vec<String>,
    new: Vec<String>,
}

async fn save(State(app): State<App>, Path(id): Path<String>, Json(page): Json<PageLines>) -> Done {
    app.workspace
        .save_page(&id, page.place, &page.path, &page.old, &page.new)
        .await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewName {
    place: WikiPlace,
    path: String,
    name: String,
}

async fn rename(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(page): Json<NewName>,
) -> Reply<Value> {
    let path = app
        .workspace
        .rename_page(&id, page.place, &page.path, &page.name)
        .await?;
    reply(json!({ "path": path }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SeenPage {
    place: WikiPlace,
    path: String,
    text: String,
}

async fn delete_page(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(page): Json<SeenPage>,
) -> Done {
    app.workspace
        .delete_page(&id, page.place, &page.path, &page.text)
        .await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WikiCommit {
    place: WikiPlace,
    message: String,
    #[serde(default)]
    accepted: Vec<String>,
}

async fn commit(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<WikiCommit>,
) -> Reply<Value> {
    let WikiCommit {
        place,
        message,
        accepted,
    } = body;
    let workspace = &app.workspace;
    let commit = workspace.commit_wiki(&id, place, &message, &accepted, seen.state());
    reply(json!({ "id": commit.await? }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WikiSync {
    #[serde(default)]
    accepted: Vec<String>,
}

async fn sync(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<WikiSync>,
) -> Done {
    let done = app.workspace.sync_wiki(&id, &body.accepted, seen.state());
    done.await?;
    DONE
}
