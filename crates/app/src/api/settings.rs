//! Preferences and model providers.

use axum::Router;
use axum::extract::{Path, State};
use axum::routing::{delete, get, post, put};
use owo_git_domain::model::Settings;
use owo_git_engine::EngineError;
use owo_git_engine::ai::find_provider;
use owo_git_engine::workspace::{ProviderChange, ProviderView};
use serde_json::{Value, json};

use super::{App, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/settings", get(read).put(save))
        .route("/providers", get(providers))
        .route("/providers/{id}", put(save_provider))
        .route("/providers/{id}/key", delete(forget_key))
        .route("/providers/{id}/models", get(models))
        .route("/providers/{id}/test", post(test))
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

async fn forget_key(State(app): State<App>, Path(id): Path<String>) -> Reply<ProviderView> {
    reply(app.workspace.forget_key(&id).await?)
}

async fn models(State(app): State<App>, Path(id): Path<String>) -> Reply<Vec<String>> {
    reply(app.workspace.provider_models(&id).await?)
}

async fn test(State(app): State<App>, Path(id): Path<String>) -> Reply<Value> {
    let answer = app.workspace.test_provider(&id).await?;
    reply(json!({ "answer": answer }))
}
