//! The GitHub account.

use axum::Router;
use axum::extract::State;
use axum::routing::{get, post, put};
use owo_git_engine::github::{AccountKey, LoginCode};
use owo_git_engine::workspace::GitHubState;
use serde::Deserialize;

use super::{App, DONE, Done, Json, Reply, reply};

pub fn routes() -> Router<App> {
    Router::new()
        .route("/github", get(read))
        .route("/github/login", post(login).delete(cancel_login))
        .route("/github/token", put(save_token).delete(forget_token))
        .route("/github/keys", post(send_key))
}

async fn read(State(app): State<App>) -> Reply<GitHubState> {
    reply(app.workspace.github_state().await?)
}

async fn login(State(app): State<App>) -> Reply<LoginCode> {
    reply(app.workspace.github_login().await?)
}

async fn cancel_login(State(app): State<App>) -> Done {
    app.workspace.cancel_github_login();
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Token {
    token: String,
}

async fn save_token(State(app): State<App>, Json(body): Json<Token>) -> Done {
    app.workspace.save_github_token(&body.token).await?;
    DONE
}

async fn forget_token(State(app): State<App>) -> Done {
    app.workspace.forget_github_token().await?;
    DONE
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Key {
    fingerprint: String,
}

async fn send_key(State(app): State<App>, Json(body): Json<Key>) -> Reply<Vec<AccountKey>> {
    reply(app.workspace.send_key_to_github(&body.fingerprint).await?)
}
