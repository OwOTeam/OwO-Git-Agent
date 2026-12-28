//! What differs from the last commit, and committing it.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use owo_git_domain::diff::FileDiff;
use owo_git_domain::status::Status;
use owo_git_engine::EngineError;
use owo_git_engine::archive::Listing;
use owo_git_engine::git::{Operation, OperationKind, Place, UndoDiscard};
use owo_git_engine::measure::Facts;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{ApiError, App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/status", get(status))
        .route("/projects/{id}/diff", get(diff))
        .route("/projects/{id}/content", get(content))
        .route("/projects/{id}/facts", get(facts))
        .route("/projects/{id}/play", post(play))
        .route("/projects/{id}/archive", get(archive))
        .route("/projects/{id}/archive/file", get(archive_file))
        .route("/projects/{id}/edit", post(edit))
        .route("/projects/{id}/stage", post(stage))
        .route("/projects/{id}/unstage", post(unstage))
        .route("/projects/{id}/hunk", post(hunk))
        .route("/projects/{id}/discard", post(discard))
        .route("/projects/{id}/commits", post(commit))
}

#[derive(Serialize)]
struct RepositoryState {
    #[serde(flatten)]
    status: Status,
    operation: Option<Operation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    merge_title: Option<String>,
    has_remotes: bool,
    /// The project names some. Whether they are there takes longer to find out.
    submodules: bool,
}

async fn status(State(app): State<App>, Path(id): Path<String>) -> Reply<RepositoryState> {
    let git = app.workspace.git(&id)?;
    let (status, operation, remotes) =
        tokio::try_join!(git.status(), git.operation(), git.remotes())?;
    let merge_title = match operation.as_ref().map(|op| op.kind) {
        Some(OperationKind::Merge) => git.merge_title().await?,
        _ => None,
    };
    reply(RepositoryState {
        merge_title,
        submodules: git.declares_submodules(),
        has_remotes: !remotes.is_empty(),
        status,
        operation,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiffQuery {
    path: String,
    #[serde(default)]
    staged: bool,
    #[serde(default)]
    untracked: bool,
}

async fn diff(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<DiffQuery>,
) -> Reply<FileDiff> {
    let git = app.workspace.git(&id)?;
    let diff = git.file_diff(&query.path, query.staged, query.untracked);
    reply(diff.await?)
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum PlaceName {
    Folder,
    Staged,
    Commit,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContentQuery {
    path: String,
    place: PlaceName,
    /// Only for the place `commit`.
    commit: Option<String>,
}

/// The bytes of a file. The type is left open on purpose: a page from a
/// repository must never run as a part of this interface.
async fn content(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<ContentQuery>,
) -> Result<Response, ApiError> {
    let place = place_of(query.place, query.commit)?;
    let git = app.workspace.git(&id)?;
    Ok(raw(git.content(&query.path, &place).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FactsQuery {
    path: String,
    place: PlaceName,
    commit: Option<String>,
    /// Path inside of the file, if that is an archive.
    entry: Option<String>,
    /// Takes a while for a large file, so it is asked for separately.
    md5: bool,
}

/// Size and checksum, also of files that are too large to be sent.
async fn facts(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<FactsQuery>,
    headers: HeaderMap,
) -> Reply<Facts> {
    let place = place_of(query.place, query.commit)?;
    let git = app.workspace.git(&id)?;
    reply(match query.entry {
        None => git.facts(&query.path, &place, query.md5).await?,
        Some(entry) => {
            let password = password(&headers)?;
            git.archive_facts(&query.path, &place, password, entry, query.md5)
                .await?
        }
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayRequest {
    path: String,
}

/// Opens a sound or film with the player of the system.
async fn play(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<PlayRequest>,
) -> Done {
    let file = app.workspace.git(&id)?.media_file(&body.path).await?;
    open::that_detached(file)
        .map_err(|error| EngineError::new("open_failed", error.to_string()))?;
    DONE
}

fn place_of(name: PlaceName, commit: Option<String>) -> Result<Place, EngineError> {
    match (name, commit) {
        (PlaceName::Folder, None) => Ok(Place::Folder),
        (PlaceName::Staged, None) => Ok(Place::Staged),
        (PlaceName::Commit, Some(commit)) => Ok(Place::Commit(commit)),
        _ => Err(EngineError::new("bad_request", "place and commit")),
    }
}

pub(super) fn raw(bytes: Vec<u8>) -> Response {
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (headers, bytes).into_response()
}

/// Not in the address, because addresses end up in logs. Percent-encoded, as
/// headers know only plain letters.
fn password(headers: &HeaderMap) -> Result<Option<String>, EngineError> {
    let wrong = || EngineError::new("bad_request", PASSWORD);
    let Some(value) = headers.get(PASSWORD) else {
        return Ok(None);
    };
    let text = value.to_str().map_err(|_| wrong())?;
    let text = percent_encoding::percent_decode_str(text).decode_utf8();
    Ok(Some(text.map_err(|_| wrong())?.into_owned()))
}

const PASSWORD: &str = "x-archive-password";

/// The files in an archive. Nothing is unpacked to the disk.
async fn archive(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<ContentQuery>,
    headers: HeaderMap,
) -> Reply<Listing> {
    let place = place_of(query.place, query.commit)?;
    let git = app.workspace.git(&id)?;
    let listing = git.archive(&query.path, &place, password(&headers)?);
    reply(listing.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchiveFileQuery {
    path: String,
    place: PlaceName,
    commit: Option<String>,
    /// Path inside of the archive.
    entry: String,
}

async fn archive_file(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<ArchiveFileQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let place = place_of(query.place, query.commit)?;
    let git = app.workspace.git(&id)?;
    let file = git.archive_file(&query.path, &place, password(&headers)?, query.entry);
    Ok(raw(file.await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditRequest {
    path: String,
    /// Number of the first line in `old`, counted from one.
    first: usize,
    old: Vec<String>,
    new: Vec<String>,
}

async fn edit(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<EditRequest>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.edit_lines(&body.path, body.first, &body.old, &body.new)
        .await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Paths {
    paths: Vec<String>,
}

async fn stage(State(app): State<App>, Path(id): Path<String>, Json(body): Json<Paths>) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.stage(&body.paths).await?;
    DONE
}

async fn unstage(State(app): State<App>, Path(id): Path<String>, Json(body): Json<Paths>) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.unstage(&body.paths).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HunkRequest {
    path: String,
    fingerprint: String,
    /// The hunk is staged and goes back.
    unstage: bool,
}

async fn hunk(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<HunkRequest>,
) -> Done {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    git.apply_hunk(&body.path, &body.fingerprint, body.unstage)
        .await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiscardRequest {
    tracked: Vec<String>,
    untracked: Vec<String>,
    #[serde(default)]
    with_undo: bool,
    undo: Option<UndoDiscard>,
}

async fn discard(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<DiscardRequest>,
) -> Reply<Value> {
    let (git, _guard) = app.workspace.git_exclusive(&id).await?;
    if let Some(undo) = body.undo {
        let blocked = git
            .undo_discard(&body.tracked, &body.untracked, &undo)
            .await?;
        return reply(json!({ "blocked": blocked }));
    }
    let (folder, backup) = git
        .discard_with_backup(&body.tracked, &body.untracked)
        .await?;
    let trash = folder
        .as_ref()
        .and_then(|path| path.file_name()?.to_str()?.parse::<u64>().ok());
    // Git leaves them as they are, and says nothing.
    let submodules = git.submodules_among(&body.tracked).await?;
    let submodules: Vec<String> = submodules.into_iter().map(|one| one.path).collect();
    let mut result = json!({ "moved_to": folder, "submodules": submodules });
    if body.with_undo {
        result["backup"] = json!(backup);
        result["trash"] = json!(trash);
    }
    reply(result)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommitRequest {
    message: String,
    #[serde(default)]
    amend: bool,
    /// What the user has seen, see `secrets` and `submodules`.
    #[serde(default)]
    accepted: Vec<String>,
}

async fn commit(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<CommitRequest>,
) -> Reply<Value> {
    let done = app
        .workspace
        .commit(&id, &body.message, body.amend, &body.accepted);
    reply(json!({ "id": done.await? }))
}
