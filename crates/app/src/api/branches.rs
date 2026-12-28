//! Branches, contact with remotes, stashes and backups.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{delete, get, post};
use owo_git_domain::history::Stash;
use owo_git_engine::git::{BackupView, PushMode};
use owo_git_engine::workspace::BranchView;
use serde::Deserialize;
use serde_json::Value;

use super::forecast::Seen;
use super::integration::result_reply;
use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/branches", get(branches).post(create_branch))
        .route("/projects/{id}/branches/switch", post(switch))
        .route("/projects/{id}/branches/delete", post(delete_branch))
        .route("/projects/{id}/fetch", post(fetch))
        .route("/projects/{id}/pull", post(pull))
        .route("/projects/{id}/push", post(push))
        .route("/projects/{id}/stashes", get(stashes).post(stash))
        .route("/projects/{id}/stashes/{index}", delete(drop_stash))
        .route("/projects/{id}/stashes/{index}/apply", post(unstash))
        .route("/projects/{id}/backups", get(backups))
        .route(
            "/projects/{id}/backups/{backup}/restore",
            post(restore_backup),
        )
}

async fn branches(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<BranchView>> {
    reply(app.workspace.branches(&id).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewBranch {
    name: String,
    start: Option<String>,
}

async fn create_branch(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<NewBranch>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.is_still(seen.state()).await?;
    git.create_branch(&body.name, body.start.as_deref()).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SwitchRequest {
    name: String,
    #[serde(default)]
    remote: bool,
}

async fn switch(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<SwitchRequest>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.is_still(seen.state()).await?;
    git.switch(&body.name, body.remote).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteBranch {
    name: String,
    #[serde(default)]
    force: bool,
}

/// Not `DELETE /branches/{name}`, because branch names contain slashes.
async fn delete_branch(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<DeleteBranch>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.is_still(seen.state()).await?;
    git.delete_branch(&body.name, body.force).await?;
    DONE
}

async fn fetch(State(app): State<App>, Path(id): Path<String>) -> Done {
    app.workspace.fetch(&id, false).await?;
    DONE
}

async fn pull(State(app): State<App>, seen: Seen, Path(id): Path<String>) -> Done {
    app.workspace.pull(&id, seen.state()).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PushRequest {
    mode: PushMode,
    /// Findings the user has seen, see `secrets`.
    #[serde(default)]
    accepted: Vec<String>,
}

async fn push(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<PushRequest>,
) -> Done {
    let PushRequest { mode, accepted } = body;
    let done = app.workspace.push(&id, mode, &accepted, seen.state());
    done.await?;
    DONE
}

async fn stashes(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<Stash>> {
    reply(app.workspace.git(&id)?.stashes().await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StashRequest {
    #[serde(default)]
    message: String,
}

async fn stash(
    State(app): State<App>,
    seen: Seen,
    Path(id): Path<String>,
    Json(body): Json<StashRequest>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.is_still(seen.state()).await?;
    git.stash(&body.message).await?;
    DONE
}

async fn unstash(
    State(app): State<App>,
    seen: Seen,
    Path((id, index)): Path<(String, u32)>,
) -> Reply<Value> {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.is_still(seen.state()).await?;
    result_reply(git.unstash(index).await?)
}

async fn drop_stash(State(app): State<App>, Path((id, index)): Path<(String, u32)>) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.drop_stash(index).await?;
    DONE
}

async fn backups(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<BackupView>> {
    reply(app.workspace.git(&id)?.backup_list().await?)
}

async fn restore_backup(
    State(app): State<App>,
    seen: Seen,
    Path((id, backup)): Path<(String, String)>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.is_still(seen.state()).await?;
    git.restore_backup(&backup).await?;
    DONE
}
