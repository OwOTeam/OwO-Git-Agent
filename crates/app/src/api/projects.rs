//! The project list.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{get, post, put};
use owo_git_domain::model::RepoEntry;
use owo_git_engine::EngineError;
use owo_git_engine::ai::find_provider;
use owo_git_engine::store::{
    Dropped, sublime_merge_projects, sublime_session_exists, typed_folder,
};
use owo_git_engine::workspace::{AddResult, Candidate, Place, ProjectStanding, RepoSummary};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects", get(list).post(add))
        .route("/projects/summaries", get(summaries))
        .route("/projects/standings", get(standings))
        .route("/projects/restore", post(restore))
        .route("/projects/{id}", put(update).delete(remove))
        .route("/projects/{id}/folder", post(open_folder))
        .route("/discover/folder", post(scan))
        .route("/discover/dropped", post(dropped))
        .route("/discover/sublime-merge", get(sublime))
}

async fn list(State(app): State<App>) -> Reply<Value> {
    reply(json!({
        "projects": app.workspace.repos(),
        "trees": app.workspace.all_trees(),
        "parts": app.workspace.parts(),
        "sublime_merge": sublime_session_exists(),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddRequest {
    paths: Vec<String>,
}

async fn add(State(app): State<App>, Json(body): Json<AddRequest>) -> Reply<Vec<AddResult>> {
    reply(app.workspace.add_many(&body.paths).await)
}

async fn summaries(State(app): State<App>) -> Reply<Vec<RepoSummary>> {
    reply(app.workspace.summaries().await)
}

async fn standings(State(app): State<App>) -> Reply<Vec<ProjectStanding>> {
    reply(app.workspace.standings().await?)
}

async fn restore(State(app): State<App>, Json(entry): Json<RepoEntry>) -> Reply<RepoEntry> {
    reply(app.workspace.restore(entry)?)
}

/// Name, group, pin, permissions for AI and model. The path is fixed.
async fn update(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(entry): Json<RepoEntry>,
) -> Reply<RepoEntry> {
    let known = app.workspace.repo(&id)?;
    if entry.id != known.id || entry.path != known.path || entry.name.trim().is_empty() {
        return Err(EngineError::code("bad_request").into());
    }
    if let Some(choice) = &entry.chat_model
        && find_provider(&choice.provider).is_none()
    {
        return Err(EngineError::new("unknown_provider", &choice.provider).into());
    }
    reply(app.workspace.update(entry)?)
}

async fn remove(State(app): State<App>, Path(id): Path<String>) -> Reply<RepoEntry> {
    reply(app.workspace.remove(&id)?)
}

async fn open_folder(State(app): State<App>, Path(id): Path<String>) -> Done {
    let repo = app.workspace.repo(&id)?;
    open::that_detached(repo.path)
        .map_err(|error| EngineError::new("io_failed", error.to_string()))?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScanRequest {
    folder: String,
}

async fn scan(State(app): State<App>, Json(body): Json<ScanRequest>) -> Reply<Vec<Candidate>> {
    let folder = typed_folder(&body.folder);
    if !folder.is_absolute() || !folder.is_dir() {
        let folder = folder.display().to_string();
        return Err(EngineError::new("folder_missing", folder).into());
    }
    reply(app.workspace.find_in_folder(folder).await?)
}

async fn dropped(State(app): State<App>, Json(body): Json<Dropped>) -> Reply<Vec<Place>> {
    reply(app.workspace.find_dropped(body).await?)
}

async fn sublime(State(app): State<App>) -> Reply<Value> {
    let list = sublime_merge_projects()?;
    reply(json!({
        "projects": app.workspace.candidates(list.there),
        "missing": list.missing,
    }))
}
