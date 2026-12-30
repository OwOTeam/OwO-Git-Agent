//! The repository on GitHub: creating it, runs of GitHub Actions, releases.

use axum::Router;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, header};
use axum::response::Response;
use axum::routing::{get, post, put};
use owo_git_engine::EngineError;
use owo_git_engine::github::{
    Asset, Body as Upload, JobLog, Owner, Readme, Release, ReleaseNotes, ReleasePage, ReleaseText,
    Repository, RunDetail, RunPage, Workflow,
};
use owo_git_engine::workspace::{NewRemote, Published};
use serde::Deserialize;
use serde_json::{Value, json};

use super::changes::raw;
use super::{ApiError, App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/github/owners", get(owners))
        .route("/projects/{id}/github", get(read).post(publish))
        .route("/projects/{id}/github/readme", get(readme))
        .route("/projects/{id}/github/file", get(file))
        .route("/projects/{id}/github/runs", get(runs))
        .route("/projects/{id}/github/runs/{run}", get(run))
        .route("/projects/{id}/github/runs/{run}/rerun", post(rerun))
        .route("/projects/{id}/github/runs/{run}/cancel", post(cancel))
        .route("/projects/{id}/github/jobs/{job}/log", get(job_log))
        .route("/projects/{id}/github/workflows", get(workflows))
        .route(
            "/projects/{id}/github/workflows/{workflow}/start",
            post(start),
        )
        .route(
            "/projects/{id}/github/releases",
            get(releases).post(create_release),
        )
        .route("/projects/{id}/github/releases/notes", post(suggest_notes))
        .route(
            "/projects/{id}/github/releases/{release}",
            put(update_release).delete(delete_draft),
        )
        .route(
            "/projects/{id}/github/releases/{release}/assets",
            put(upload),
        )
}

async fn owners(State(app): State<App>) -> Reply<Vec<Owner>> {
    reply(app.workspace.github_client().await?.owners().await?)
}

async fn read(State(app): State<App>, Path(id): Path<String>) -> Reply<Repository> {
    let (github, place) = app.workspace.on_github(&id).await?;
    reply(github.repository(&place).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadmeQuery {
    path: Option<String>,
}

/// `null` if requesting the default and there is none.
async fn readme(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<ReadmeQuery>,
) -> Reply<Option<Readme>> {
    let (github, place) = app.workspace.on_github(&id).await?;
    reply(github.readme(&place, query.path.as_deref()).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileQuery {
    path: String,
}

/// A picture of the page above. Like `/content`, it does not say what it is.
async fn file(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> Result<Response, ApiError> {
    let (github, place) = app.workspace.on_github(&id).await?;
    Ok(raw(github.file(&place, &query.path).await?))
}

async fn publish(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(new): Json<NewRemote>,
) -> Reply<Published> {
    reply(app.workspace.publish(&id, &new).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunQuery {
    branch: Option<String>,
    cursor: Option<String>,
}

async fn runs(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<RunQuery>,
) -> Reply<RunPage> {
    let (github, place) = app.workspace.on_github(&id).await?;
    let page = github.runs(&place, query.branch.as_deref(), query.cursor.as_deref());
    reply(page.await?)
}

async fn run(State(app): State<App>, Path((id, run)): Path<(String, u64)>) -> Reply<RunDetail> {
    let (github, place) = app.workspace.on_github(&id).await?;
    reply(github.run(&place, run).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rerun {
    only_failed: bool,
}

async fn rerun(
    State(app): State<App>,
    Path((id, run)): Path<(String, u64)>,
    Json(body): Json<Rerun>,
) -> Done {
    let (github, place) = app.workspace.on_github(&id).await?;
    github.rerun(&place, run, body.only_failed).await?;
    DONE
}

async fn cancel(State(app): State<App>, Path((id, run)): Path<(String, u64)>) -> Done {
    let (github, place) = app.workspace.on_github(&id).await?;
    github.cancel_run(&place, run).await?;
    DONE
}

async fn job_log(State(app): State<App>, Path((id, job)): Path<(String, u64)>) -> Reply<JobLog> {
    let (github, place) = app.workspace.on_github(&id).await?;
    reply(github.job_log(&place, job).await?)
}

async fn workflows(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<Workflow>> {
    reply(app.workspace.workflows(&id).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    branch: String,
}

async fn start(
    State(app): State<App>,
    Path((id, workflow)): Path<(String, u64)>,
    Json(body): Json<Start>,
) -> Reply<Value> {
    let (github, place) = app.workspace.on_github(&id).await?;
    let run = github
        .start_workflow(&place, workflow, &body.branch)
        .await?;
    reply(json!({ "run": run }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    cursor: Option<String>,
}

async fn releases(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(page): Query<Page>,
) -> Reply<ReleasePage> {
    let (github, place) = app.workspace.on_github(&id).await?;
    reply(github.releases(&place, page.cursor.as_deref()).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TagName {
    tag: String,
}

async fn suggest_notes(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<TagName>,
) -> Reply<ReleaseNotes> {
    let (github, place) = app.workspace.on_github(&id).await?;
    reply(github.suggest_notes(&place, &body.tag).await?)
}

#[derive(Deserialize)]
struct NewRelease {
    tag: String,
    #[serde(flatten)]
    words: ReleaseText,
}

async fn create_release(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(new): Json<NewRelease>,
) -> Reply<Release> {
    let (github, place) = app.workspace.on_github(&id).await?;
    reply(github.create_release(&place, &new.tag, &new.words).await?)
}

async fn update_release(
    State(app): State<App>,
    Path((id, release)): Path<(String, u64)>,
    Json(words): Json<ReleaseText>,
) -> Reply<Release> {
    let (github, place) = app.workspace.on_github(&id).await?;
    reply(github.update_release(&place, release, &words).await?)
}

async fn delete_draft(State(app): State<App>, Path((id, release)): Path<(String, u64)>) -> Done {
    let (github, place) = app.workspace.on_github(&id).await?;
    github.delete_draft(&place, release).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileName {
    name: String,
}

/// The body is the file itself. It is passed on piece by piece, so its size
/// is not limited here.
async fn upload(
    State(app): State<App>,
    Path((id, release)): Path<(String, u64)>,
    Query(file): Query<FileName>,
    headers: HeaderMap,
    body: Body,
) -> Reply<Asset> {
    let size = headers.get(header::CONTENT_LENGTH);
    let size = size.and_then(|size| size.to_str().ok()?.parse().ok());
    let size = size.ok_or_else(|| EngineError::new("bad_request", "content-length"))?;
    let (github, place) = app.workspace.on_github(&id).await?;
    let content = Upload::wrap_stream(body.into_data_stream());
    let asset = github.upload(&place, release, &file.name, size, content);
    reply(asset.await?)
}
