//! Past commits.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::get;
use owo_git_domain::diff::FileDiff;
use owo_git_engine::git::{CommitDetail, LogPage, LogQuery};
use owo_git_engine::workspace::CommitCount;
use serde::Deserialize;

use super::{App, Reply, reply};

const PAGE: u32 = 100;
/// Most commits in one answer.
const MAX_PAGE: u32 = 200;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/commits", get(log))
        .route("/projects/{id}/commit-count", get(commit_count))
        .route("/projects/{id}/commits/{commit}", get(commit_detail))
        .route("/projects/{id}/commits/{commit}/diff", get(commit_diff))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LogParams {
    #[serde(default)]
    all: bool,
    search: Option<String>,
    path: Option<String>,
    cursor: Option<String>,
    limit: Option<u32>,
}

async fn log(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<LogParams>,
) -> Reply<LogPage> {
    let filled = |text: Option<String>| text.filter(|text| !text.is_empty());
    let git = app.workspace.git(&id)?;
    let wanted = LogQuery {
        all: query.all,
        search: filled(query.search),
        path: filled(query.path),
        limit: query.limit.unwrap_or(PAGE).clamp(1, MAX_PAGE),
        ..LogQuery::default()
    };
    reply(git.log_page(&wanted, query.cursor.as_deref()).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CountParams {
    #[serde(default)]
    all: bool,
}

async fn commit_count(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<CountParams>,
) -> Reply<CommitCount> {
    reply(app.workspace.commit_count(&id, query.all).await?)
}

async fn commit_detail(
    State(app): State<App>,
    Path((id, commit)): Path<(String, String)>,
) -> Reply<CommitDetail> {
    reply(app.workspace.git(&id)?.commit_detail(&commit).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommitDiffQuery {
    path: String,
    old_path: Option<String>,
}

async fn commit_diff(
    State(app): State<App>,
    Path((id, commit)): Path<(String, String)>,
    Query(query): Query<CommitDiffQuery>,
) -> Reply<FileDiff> {
    let git = app.workspace.git(&id)?;
    let diff = git.commit_diff(&commit, &query.path, query.old_path.as_deref());
    reply(diff.await?)
}
