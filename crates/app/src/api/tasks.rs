//! Work that is handed to Claude Code or Codex.

mod routes;

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use owo_git_domain::agent_model::AgentModel;
use owo_git_domain::board::Agent;
use owo_git_domain::diff::FileDiff;
use owo_git_domain::submodule::Loss;
use owo_git_engine::EngineError;
use owo_git_engine::workspace::{
    AgentOffersView, Agreed, AsksView, IgnoredFiles, NewTask, PlanChange, PlanView, Program,
    ReadAnswer, RequestAnswer, RequestsView, SharingLevel, SharingView, Stopped, Task, TaskChanges,
    TaskSummary, ToolsView, VisitsChange, VisitsView,
};
use serde::Deserialize;

use super::numbering::SeenBoard;
use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/projects/{id}/task-models", get(routes::list))
        .route("/projects/{id}/task-models/preview", post(routes::preview))
        .route("/projects/{id}/tasks", get(list).post(begin))
        .route("/projects/{id}/tasks/{task}", get(read).delete(remove))
        .route("/projects/{id}/tasks/{task}/say", post(say))
        .route("/projects/{id}/tasks/{task}/answer", post(answer))
        .route("/projects/{id}/tasks/{task}/stop", post(stop))
        .route("/projects/{id}/tasks/{task}/model", put(routes::change))
        .route("/projects/{id}/tasks/{task}/changes", get(changes))
        .route("/projects/{id}/tasks/{task}/diff", get(diff))
        .route(
            "/projects/{id}/tasks/{task}/repositories",
            get(repositories),
        )
        .route("/projects/{id}/tasks/{task}/submodules", get(submodules))
        .route("/projects/{id}/tasks/{task}/ignored", get(ignored))
        .route("/projects/{id}/tasks/{task}/accept", post(accept))
        .route("/projects/{id}/tasks/{task}/discard", post(discard))
        .route("/plans", get(plans))
        .route("/plans/{agent}", put(change_plan))
        .route("/agents/tools", get(tools))
        .route("/agents/{agent}/models", get(models))
        .route("/agents/{agent}/tools", put(connect).delete(disconnect))
        .route("/agents/visits", get(visits).put(change_visits))
        .route("/agents/visits/allow", post(let_ask))
        .route("/agents/sharing", get(sharing).post(set_sharing))
        .route("/agents/asks", get(asks).delete(clear_asks))
        .route("/agents/asks/{id}/stop", post(stop_ask))
        .route("/agents/requests", get(requests))
        .route("/agents/reads/{id}", post(answer_read))
        .route("/agents/requests/{id}", post(answer_request))
        .route("/agents/{agent}/tools/limit", put(wait_longer))
}

type Place = Path<(String, String)>;

async fn list(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<TaskSummary>> {
    reply(app.workspace.tasks(&id)?)
}

async fn begin(
    State(app): State<App>,
    Path(id): Path<String>,
    SeenBoard(seen_board): SeenBoard,
    Json(new): Json<NewTask>,
) -> Reply<Task> {
    let new = NewTask { seen_board, ..new };
    reply(app.workspace.begin_task(&id, new).await?)
}

async fn read(State(app): State<App>, Path((id, task)): Place) -> Reply<Task> {
    reply(app.workspace.task(&id, &task)?)
}

async fn remove(State(app): State<App>, Path((id, task)): Place) -> Done {
    app.workspace.remove_task(&id, &task)?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Words {
    text: String,
    seen_route: Option<String>,
}

async fn say(
    State(app): State<App>,
    Path((id, task)): Place,
    Json(words): Json<Words>,
) -> Reply<Task> {
    reply(
        app.workspace
            .say_to_seen_task(&id, &task, &words.text, words.seen_route.as_deref())
            .await?,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    request: String,
    allow: bool,
}

async fn answer(
    State(app): State<App>,
    Path((id, task)): Place,
    Json(answer): Json<Answer>,
) -> Done {
    app.workspace
        .answer_task(&id, &task, &answer.request, answer.allow)
        .await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asking {
    /// Empty for the settings of the whole program.
    #[serde(default)]
    project: String,
    refresh: bool,
}

async fn models(
    State(app): State<App>,
    Path(agent): Path<Agent>,
    Query(asking): Query<Asking>,
) -> Reply<AgentOffersView> {
    let Asking { project, refresh } = asking;
    reply(app.workspace.agent_offers(agent, &project, refresh).await?)
}

async fn stop(State(app): State<App>, Path((id, task)): Place) -> Done {
    app.workspace.stop_task(&id, &task).await?;
    DONE
}

async fn changes(State(app): State<App>, Path((id, task)): Place) -> Reply<TaskChanges> {
    reply(app.workspace.task_changes(&id, &task).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OneFile {
    now: String,
    path: String,
    old_path: Option<String>,
}

async fn diff(
    State(app): State<App>,
    Path((id, task)): Place,
    Query(file): Query<OneFile>,
) -> Reply<FileDiff> {
    let old = file.old_path.as_deref();
    let diff = app
        .workspace
        .task_diff(&id, &task, &file.now, &file.path, old);
    reply(diff.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Acceptance {
    /// Commit message for what is not committed yet in a folder of its own.
    #[serde(default)]
    message: String,
    /// Findings the user has seen and accepts.
    #[serde(default)]
    accepted: Vec<String>,
    /// Submodules with files that Git ignores, which the user can do without.
    #[serde(default)]
    submodules: Vec<Loss>,
    /// `state` of the ignored files in the folder of the task, the same way.
    #[serde(default)]
    ignored: String,
}

async fn accept(
    State(app): State<App>,
    Path((id, task)): Place,
    Json(body): Json<Acceptance>,
) -> Reply<Task> {
    let Acceptance {
        message,
        accepted,
        submodules,
        ignored,
    } = body;
    let agreed = Agreed {
        submodules,
        ignored,
        ..Agreed::default()
    };
    let done = app
        .workspace
        .accept_task(&id, &task, &message, &accepted, &agreed);
    reply(done.await?)
}

/// What is asked about before a task is accepted or taken back.
async fn repositories(State(app): State<App>, Path((id, task)): Place) -> Reply<Vec<String>> {
    reply(app.workspace.task_repositories(&id, &task).await?)
}

async fn submodules(State(app): State<App>, Path((id, task)): Place) -> Reply<Vec<Loss>> {
    reply(app.workspace.task_submodules(&id, &task).await?)
}

async fn ignored(State(app): State<App>, Path((id, task)): Place) -> Reply<IgnoredFiles> {
    reply(app.workspace.task_ignored(&id, &task).await?)
}

async fn discard(
    State(app): State<App>,
    Path((id, task)): Place,
    Json(agreed): Json<Agreed>,
) -> Reply<Task> {
    reply(app.workspace.discard_task(&id, &task, &agreed).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanQuery {
    refresh: bool,
    #[serde(default)]
    cached: bool,
}

async fn plans(State(app): State<App>, Query(query): Query<PlanQuery>) -> Reply<Vec<PlanView>> {
    if query.cached {
        return reply(app.workspace.saved_plans().await);
    }
    reply(app.workspace.plans(query.refresh).await?)
}

async fn change_plan(
    State(app): State<App>,
    Path(agent): Path<Program>,
    Json(change): Json<PlanChange>,
) -> Reply<PlanView> {
    reply(app.workspace.change_plan(agent, &change).await?)
}

async fn tools(State(app): State<App>) -> Reply<Vec<ToolsView>> {
    reply(app.workspace.connected_tools().await)
}

async fn connect(State(app): State<App>, Path(agent): Path<Program>) -> Done {
    let program = std::env::current_exe().map_err(EngineError::from)?;
    app.workspace.connect_tools(agent, &program).await?;
    DONE
}

async fn disconnect(State(app): State<App>, Path(agent): Path<Program>) -> Done {
    app.workspace.disconnect_tools(agent).await?;
    DONE
}

async fn wait_longer(State(app): State<App>, Path(agent): Path<Program>) -> Done {
    app.workspace.wait_longer(agent).await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct News {
    after: Option<u64>,
}

/// With the last known version, it answers as soon as something is different,
/// or after half a minute. Timers of a hidden page would be too slow.
async fn requests(State(app): State<App>, Query(news): Query<News>) -> Reply<RequestsView> {
    reply(app.workspace.requests(news.after).await)
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Share {
    Project {
        project: String,
        // Explicit null restores the global choice. Omitting level is an error.
        #[serde(deserialize_with = "Deserialize::deserialize")]
        level: Option<SharingLevel>,
    },
    All {
        level: SharingLevel,
    },
}

async fn sharing(State(app): State<App>) -> Reply<SharingView> {
    reply(app.workspace.sharing())
}

async fn set_sharing(State(app): State<App>, Json(change): Json<Share>) -> Reply<SharingView> {
    let (project, level) = match &change {
        Share::Project { project, level } => (Some(project.as_str()), *level),
        Share::All { level } => (None, Some(*level)),
    };
    reply(app.workspace.set_sharing(project, level)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskProject {
    project: String,
}

type AskQuery = Result<Query<AskProject>, axum::extract::rejection::QueryRejection>;

fn ask_project(query: AskQuery) -> Result<String, EngineError> {
    let Query(query) = query.map_err(|_| EngineError::code("bad_request"))?;
    Ok(query.project)
}

async fn asks(State(app): State<App>, query: AskQuery) -> Reply<AsksView> {
    reply(app.workspace.asks(&ask_project(query)?)?)
}

async fn clear_asks(State(app): State<App>, query: AskQuery) -> Done {
    app.workspace.clear_asks(&ask_project(query)?)?;
    DONE
}

async fn stop_ask(State(app): State<App>, Path(id): Path<String>) -> Done {
    app.workspace.stop_ask(&id)?;
    DONE
}

async fn answer_read(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(answer): Json<ReadAnswer>,
) -> Done {
    app.workspace.answer_read(&id, answer.decision)?;
    DONE
}

async fn answer_request(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(answer): Json<RequestAnswer>,
) -> Done {
    app.workspace.answer_request(&id, &answer)?;
    DONE
}

async fn let_ask(State(app): State<App>, Json(whom): Json<Stopped>) -> Reply<VisitsView> {
    reply(app.workspace.let_ask(&whom)?)
}

async fn visits(State(app): State<App>) -> Reply<VisitsView> {
    reply(app.workspace.visits())
}

async fn change_visits(
    State(app): State<App>,
    Json(change): Json<VisitsChange>,
) -> Reply<VisitsView> {
    reply(app.workspace.change_visits(change)?)
}
