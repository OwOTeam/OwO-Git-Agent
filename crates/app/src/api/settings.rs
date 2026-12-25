//! Preferences and model providers.

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use owo_git_domain::model::Settings;
use owo_git_engine::EngineError;
use owo_git_engine::ai::find_provider;
use owo_git_engine::workspace::{
    KeyChange, NewKey, ProviderChange, ProviderView, QuotaChange, QuotaView,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/settings", get(read).put(save))
        .route("/folders", get(folders))
        .route("/folders/{name}/open", post(open_folder))
        .route("/providers", get(providers))
        .route("/providers/{id}", put(save_provider))
        .route("/providers/{id}/keys", post(add_key))
        .route(
            "/providers/{id}/keys/{key}",
            put(change_key).delete(remove_key),
        )
        .route("/providers/{id}/models", get(models))
        .route("/providers/{id}/test", post(test))
        .route("/providers/{id}/quota", put(change_quota))
        .route("/quotas", get(quotas))
}

async fn read(State(app): State<App>) -> Reply<Settings> {
    reply(app.workspace.settings())
}

async fn save(State(app): State<App>, Json(settings): Json<Settings>) -> Reply<Settings> {
    if let Some(id) = &settings.default_provider
        && find_provider(id).is_none()
    {
        return Err(EngineError::new("unknown_provider", id).into());
    }
    reply(app.workspace.save_settings(settings)?)
}

/// Where this program keeps its files. On macOS, both are the same folder.
async fn folders(State(app): State<App>) -> Reply<Value> {
    let home = app.workspace.home();
    reply(json!({ "data": home.data, "settings": home.config }))
}

/// Shows one of them in the file manager. Any other folder is refused.
async fn open_folder(State(app): State<App>, Path(name): Path<String>) -> Done {
    let home = app.workspace.home();
    let folder = match name.as_str() {
        "data" => home.data.clone(),
        "settings" => home.config.clone(),
        "boards" => home.data.join("boards"),
        _ => return Err(EngineError::new("bad_request", name).into()),
    };
    // Nothing may have been saved yet.
    std::fs::create_dir_all(&folder).map_err(EngineError::from)?;
    open::that_detached(folder)
        .map_err(|error| EngineError::new("io_failed", error.to_string()))?;
    DONE
}

async fn providers(State(app): State<App>) -> Reply<Vec<ProviderView>> {
    reply(app.workspace.providers().await)
}

async fn save_provider(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(change): Json<ProviderChange>,
) -> Reply<ProviderView> {
    reply(app.workspace.save_provider(&id, change).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QuotaQuery {
    /// Asks the providers again, even if the last answer is new.
    refresh: bool,
}

async fn quotas(State(app): State<App>, Query(query): Query<QuotaQuery>) -> Reply<Vec<QuotaView>> {
    reply(app.workspace.quotas(query.refresh).await?)
}

async fn change_quota(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(change): Json<QuotaChange>,
) -> Reply<QuotaView> {
    reply(app.workspace.change_quota(&id, change).await?)
}

async fn add_key(
    State(app): State<App>,
    Path(id): Path<String>,
    Json(new): Json<NewKey>,
) -> Reply<ProviderView> {
    reply(app.workspace.add_key(&id, new).await?)
}

async fn change_key(
    State(app): State<App>,
    Path((id, key)): Path<(String, String)>,
    Json(change): Json<KeyChange>,
) -> Reply<ProviderView> {
    reply(app.workspace.change_key(&id, &key, change).await?)
}

async fn remove_key(
    State(app): State<App>,
    Path((id, key)): Path<(String, String)>,
) -> Reply<ProviderView> {
    reply(app.workspace.remove_key(&id, &key).await?)
}

async fn models(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<String>> {
    reply(app.workspace.provider_models(&id).await?)
}

async fn test(State(app): State<App>, Path(id): Path<String>) -> Reply<Value> {
    let answer = app.workspace.test_provider(&id).await?;
    reply(json!({ "answer": answer }))
}
