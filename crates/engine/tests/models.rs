//! The three wire formats against a small local server.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;

use common::TestRepo;
use common::server::{FakeServer, chat_reply};
use owo_git_domain::advice::Strategy;
use owo_git_domain::model::{AiPolicy, Language, Settings};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{
    KeyChange, NewKey, ProviderChange, ProviderView, Rewriting, Workspace,
};
use serde_json::{Value, json};
use tokio::sync::mpsc;

struct Fixture {
    repo: TestRepo,
    workspace: Arc<Workspace>,
    id: String,
    _home: tempfile::TempDir,
}

async fn fixture(repo: TestRepo, provider: &str, url: &str) -> Fixture {
    let home = tempfile::tempdir().unwrap();
    let workspace = Arc::new(Workspace::open(Home::isolated_in(home.path())).unwrap());
    let id = workspace.add(&repo.path).await.unwrap().id;
    let change = ProviderChange {
        name: None,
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
        ("owo-ai-studio", chat_reply(text), "post /chat/completions"),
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
        let effort = match provider {
            "deepseek" => json!("low"),
            // Thinking takes too long on this computer for something this short.
            "owo-ai-studio" => json!("none"),
            _ => Value::Null,
        };
        assert_eq!(body["reasoning_effort"], effort, "{provider}");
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
        let answer =
            fixture
                .workspace
                .ask_about(&fixture.id, None, "?", Language::English, &progress);
        answer.await.unwrap_err().code
    };
    assert_eq!(ask().await, "ai_consent_needed");
    let (progress, _events) = mpsc::channel(1);
    let board = fixture
        .workspace
        .summarize_board(&fixture.id, Language::English, &progress);
    assert_eq!(board.await.unwrap_err().code, "ai_consent_needed");
    let mut entry = fixture.workspace.repo(&fixture.id).unwrap();
    entry.ai_policy = AiPolicy::LocalOnly;
    fixture.workspace.update(entry).unwrap();
    assert_eq!(ask().await, "ai_local_only");
}

#[tokio::test]
async fn a_private_provider_is_only_listed_once_it_is_set_up() {
    let listed = async |provider| {
        let it = fixture(TestRepo::new(), provider, "http://127.0.0.1:9/v1").await;
        let all = it.workspace.providers().await;
        all.iter().any(|view| view.spec.id == "owo-ai-studio")
    };
    assert!(!listed("ollama").await);
    assert!(listed("owo-ai-studio").await);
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
            name: None,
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
    let removed = fixture.workspace.remove_key("deepseek", "main").await;
    assert!(removed.unwrap().keys.is_empty());
}

#[tokio::test]
async fn a_provider_can_have_several_keys_with_names() {
    let server = FakeServer::start(200, "application/json", r#"{"data":[]}"#.to_owned()).await;
    let fixture = fixture(TestRepo::new(), "deepseek", &server.url).await;
    let workspace = &fixture.workspace;
    let sent = async || {
        let _ = workspace.provider_models("deepseek").await;
        let (head, _) = server.last_request();
        let key = head.split("bearer ").nth(1).unwrap();
        key.split_whitespace().next().unwrap().to_owned()
    };
    let names = |view: &ProviderView| -> Vec<(String, bool)> {
        let keys = view.keys.iter();
        keys.map(|key| (key.alias.clone(), key.used)).collect()
    };
    let named = |name: &str, used| (name.to_owned(), used);
    let change = |alias: &str, key: Option<&str>, used| KeyChange {
        alias: alias.to_owned(),
        key: key.map(str::to_owned),
        used,
    };

    let new = NewKey {
        alias: "Work".to_owned(),
        key: "work-key".to_owned(),
    };
    let view = workspace.add_key("deepseek", new).await.unwrap();
    assert_eq!(names(&view), [named("", true), named("Work", false)]);
    assert_eq!(sent().await, "test-key");
    let work = view.keys[1].id.clone();

    // The first one gets a name, the second one is used, also after a restart.
    let first = change("Private", None, false);
    workspace
        .change_key("deepseek", "main", first)
        .await
        .unwrap();
    let second = change("Work", None, true);
    workspace
        .change_key("deepseek", &work, second)
        .await
        .unwrap();
    assert_eq!(sent().await, "work-key");
    let again = Workspace::open(workspace.home().clone()).unwrap();
    let mut view = again.providers().await.into_iter();
    let view = view.find(|view| view.spec.id == "deepseek").unwrap();
    assert_eq!(names(&view), [named("Private", false), named("Work", true)]);
    let shown = serde_json::to_string(&view).unwrap();
    assert!(!shown.contains("work-key") && !shown.contains("test-key"));

    // The form with one field replaces the key in use, and no other.
    let form = ProviderChange {
        name: None,
        base_url: server.url.clone(),
        model: String::new(),
        key: Some("newer-key".to_owned()),
    };
    workspace.save_provider("deepseek", form).await.unwrap();
    assert_eq!(sent().await, "newer-key");

    // Without the key in use, the next one takes over.
    let view = workspace.remove_key("deepseek", &work).await.unwrap();
    assert_eq!(names(&view), [named("Private", true)]);
    assert_eq!(sent().await, "test-key");
    let saved = std::fs::read_to_string(workspace.home().config.join("keys.json")).unwrap();
    assert!(!saved.contains("newer-key"));

    let gone = workspace.remove_key("deepseek", &work).await.unwrap_err();
    assert_eq!(gone.code, "ai_key_missing");
    let long = change(&"x".repeat(41), None, false);
    let long = workspace.change_key("deepseek", "main", long).await;
    assert_eq!(long.unwrap_err().code, "bad_request");
}

#[tokio::test]
async fn rewrites_a_part_of_a_file_and_shows_the_difference() {
    let server =
        FakeServer::streaming(&chat_reply("```py\n  key = \"[[SECRET_1]]\"\n  b = 3\n```")).await;
    let fixture = fixture(TestRepo::new(), "ollama", &server.url).await;
    let (progress, _events) = mpsc::channel(16);
    let wanted = |path: &str| Rewriting {
        path: path.to_owned(),
        before: "a = 1\n".to_owned(),
        text: "  key = \"sk-abcdefghijklmnopqrstuvwxyz\"\n  b = 2\n".to_owned(),
        after: "c = 4\n".to_owned(),
        wish: "make b three".to_owned(),
    };
    let done = fixture
        .workspace
        .rewrite(&fixture.id, wanted("a.py"), &progress);
    let done = done.await.unwrap();
    // The secret stays here and comes back where it was.
    assert_eq!(
        done.text,
        "  key = \"sk-abcdefghijklmnopqrstuvwxyz\"\n  b = 3\n"
    );
    let (_, body) = server.last_request();
    assert!(!body.to_string().contains("abcdefghijklmnopqrstuvwxyz"));
    assert!(body.to_string().contains("make b three"));
    let lines = &done.diff.hunks[0].lines;
    assert_eq!(done.diff.path, "a.py");
    assert_eq!(lines.len(), 5);
    let secret = fixture
        .workspace
        .rewrite(&fixture.id, wanted(".env"), &progress);
    assert_eq!(secret.await.unwrap_err().code, "ai_sensitive_file");
}
