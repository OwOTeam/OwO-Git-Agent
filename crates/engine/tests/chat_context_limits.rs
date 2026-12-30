//! Context limits use metadata from the configured address.
#![allow(clippy::unwrap_used)]

mod common;
#[path = "chat_context_limits/local.rs"]
mod local;

use std::time::Duration;

use common::TestRepo;
use common::asking::{Fixture, fixture};
use common::server::FakeServer;
use owo_git_domain::model::AiPolicy;
use owo_git_engine::workspace::{ContextLimit, ContextLimitSource, Workspace};
use serde_json::{Value, json};
use tokio::net::TcpListener;

const MODEL: &str = "test-model";

async fn server() -> FakeServer {
    FakeServer::start(404, "application/json", "{}".to_owned()).await
}

fn route(server: &FakeServer, path: &str, reply: Value) {
    server
        .routes
        .lock()
        .unwrap()
        .insert(path.to_owned(), (200, reply));
}

async fn limit(fixture: &Fixture, provider: &str) -> ContextLimit {
    fixture
        .workspace
        .chat_context_limit(&fixture.id, provider, MODEL)
        .await
        .unwrap()
}

fn from_provider(value: u32) -> ContextLimit {
    ContextLimit {
        limit: Some(value),
        source: ContextLimitSource::Provider,
    }
}

fn unknown() -> ContextLimit {
    ContextLimit {
        limit: None,
        source: ContextLimitSource::Unknown,
    }
}

#[tokio::test]
async fn cloud_providers_use_their_own_fields() {
    for (provider, suffix, reply, expected) in [
        (
            "deepseek",
            "",
            json!({"id": MODEL, "context_window": 100}),
            Some(100),
        ),
        (
            "mistral",
            "/v1",
            json!({"id": MODEL, "max_context_length": 210}),
            Some(210),
        ),
        (
            "moonshot",
            "/v1",
            json!({"id": MODEL, "context_length": 320}),
            Some(320),
        ),
        (
            "moonshot",
            "/v1",
            json!({"id": MODEL, "context_length": null}),
            None,
        ),
        (
            "xai",
            "/v1",
            json!({"id": MODEL, "context_length": 430}),
            Some(430),
        ),
        (
            "xai",
            "/v1",
            json!({"id": MODEL, "context_length": null}),
            None,
        ),
        (
            "openrouter",
            "/api/v1",
            json!({
                "id": MODEL, "top_provider": {"context_length": 540}, "context_length": 640,
            }),
            Some(540),
        ),
        (
            "openrouter",
            "/api/v1",
            json!({
                "id": MODEL, "top_provider": {"context_length": null}, "context_length": 640,
            }),
            Some(640),
        ),
        (
            "openrouter",
            "/api/v1",
            json!({
                "id": MODEL, "top_provider": {"context_length": null}, "context_length": null,
            }),
            None,
        ),
    ] {
        let server = server().await;
        let path = format!("{suffix}/models");
        route(
            &server,
            &path,
            json!({
                "data": [{"id":"other", "context_length": 900}, reply],
            }),
        );
        let ws = fixture(
            TestRepo::new(),
            provider,
            &format!("{}{suffix}", server.url),
        )
        .await;
        assert_eq!(
            limit(&ws, provider).await,
            expected.map_or_else(unknown, from_provider),
            "{provider}"
        );
        let seen = server.metadata.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert!(seen[0].starts_with(&format!("GET {path} ")));
        assert!(server.requests.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn anthropic_looks_up_one_model_using_its_own_headers() {
    let server = server().await;
    let model = "team/model?mode";
    let path = "/v1/models/team%2Fmodel%3Fmode";
    route(
        &server,
        path,
        json!({"id": model, "max_input_tokens": 200_000}),
    );
    let ws = fixture(TestRepo::new(), "anthropic", &server.url).await;
    assert_eq!(
        ws.workspace
            .chat_context_limit(&ws.id, "anthropic", model)
            .await
            .unwrap(),
        from_provider(200_000)
    );
    let seen = server.metadata.lock().unwrap();
    assert_eq!(seen.len(), 1);
    let headers = seen[0].to_ascii_lowercase();
    assert!(headers.contains("x-api-key: test-key"));
    assert!(headers.contains("anthropic-version: 2023-06-01"));
}

#[tokio::test]
async fn providers_with_no_limit_do_not_make_a_request() {
    let server = server().await;
    route(
        &server,
        "/models",
        json!({"data": [{"id": MODEL, "context_length": 900}]}),
    );
    for provider in ["openai", "gemini", "zhipu", "qwen"] {
        let ws = fixture(TestRepo::new(), provider, &server.url).await;
        assert_eq!(limit(&ws, provider).await, unknown(), "{provider}");
        // This provider would have to refresh its plan before it can connect.
        assert_eq!(limit(&ws, "chatgpt").await, unknown());
    }
    assert!(server.metadata.lock().unwrap().is_empty());
    assert!(server.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn overrides_win_and_keep_their_provider_and_model_after_reopening() {
    let server = server().await;
    route(
        &server,
        "/models",
        json!({"data": [{"id": MODEL, "context_window": 900}]}),
    );
    let ws = fixture(TestRepo::new(), "deepseek", &server.url).await;
    let choice = ContextLimit {
        limit: Some(44),
        source: ContextLimitSource::User,
    };
    assert_eq!(
        ws.workspace
            .set_chat_context_limit(&ws.id, "deepseek", MODEL, Some(44))
            .await
            .unwrap(),
        choice
    );
    assert_eq!(limit(&ws, "deepseek").await, choice);
    assert_eq!(limit(&ws, "openai").await, unknown());
    assert!(server.metadata.lock().unwrap().is_empty());

    let reopened = Workspace::open(ws.workspace.home().clone()).unwrap();
    assert_eq!(
        reopened
            .chat_context_limit(&ws.id, "deepseek", MODEL)
            .await
            .unwrap(),
        choice
    );
    assert_eq!(
        reopened
            .chat_context_limit(&ws.id, "deepseek", "other")
            .await
            .unwrap(),
        unknown()
    );
    assert_eq!(
        reopened
            .set_chat_context_limit(&ws.id, "deepseek", MODEL, Some(0))
            .await
            .unwrap_err()
            .code,
        "bad_request"
    );
    assert_eq!(
        reopened
            .set_chat_context_limit(&ws.id, "deepseek", MODEL, None)
            .await
            .unwrap(),
        from_provider(900)
    );
    assert_eq!(limit(&ws, "deepseek").await, from_provider(900));
}

#[tokio::test]
async fn local_only_skips_lookups_for_passed_on_models() {
    let server = server().await;
    let ws = fixture(TestRepo::new(), "ollama", &server.url).await;
    let mut repo = ws.workspace.repo(&ws.id).unwrap();
    repo.ai_policy = AiPolicy::LocalOnly;
    ws.workspace.update(repo).unwrap();
    assert_eq!(
        ws.workspace
            .chat_context_limit(&ws.id, "ollama", "model:cloud")
            .await
            .unwrap(),
        unknown()
    );
    assert!(server.metadata.lock().unwrap().is_empty());
    assert!(server.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_silent_provider_is_unknown_within_the_lookup_budget() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (connected, seen) = tokio::sync::oneshot::channel();
    let stalled = tokio::spawn(async move {
        let (_socket, _) = listener.accept().await.unwrap();
        connected.send(()).unwrap();
        std::future::pending::<()>().await;
    });
    let ws = fixture(TestRepo::new(), "deepseek", &url).await;
    let answer = tokio::time::timeout(Duration::from_secs(8), limit(&ws, "deepseek"))
        .await
        .unwrap();
    assert_eq!(answer, unknown());
    seen.await.unwrap();
    stalled.abort();
}
