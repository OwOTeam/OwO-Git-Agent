//! The HTTP interface under `/api/v1`. The contract is in `docs/API.md`.
//!
//! Handlers only translate between HTTP and the engine.

mod assist;
mod batches;
mod board;
mod branch_rules;
mod branches;
mod cards;
mod changes;
mod chats;
mod feedback;
mod following;
mod forecast;
mod github;
mod history;
mod holding;
mod hosting;
mod ignore;
mod integration;
mod keepsake;
mod leaks;
mod lines;
mod lists;
mod logo;
mod mcp;
mod mcp_market;
mod names;
mod numbering;
mod packages;
mod past;
mod pictures;
mod program;
mod projects;
mod queue;
mod remotes;
mod rewrite;
mod secrets;
mod services;
mod settings;
mod signing;
mod skill_pack;
mod skills;
mod stream;
mod submodules;
mod tags;
mod takeover;
mod talk;
mod talks;
mod tasks;
mod terminals;
mod transfers;
mod trash;
mod trees;
mod usage;
mod wiki;
mod work;

use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, FromRequest, Request, State};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Router, middleware};
use owo_git_domain::release::own;
use owo_git_engine::EngineError;
use owo_git_engine::workspace::Workspace;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Notify;
use tokio_util::task::TaskTracker;
use tracing::Instrument;

pub use mcp::{Audience, CLIENT, CONNECTION, general, said};

use crate::access::{Access, check_address, require_token};
use crate::client::APP_NAME;
use crate::replay::{Replays, replay};
use crate::trace::{status_of, trace};
use crate::update::{Running, Updater};

/// A resolved file is sent back as a whole.
pub const MAX_BODY: usize = 16 * 1024 * 1024;

/// Shared by all handlers. Cloning copies only the pointers.
#[derive(Clone)]
pub struct App {
    pub workspace: Arc<Workspace>,
    pub access: Arc<Access>,
    pub port: u16,
    pub stop: Arc<Notify>,
    /// Changes that are being carried out.
    pub work: TaskTracker,
    /// Answers of models that are being streamed.
    pub answers: TaskTracker,
    pub updater: Arc<Updater>,
    pub replays: Arc<Replays>,
}

impl App {
    pub fn new(workspace: Arc<Workspace>, access: Arc<Access>, port: u16) -> Self {
        let stop: Arc<Notify> = Arc::default();
        let (work, answers) = (workspace.changes.clone(), TaskTracker::new());
        let running = Running {
            work: work.clone(),
            answers: answers.clone(),
            stop: Arc::clone(&stop),
        };
        App {
            updater: Arc::new(Updater::new(Arc::clone(&workspace), running)),
            workspace,
            access,
            port,
            stop,
            work,
            answers,
            replays: Arc::default(),
        }
    }
}

pub fn router(app: App) -> Router {
    let private = Router::new()
        .merge(projects::routes())
        .merge(changes::routes())
        .merge(chats::routes())
        .merge(feedback::routes())
        .merge(following::routes())
        .merge(forecast::routes())
        .merge(leaks::routes())
        .merge(history::routes())
        .merge(packages::routes())
        .merge(past::routes())
        .merge(program::routes())
        .merge(queue::routes())
        .merge(rewrite::routes())
        .merge(remotes::routes())
        .merge(secrets::routes())
        .merge(talks::routes())
        .merge(work::routes())
        .merge(tasks::routes())
        .merge(batches::routes())
        .merge(terminals::routes())
        .merge(transfers::routes())
        .merge(lines::routes())
        .merge(lists::routes())
        .merge(names::routes())
        .merge(trash::routes())
        .merge(usage::routes())
        .merge(branches::routes())
        .merge(branch_rules::routes())
        .merge(integration::routes())
        .merge(assist::routes())
        .merge(board::routes())
        .merge(cards::routes())
        .merge(mcp_market::routes())
        .merge(services::routes())
        .merge(settings::routes())
        .merge(signing::routes())
        .merge(tags::routes())
        .merge(github::routes())
        .merge(keepsake::routes())
        .merge(hosting::routes())
        .merge(holding::routes())
        .merge(ignore::routes())
        .merge(takeover::routes())
        .merge(trees::routes())
        .merge(submodules::routes())
        .merge(talk::routes())
        .merge(wiki::routes())
        .merge(logo::routes())
        .merge(pictures::routes())
        .merge(skill_pack::routes())
        .merge(skills::routes())
        .route("/agents/tries", post(tries))
        .route("/links", post(create_link))
        .route("/quit", post(quit))
        .layer(middleware::from_fn_with_state(app.clone(), replay))
        .layer(middleware::from_fn_with_state(app.clone(), notice_page))
        .layer(middleware::from_fn_with_state(app.clone(), require_token));
    let api = Router::new()
        .route("/health", get(health))
        .route("/session", post(sign_in))
        // Checks the token itself, as agents have one of their own.
        .merge(mcp::routes())
        // The hooks of agents have other keys again, which open only this.
        .merge(following::steps())
        .merge(holding::holds())
        .merge(private)
        .fallback(async || ApiError(EngineError::code("unknown_address")));
    Router::new()
        .nest("/api/v1", api)
        .fallback(crate::assets::serve)
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(middleware::from_fn_with_state(app.clone(), finish_changes))
        .layer(middleware::from_fn_with_state(app.clone(), check_address))
        .layer(middleware::from_fn(trace))
        .nest(
            "/relay",
            crate::relay::routes()
                .layer(middleware::from_fn_with_state(app.clone(), check_address)),
        )
        .with_state(app)
}

/// Lets a change run to its end even if the window is closed meanwhile.
///
/// Normally a handler is dropped when the browser goes away, and Git would be
/// killed in the middle of a commit or rebase.
///
/// A tool may be waiting for permission to read. It has to end when the
/// agent goes, as does a line that a hook holds. Git gets a task of its own.
async fn finish_changes(State(app): State<App>, request: Request, next: Next) -> Response {
    let path = request.uri().path();
    let is_tool = matches!(path, "/api/v1/mcp" | "/api/v1/agents/tries");
    if request.method() == Method::GET || is_tool || path == holding::HOLDS {
        return next.run(request).await;
    }
    match app.work.spawn(next.run(request).in_current_span()).await {
        Ok(response) => response,
        Err(error) => ApiError(EngineError::new("io_failed", error.to_string())).into_response(),
    }
}

/// A page that somebody can see says so with every request. Meanwhile, no new
/// version is installed by itself.
async fn notice_page(State(app): State<App>, request: Request, next: Next) -> Response {
    if request.headers().contains_key("x-owo-visible") {
        app.updater.somebody_is_here();
    }
    // Only from the desktop window: the page in a browser stays open.
    if let Some(has) = request.headers().get("x-owo-unsaved") {
        app.updater.window_has_text(has == "yes");
    }
    next.run(request).await
}

async fn health() -> axum::Json<Value> {
    axum::Json(json!({ "app": APP_NAME, "version": own(), "build": crate::assets::build() }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignIn {
    code: String,
}

async fn sign_in(State(app): State<App>, Json(body): Json<SignIn>) -> Reply<Value> {
    let token = app.access.redeem(&body.code);
    let token = token.ok_or_else(|| EngineError::code("signed_out"))?;
    reply(json!({ "token": token }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LinkRequest {
    path: Option<std::path::PathBuf>,
}

async fn create_link(State(app): State<App>, Json(body): Json<LinkRequest>) -> Reply<Value> {
    let project = match body.path {
        Some(path) => Some(app.workspace.add(&path).await?.id),
        None => None,
    };
    let url = app.access.link(app.port, project.as_deref())?;
    reply(json!({ "url": url }))
}

async fn quit(State(app): State<App>) -> StatusCode {
    app.stop.notify_one();
    StatusCode::NO_CONTENT
}

/// What a handler returns: JSON, or an error with a code.
pub type Reply<T> = Result<axum::Json<T>, ApiError>;

pub fn reply<T>(value: T) -> Reply<T> {
    Ok(axum::Json(value))
}

/// For commands without a result.
pub type Done = Result<StatusCode, ApiError>;

pub const DONE: Done = Ok(StatusCode::NO_CONTENT);

pub struct ApiError(pub EngineError);

impl From<EngineError> for ApiError {
    fn from(error: EngineError) -> Self {
        ApiError(error)
    }
}

/// Only the status is decided here. `trace` writes the body, because it knows
/// the id of the request.
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut response = status_of(&self.0).into_response();
        response.extensions_mut().insert(self.0);
        response
    }
}

/// Reads a JSON body and reports a wrong one in the usual error format.
pub struct Json<T>(pub T);

impl<S, T> FromRequest<S> for Json<T>
where
    axum::Json<T>: FromRequest<S, Rejection = JsonRejection>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(
        request: axum::extract::Request,
        state: &S,
    ) -> Result<Self, Self::Rejection> {
        match axum::Json::<T>::from_request(request, state).await {
            Ok(axum::Json(value)) => Ok(Json(value)),
            Err(rejection) => Err(ApiError(EngineError::new(
                "bad_request",
                rejection.body_text(),
            ))),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Trial {
    seen_route: Option<String>,
    provider: String,
    model: String,
}

async fn tries(
    State(app): State<App>,
    Json(trial): Json<Trial>,
) -> Reply<owo_git_engine::workspace::ToolTrial> {
    reply(
        app.workspace
            .try_previewed(
                owo_git_engine::workspace::TaskRoute {
                    provider: trial.provider,
                    model: trial.model,
                },
                trial.seen_route.as_deref(),
            )
            .await?,
    )
}
