use super::*;
use owo_git_domain::task::Permission;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

pub(super) async fn fake_start(status: u16, mime: &'static str, body: String) -> FakeServer {
    fake_replies(vec![(status, mime, body)]).await
}

pub(super) async fn fake_stream(events: &[Value]) -> FakeServer {
    fake_start(200, SSE, stream_of(events)).await
}

const PATHS: [&str; 3] = ["/api/show", "/api/v0/models", "/v1/models"];

pub(super) async fn fake_replies(answers: Vec<(u16, &'static str, String)>) -> FakeServer {
    let fake = FakeServer::in_turn(answers).await;
    for path in PATHS {
        fake.routes
            .lock()
            .unwrap()
            .insert(path.into(), (404, Value::Null));
    }
    fake
}

pub(super) async fn answer_tags(listener: &TcpListener) {
    let (mut socket, _) = listener.accept().await.unwrap();
    let mut request = Vec::new();
    while !request.ends_with(b"\r\n\r\n") {
        let mut bytes = [0; 1024];
        let n = socket.read(&mut bytes).await.unwrap();
        assert!(n > 0);
        request.extend_from_slice(&bytes[..n]);
    }
    assert!(request.starts_with(b"GET /api/tags "));
    socket
        .write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\nContent-Length: 0\r\n\r\n")
        .await
        .unwrap();
}

pub(super) async fn answer_context(listener: &TcpListener) {
    let (mut socket, _) = listener.accept().await.unwrap();
    let mut request = Vec::new();
    loop {
        let mut bytes = [0; 1024];
        let n = socket.read(&mut bytes).await.unwrap();
        assert!(n > 0);
        request.extend_from_slice(&bytes[..n]);
        if let Some((head, body)) = String::from_utf8_lossy(&request).split_once("\r\n\r\n")
            && let Ok(value) = serde_json::from_str::<Value>(body)
        {
            assert!(head.starts_with("POST /api/show "));
            assert!(value["model"] == "m" || value["model"] == "bound");
            break;
        }
    }
    let body = json!({"model_info":{"test.context_length":65536},"parameters":"temperature 0.1\nnum_ctx 8192"});
    let reply = format!("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{body}");
    socket.write_all(reply.as_bytes()).await.unwrap();
}

#[tokio::test]
async fn metadata_is_ordered_scoped_and_read_once_per_trial_or_turn() {
    for (index, model, expected) in [
        (
            0,
            json!({"model_info":{"a.context_length":65536},"parameters":"num_ctx 4096"}),
            4096,
        ),
        (0, json!({"model_info":{"b.context_length":65536}}), 65536),
        (
            1,
            json!({"loaded_context_length":16384,"max_context_length":65536}),
            16384,
        ),
        (1, json!({"max_context_length":65536}), 65536),
        (
            2,
            json!({"context_length":4096,"context_window":16384,"max_input_tokens":65536}),
            4096,
        ),
        (
            2,
            json!({"context_window":16384,"max_input_tokens":65536}),
            16384,
        ),
        (2, json!({"max_input_tokens":65536}), 65536),
        (2, json!({"context_length":0}), 32768),
    ] {
        let fake = fake_stream(&chat_reply("ok")).await;
        let mut item = model;
        if index > 0 {
            item["id"] = json!("bound");
            item = json!({"data":[{"id":"other","context_length":5,"max_context_length":6},item]});
        }
        fake.routes
            .lock()
            .unwrap()
            .insert(PATHS[index].into(), (200, item));
        let test = Test::new("custom", &format!("{}/v1", fake.url), AiPolicy::Allow).await;
        let ws = &test.workspace;
        let trial = ws.tries_tools("custom", "bound").await.unwrap();
        assert_eq!(trial.context.tokens, expected);
        assert_eq!(trial.context.known, expected != 32768);
        assert_eq!(trial.warnings.contains(&"small_context"), expected < 16384);
        assert_eq!(trial, ws.tries_tools("custom", "bound").await.unwrap());
        assert_eq!(fake.metadata.lock().unwrap().len(), index + 1);
        let ticket = test.ticket("custom").await;
        assert_eq!(ticket.context, trial.context);
        let home = ws.codex_home(&ticket, 1, Permission::Plan).unwrap();
        let config = std::fs::read_to_string(home.path().join("config.toml")).unwrap();
        assert!(config.contains(&format!("model_context_window = {expected}")));
        for _ in 0..2 {
            assert!(test.send(&ticket, request()).await.1.is_none());
        }
        assert_eq!(test.bills().len(), 3);
        let lookups = fake.metadata.lock().unwrap();
        assert_eq!(lookups.len(), 2 * (index + 1));
        for (i, request) in lookups.iter().enumerate() {
            let at = i % (index + 1);
            assert_eq!(request.split_whitespace().nth(1).unwrap(), PATHS[at]);
            assert!(!request.contains(&test.id) && !request.contains("question"));
            if at == 0 {
                assert!(request.starts_with("POST "));
                assert!(request.ends_with(r#"{"model":"bound"}"#));
            } else {
                assert!(request.starts_with("GET "));
            }
        }
    }
}

#[tokio::test]
async fn local_only_checks_tags_under_every_provider_name() {
    for provider in ["custom", "lmstudio", "openai", "ollama"] {
        // Only OpenAI is spoken to in its own format.
        let reply = if provider == "openai" {
            native(&[json!({"type":"message","id":"m","role":"assistant",
                "content":[{"type":"output_text","text":"ok"}]})])
        } else {
            chat_reply("ok")
        };
        let fake = fake_stream(&reply).await;
        let test = Test::new(provider, &format!("{}/v1", fake.url), AiPolicy::LocalOnly).await;
        let ws = &test.workspace;
        let tags_reads = || {
            fake.metadata
                .lock()
                .unwrap()
                .iter()
                .filter(|line| line.starts_with("GET /api/tags "))
                .count()
        };
        let tags = |status, body| {
            fake.routes
                .lock()
                .unwrap()
                .insert("/api/tags".into(), (status, body));
        };
        for (status, reply) in [
            (
                200,
                json!({"models":[{"name":"bound","remote_host":"elsewhere"}]}),
            ),
            (
                200,
                json!({"models":[{"name":"bound","remote_host":false}]}),
            ),
            (200, json!({"models":[{"name":"other"}]})),
            (200, json!({})),
            (401, json!({})),
            (500, json!({})),
        ] {
            tags(status, reply);
            assert!(
                ws.relay_ticket(&test.id, "t", provider, "bound")
                    .await
                    .is_err()
            );
        }
        tags(404, Value::Null);
        assert_eq!(tags_reads(), 6);
        assert!(
            ws.relay_ticket(&test.id, "t", provider, "bound:cloud")
                .await
                .is_err()
        );
        // A cloud suffix already proves that the model cannot run locally.
        assert_eq!(tags_reads(), 6);
        let missing_tags = ws.relay_ticket(&test.id, "t", provider, "bound").await;
        assert_eq!(missing_tags.is_err(), provider == "ollama");
        drop(missing_tags);
        assert_eq!(tags_reads(), 7);
        tags(200, json!({"models":[{"name":"bound"}]}));
        let ticket = test.ticket(provider).await;
        assert_eq!(tags_reads(), 8);
        assert!(test.send(&ticket, request()).await.1.is_none());
        assert_eq!(tags_reads(), 9);
        tags(
            200,
            json!({"models":[{"name":"bound:latest","remote_host":"cloud"}]}),
        );
        assert_eq!(
            test.send(&ticket, request()).await.1.unwrap().code,
            "ai_local_only"
        );
        assert!(ws.relay_access(ticket.id(), ticket.word()).is_err());
        assert_eq!(fake.requests.lock().unwrap().len(), 1);
        assert_eq!(tags_reads(), 10);
    }
}

#[tokio::test]
async fn an_invalid_duplicate_cannot_hide_a_remote_alias_from_chat_or_tasks() {
    let fake = fake_stream(&[]).await;
    *fake.list.lock().unwrap() = json!({"models":[
        {"name":"bound","remote_host":false},
        {"name":"bound:latest","remote_host":"elsewhere"}
    ]});
    let connection = owo_git_engine::ai::Connection {
        base_url: format!("{}/v1", fake.url),
        model: "bound".into(),
        key: None,
        key_id: String::new(),
        spec: owo_git_engine::ai::find_provider("ollama").unwrap(),
    };
    assert!(!connection.stays_here().await);
    let test = Test::new("ollama", &connection.base_url, AiPolicy::LocalOnly).await;
    assert!(
        test.workspace
            .relay_ticket(&test.id, "t", "ollama", "bound")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn silence_or_a_closed_port_is_not_a_missing_tags_route() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let test = Test::new("custom", &url, AiPolicy::LocalOnly).await;
    for port in [Some(listener), None] {
        assert!(
            test.workspace
                .relay_ticket(&test.id, "t", "custom", "bound")
                .await
                .is_err()
        );
        drop(port);
    }
}
