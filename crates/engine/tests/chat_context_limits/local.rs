//! The actual size of each local runtime.

use super::{MODEL, TestRepo, fixture, from_provider, limit, route, server, unknown};
use owo_git_domain::model::AiPolicy;
use serde_json::{Value, json};

#[tokio::test]
async fn llama_cpp_only_reads_the_runtime_values() {
    let server = server().await;
    let base = format!("{}/v1", server.url);
    let ws = fixture(TestRepo::new(), "custom", &base).await;
    route(
        &server,
        "/props",
        json!({"default_generation_settings": {"n_ctx": 4096}}),
    );
    assert_eq!(limit(&ws, "custom").await, from_provider(4096));
    assert_eq!(server.metadata.lock().unwrap().len(), 1);

    route(
        &server,
        "/props",
        json!({"default_generation_settings": {"n_ctx": 0}}),
    );
    route(
        &server,
        "/models",
        json!({"data": [{"id": MODEL, "context_length": 8192}]}),
    );
    assert_eq!(limit(&ws, "custom").await, from_provider(8192));

    route(
        &server,
        "/models",
        json!({"data": [{"id": MODEL, "context_length": null}]}),
    );
    route(
        &server,
        "/v1/models",
        json!({
            "data": [{"id": MODEL, "meta": {"n_ctx": 2048, "n_ctx_train": 131072}}],
        }),
    );
    assert_eq!(limit(&ws, "custom").await, from_provider(2048));

    route(
        &server,
        "/v1/models",
        json!({
            "data": [{"id": MODEL, "meta": {"n_ctx": 0, "n_ctx_train": 131072}}],
        }),
    );
    assert_eq!(limit(&ws, "custom").await, unknown());
    let seen = server.metadata.lock().unwrap();
    assert!(seen[0].starts_with("GET /props "));
    assert!(
        seen.iter()
            .all(|request| !request.starts_with("GET /props?"))
    );
    assert!(
        server
            .requests
            .lock()
            .unwrap()
            .iter()
            .all(|request| !request.starts_with("GET /props?"))
    );
}

#[tokio::test]
async fn lm_studio_uses_loaded_instances_or_the_older_loaded_field() {
    let server = server().await;
    let base = format!("{}/v1", server.url);
    let ws = fixture(TestRepo::new(), "lmstudio", &base).await;
    route(
        &server,
        "/api/v1/models",
        json!({
            "models": [{"key": MODEL, "max_context_length": 131072, "loaded_instances": [
                {"id": MODEL, "config": {"context_length": 8192}},
            ]}],
        }),
    );
    assert_eq!(limit(&ws, "lmstudio").await, from_provider(8192));
    assert_eq!(server.metadata.lock().unwrap().len(), 1);

    route(
        &server,
        "/api/v1/models",
        json!({
            "models": [{"key": MODEL, "max_context_length": 131072, "loaded_instances": []}],
        }),
    );
    route(
        &server,
        "/api/v0/models",
        json!({
            "data": [{"id": MODEL, "loaded_context_length": 2048, "max_context_length": 131072}],
        }),
    );
    assert_eq!(limit(&ws, "lmstudio").await, from_provider(2048));

    route(
        &server,
        "/api/v0/models",
        json!({
            "data": [{"id": MODEL, "loaded_context_length": null, "max_context_length": 131072}],
        }),
    );
    assert_eq!(limit(&ws, "lmstudio").await, unknown());
}

#[tokio::test]
async fn ollama_prefers_the_loaded_model_and_then_explicit_serving_sizes() {
    let server = server().await;
    let base = format!("{}/v1", server.url);
    let ws = fixture(TestRepo::new(), "ollama", &base).await;
    route(
        &server,
        "/api/ps",
        json!({
            "models": [{"name": "other:latest", "context_length": 8192},
                       {"name": format!("{MODEL}:latest"), "context_length": 4096}],
        }),
    );
    assert_eq!(limit(&ws, "ollama").await, from_provider(4096));
    assert_eq!(server.metadata.lock().unwrap().len(), 1);

    route(&server, "/api/ps", json!({"models": []}));
    for (reply, expected) in [
        (json!({"serving_context_length": 2048}), Some(2048)),
        (json!({"num_ctx": 1024}), Some(1024)),
        (
            json!({"parameters": "temperature 0.4\nnum_ctx 512"}),
            Some(512),
        ),
        (
            json!({"model_info": {"llama.context_length": 131072}}),
            None,
        ),
    ] {
        route(&server, "/api/show", reply);
        assert_eq!(
            limit(&ws, "ollama").await,
            expected.map_or_else(unknown, from_provider)
        );
    }
    let seen = server.metadata.lock().unwrap();
    assert!(seen[0].starts_with("GET /api/ps "));
    let show = seen.last().unwrap();
    assert!(show.starts_with("POST /api/show "));
    let (_, body) = show.split_once("\r\n\r\n").unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(body).unwrap(),
        json!({"model": MODEL})
    );
}

#[tokio::test]
async fn local_only_does_not_show_a_cloud_alias_with_a_local_name() {
    let server = server().await;
    let ws = fixture(TestRepo::new(), "ollama", &server.url).await;
    let mut repo = ws.workspace.repo(&ws.id).unwrap();
    repo.ai_policy = AiPolicy::LocalOnly;
    ws.workspace.update(repo).unwrap();
    let name = format!("{MODEL}:latest");
    route(&server, "/api/ps", json!({"models": []}));
    route(&server, "/api/show", json!({"serving_context_length": 300}));
    *server.list.lock().unwrap() = json!({
        "models": [{"name": name, "remote_host": "https://example.invalid"}],
    });
    assert_eq!(limit(&ws, "ollama").await, unknown());
    assert_eq!(server.metadata.lock().unwrap().len(), 1);
    assert!(server.requests.lock().unwrap().is_empty());

    *server.list.lock().unwrap() = json!({"models": [{"name": name}]});
    assert_eq!(limit(&ws, "ollama").await, from_provider(300));
    assert_eq!(server.metadata.lock().unwrap().len(), 3);
}
