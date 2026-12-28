//! Looking back: branches of a commit, authors of lines, steps of HEAD, and
//! the difference between two branches.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::get;
use owo_git_domain::blame::Blame;
use owo_git_domain::contributors::Contributors;
use owo_git_domain::diff::FileDiff;
use owo_git_domain::labels::Label;
use owo_git_domain::reflog::Step;
use owo_git_domain::storage::Level;
use owo_git_engine::git::Comparison;
use owo_git_engine::workspace::StorageView;
use serde::Deserialize;

use super::{App, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/commits/{commit}/branches", get(containing))
        .route("/projects/{id}/blame", get(blame))
        .route("/projects/{id}/reflog", get(reflog))
        .route("/projects/{id}/contributors", get(contributors))
        .route("/projects/{id}/storage", get(storage))
        .route("/projects/{id}/storage/folder", get(storage_folder))
        .route("/projects/{id}/compare", get(compare))
        .route("/projects/{id}/compare/diff", get(compare_file))
}

async fn containing(
    State(app): State<App>,
    Path((id, commit)): Path<(String, String)>,
) -> Reply<Vec<Label>> {
    reply(app.workspace.git(&id)?.containing(&commit).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BlameQuery {
    path: String,
    commit: Option<String>,
}

async fn blame(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<BlameQuery>,
) -> Reply<Blame> {
    let git = app.workspace.git(&id)?;
    reply(git.blame(&query.path, query.commit.as_deref()).await?)
}

#[derive(Deserialize)]
struct Calendar {
    #[serde(default)]
    offset: i64,
    zone: Option<String>,
}

async fn contributors(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(clock): Query<Calendar>,
) -> Reply<Contributors> {
    let zone = owo_git_engine::zone::zone(clock.zone.as_deref(), clock.offset)?;
    reply(app.workspace.contributors_in(&id, zone).await?)
}

async fn storage(State(app): State<App>, Path(id): Path<String>) -> Reply<StorageView> {
    reply(app.workspace.storage(&id).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inside {
    path: String,
}

async fn storage_folder(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<Inside>,
) -> Reply<Level> {
    reply(app.workspace.storage_folder(&id, &query.path).await?)
}

async fn reflog(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<Step>> {
    reply(app.workspace.git(&id)?.reflog().await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sides {
    from: String,
    to: String,
    #[serde(default)]
    direct: bool,
}

async fn compare(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(sides): Query<Sides>,
) -> Reply<Comparison> {
    let git = app.workspace.git(&id)?;
    reply(git.compare(&sides.from, &sides.to, sides.direct).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileOfSides {
    from: String,
    to: String,
    #[serde(default)]
    direct: bool,
    path: String,
    old_path: Option<String>,
}

async fn compare_file(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<FileOfSides>,
) -> Reply<FileDiff> {
    let git = app.workspace.git(&id)?;
    let old = query.old_path.as_deref();
    reply(
        git.compare_file(&query.from, &query.to, &query.path, old, query.direct)
            .await?,
    )
}
