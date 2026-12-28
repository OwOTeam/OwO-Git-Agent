use super::{AgentModel, App, Deserialize, Json, Path, Place, Query, Reply, State, Task, reply};
use owo_git_domain::task::Permission;
use owo_git_engine::workspace::{TaskModels, TaskPreview, TaskRoute};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Expand {
    provider: Option<String>,
    task: Option<String>,
}

pub(super) async fn list(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(query): Query<Expand>,
) -> Reply<TaskModels> {
    reply(
        app.workspace
            .task_models(&id, query.provider.as_deref(), query.task.as_deref())
            .await?,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Preview {
    route: TaskRoute,
    permission: Permission,
    task: Option<String>,
}

pub(super) async fn preview(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(body): Json<Preview>,
) -> Reply<TaskPreview> {
    reply(
        app.workspace
            .preview_task_model(&id, body.route, body.permission, body.task.as_deref())
            .await?,
    )
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Change {
    Provider {
        route: TaskRoute,
        seen_route: Option<String>,
    },
    Agent(AgentModel),
}

pub(super) async fn change(
    State(app): State<App>,
    Path((id, task)): Place,
    Json(change): Json<Change>,
) -> Reply<Task> {
    reply(match change {
        Change::Agent(model) => app.workspace.change_task_model(&id, &task, model).await?,
        Change::Provider { route, seen_route } => {
            app.workspace
                .change_task_route(&id, &task, route, seen_route.as_deref())
                .await?
        }
    })
}
