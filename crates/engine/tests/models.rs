//! The three wire formats against a small local server.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::{Arc, Mutex};

use common::TestRepo;
use owo_git_domain::advice::Strategy;
use owo_git_domain::model::{AiPolicy, Language, Settings};
use owo_git_engine::ai::{Message, Speaker};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{ProviderChange, Workspace};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

/// Answers every request with the same text and remembers what it received.
struct FakeServer {
    url: String,
    requests: Arc<Mutex<Vec<String>>>,
}

impl FakeServer {
    async fn start(status: u16, content_type: &'static str, body: String) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut data = Vec::new();
                let mut buffer = [0; 4096];
                while !is_complete(&data) {
                    match socket.read(&mut buffer).await {
                        Ok(0) | Err(_) => break,
                        Ok(count) => data.extend_from_slice(&buffer[..count]),
                    }
                }
                seen.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&data).into_owned());
                let head = format!(
                    "HTTP/1.1 {status} X\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(format!("{head}{body}").as_bytes()).await;
            }
        });
        FakeServer { url, requests }
    }

    async fn streaming(events: &[Value]) -> Self {
        let mut body = String::new();
        for event in events {
            if let Some(kind) = event["type"].as_str() {
                body.push_str(&format!("event: {kind}\n"));
            }
            body.push_str(&format!("data: {event}\n\n"));
        }
        body.push_str("data: [DONE]\n\n");
        FakeServer::start(200, "text/event-stream", body).await
    }

    fn last_request(&self) -> (String, Value) {
        let request = self.requests.lock().unwrap().last().unwrap().clone();
        let (head, body) = request.split_once("\r\n\r\n").unwrap();
        (
            head.to_lowercase(),
            serde_json::from_str(body).unwrap_or_default(),
        )
    }
}

fn is_complete(data: &[u8]) -> bool {
    let text = String::from_utf8_lossy(data);
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        return false;
    };
    let length = head.lines().find_map(|line| {
        line.to_lowercase()
            .strip_prefix("content-length:")
            .map(|n| n.trim().parse::<usize>().unwrap())
    });
    body.len() >= length.unwrap_or(0)
}

struct Fixture {
    repo: TestRepo,
    workspace: Workspace,
    id: String,
    _home: tempfile::TempDir,
}

async fn fixture(repo: TestRepo, provider: &str, url: &str) -> Fixture {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    let change = ProviderChange {
        base_url: url.to_owned(),
        model: "test-model".to_owned(),
        key: Some("test-key".to_owned()),
    };
    workspace.save_provider(provider, change).await.unwrap();
    let settings = Settings {
        default_provider: Some(provider.to_owned()),
        ..Settings::default()
    };
    workspace.save_settings(settings).unwrap();
    Fixture {
        repo,
        workspace,
        id,
        _home: home,
    }
}

fn chat_reply(text: &str) -> Vec<Value> {
    vec![
        json!({ "choices": [{ "delta": { "reasoning_content": "hm" } }] }),
        json!({ "choices": [{ "delta": { "content": text } }] }),
        json!({ "choices": [{ "delta": {}, "finish_reason": "stop" }] }),
    ]
}

fn responses_reply(text: &str) -> Vec<Value> {
    vec![
        json!({ "type": "response.created" }),
        json!({ "type": "response.output_text.delta", "delta": text }),
        json!({ "type": "response.completed", "response": {} }),
    ]
}

fn anthropic_reply(text: &str) -> Vec<Value> {
    vec![
        json!({ "type": "message_start", "message": {
            "id": "msg_1", "type": "message", "role": "assistant", "model": "test-model", "content": [],
            "stop_reason": null, "stop_sequence": null, "stop_details": null, "container": null,
            "context_management": null, "diagnostics": null,
            "usage": { "input_tokens": 1, "output_tokens": 1 } } }),
        json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text", "text": "", "citations": null } }),
        json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "text_delta", "text": text } }),
        json!({ "type": "content_block_stop", "index": 0 }),
        json!({ "type": "message_delta", "delta": { "stop_reason": "end_turn", "stop_sequence": null, "stop_details": null, "container": null },
                "context_management": null, "usage": { "output_tokens": 5 } }),
        json!({ "type": "message_stop" }),
    ]
}

#[tokio::test]
async fn every_wire_format_writes_a_commit_message() {
    let text = "feat: add x";
    for (provider, events, path) in [
        ("deepseek", chat_reply(text), "post /chat/completions"),
        ("ollama", chat_reply(text), "post /chat/completions"),
        ("openai", responses_reply(text), "post /responses"),
        ("anthropic", anthropic_reply(text), "post /v1/messages"),
    ] {
        let server = FakeServer::streaming(&events).await;
        let repo = TestRepo::new();
        repo.write("x.txt", "content of x\n");
        repo.write(".env", "PASSWORD=hunter2\n");
        repo.write("c.py", "token = \"abcdefghijkl\"\n");
        repo.git(&["add", "--all"]);
        let fixture = fixture(repo, provider, &server.url).await;
        let (progress, mut events) = mpsc::channel(16);
        let reply = fixture
            .workspace
            .write_commit_message(&fixture.id, Language::German, &progress)
            .await
            .unwrap_or_else(|error| panic!("{provider}: {error}"));
        assert_eq!(reply, text, "{provider}");
        assert!(events.try_recv().is_ok(), "{provider} reports progress");

        let (head, body) = server.last_request();
        assert!(head.starts_with(path), "{provider}: {head}");
        assert!(head.contains("test-key"), "{provider} sends the key");
        let body = body.to_string();
        assert!(
            body.contains("content of x") && body.contains("German"),
            "{provider}"
        );
        assert!(body.contains("content withheld: .env"), "{provider}");
        assert!(
            !body.contains("hunter2") && !body.contains("abcdefghijkl"),
            "{provider}"
        );
    }
}

#[tokio::test]
async fn suggests_a_resolution_without_writing_it() {
    let reply = json!({
        "summary": "Beide Seiten ändern Zeile 2.",
        "checks": ["Test ausführen"],
        "conflicts": [{ "number": 1, "choice": "custom", "content": "MAIN and TOPIC", "reason": "r", "confidence": "medium" }]
    });
    for (provider, events) in [
        ("deepseek", chat_reply(&reply.to_string())),
        ("ollama", chat_reply(&reply.to_string())),
        ("openai", responses_reply(&reply.to_string())),
        ("anthropic", anthropic_reply(&reply.to_string())),
    ] {
        let server = FakeServer::streaming(&events).await;
        let fixture = fixture(TestRepo::diverged(), provider, &server.url).await;
        let git = fixture.repo.engine();
        git.integrate("main", Strategy::Rebase, false)
            .await
            .unwrap();
        let before = fixture.repo.read("file.txt");
        let (progress, _events) = mpsc::channel(16);
        let suggestion = fixture
            .workspace
            .suggest_resolution(&fixture.id, "file.txt", Language::German, &progress)
            .await
            .unwrap_or_else(|error| panic!("{provider}: {error}"));
        assert_eq!(suggestion.blocks[0].text, "MAIN and TOPIC\n");
        assert_eq!(fixture.repo.read("file.txt"), before);

        let (_, body) = server.last_request();
        let body = body.to_string();
        assert!(
            body.contains("own commit that is being moved"),
            "{provider}"
        );
        assert!(body.contains("main: change b"), "{provider}");
        assert!(
            body.contains("confidence"),
            "{provider} receives the schema"
        );
    }
}

#[tokio::test]
async fn failures_have_clear_codes() {
    let cut = json!({ "choices": [{ "delta": { "content": "x" }, "finish_reason": "length" }] });
    let lost = json!({ "choices": [{ "delta": { "content": "half" } }] });
    let refused = json!({ "type": "response.refusal.delta", "delta": "no" });
    let done = json!({ "type": "response.completed" });
    let error_body = || json!({ "error": { "message": "bad key" } }).to_string();
    let cases = [
        (
            "deepseek",
            FakeServer::streaming(&[cut]).await,
            "ai_reply_cut",
        ),
        (
            "deepseek",
            FakeServer::streaming(&[lost]).await,
            "ai_interrupted",
        ),
        (
            "openai",
            FakeServer::streaming(&[refused, done]).await,
            "ai_refused",
        ),
        (
            "openai",
            FakeServer::start(401, "application/json", error_body()).await,
            "ai_key_rejected",
        ),
        (
            "deepseek",
            FakeServer::start(402, "application/json", error_body()).await,
            "ai_no_credit",
        ),
        (
            "anthropic",
            FakeServer::start(401, "application/json", error_body()).await,
            "ai_key_rejected",
        ),
    ];
    for (provider, server, code) in cases {
        let fixture = fixture(TestRepo::new(), provider, &server.url).await;
        let error = fixture.workspace.test_provider(provider).await.unwrap_err();
        assert_eq!(error.code, code, "{provider}: {error}");
        assert!(!error.to_string().contains("test-key"));
    }
}

#[tokio::test]
async fn a_project_decides_what_leaves_the_computer() {
    let fixture = fixture(TestRepo::new(), "deepseek", "https://api.deepseek.com").await;
    let ask = async || {
        let (progress, _events) = mpsc::channel(16);
        let question = vec![Message {
            speaker: Speaker::User,
            text: "?".to_owned(),
        }];
        let answer = fixture
            .workspace
            .chat(&fixture.id, question, Language::English, &progress);
        answer.await.unwrap_err().code
    };
    assert_eq!(ask().await, "ai_consent_needed");
    let mut entry = fixture.workspace.repo(&fixture.id).unwrap();
    entry.ai_policy = AiPolicy::LocalOnly;
    fixture.workspace.update(entry).unwrap();
    assert_eq!(ask().await, "ai_local_only");
}

#[tokio::test]
async fn keys_stay_private_and_unsafe_addresses_are_refused() {
    let fixture = fixture(TestRepo::new(), "deepseek", "https://api.deepseek.com").await;
    let views = serde_json::to_string(&fixture.workspace.providers().await).unwrap();
    assert!(!views.contains("test-key") && views.contains("\"key_place\":\"file\""));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let file = fixture.workspace.home().config.join("keys.json");
        assert_eq!(
            std::fs::metadata(file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    for (url, code) in [
        ("http://example.com/v1", "ai_insecure_url"),
        ("ftp://x", "ai_bad_url"),
        ("x", "ai_bad_url"),
    ] {
        let change = ProviderChange {
            base_url: url.to_owned(),
            model: String::new(),
            key: None,
        };
        assert_eq!(
            fixture
                .workspace
                .save_provider("custom", change)
                .await
                .unwrap_err()
                .code,
            code
        );
    }
    let view = fixture.workspace.forget_key("deepseek").await.unwrap();
    assert!(view.key_place != Some(owo_git_engine::store::KeyPlace::File));
}
