//! What is written down about requests to models.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::server::FakeServer;
use owo_git_domain::model::{Language, ModelChoice, Settings};
use owo_git_domain::prices::Price;
use owo_git_domain::time::rfc3339;
use owo_git_domain::usage::{Feature, Tokens};
use owo_git_domain::zone::Zone;
use owo_git_engine::ai::{Connection, Progress, connect, find_provider};
use owo_git_engine::ledger::{Ledger, now};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{ProviderChange, Workspace};
use serde_json::{Value, json};
use tokio::sync::mpsc;

async fn use_provider(workspace: &Workspace, provider: &str, url: &str, model: &str) {
    let change = ProviderChange {
        name: None,
        base_url: url.to_owned(),
        model: model.to_owned(),
        key: Some("test-key".to_owned()),
    };
    workspace.save_provider(provider, change).await.unwrap();
}

fn use_as_default(workspace: &Workspace, provider: &str) {
    let settings = Settings {
        default_provider: Some(provider.to_owned()),
        ..Settings::default()
    };
    workspace.save_settings(settings).unwrap();
}

fn tokens(input: u64, cached: u64, cache_write: u64, output: u64) -> Tokens {
    Tokens {
        input,
        cached,
        cache_write,
        output,
    }
}

/// The answer "OK" with the usage as each provider reports it.
fn answers() -> [(&'static str, Vec<Value>, Tokens); 4] {
    let text = json!({ "choices": [{ "delta": { "content": "OK" } }] });
    let end = json!([{ "delta": { "content": "" }, "finish_reason": "stop" }]);
    let deepseek = json!({ "choices": end, "usage": {
        "prompt_tokens": 100, "completion_tokens": 7, "total_tokens": 107,
        "prompt_cache_hit_tokens": 60, "prompt_cache_miss_tokens": 40 } });
    // Others send the usage in a piece of its own.
    let ending = json!({ "choices": end });
    let alone = json!({ "choices": [], "usage": {
        "prompt_tokens": 100, "completion_tokens": 7,
        "prompt_tokens_details": { "cached_tokens": 10 } } });
    let openai = json!({ "type": "response.completed", "response": { "usage": {
        "input_tokens": 100, "output_tokens": 7,
        "input_tokens_details": { "cached_tokens": 50, "cache_write_tokens": 20 } } } });
    let start = json!({ "type": "message_start", "message": {
        "id": "msg_1", "type": "message", "role": "assistant", "model": "large", "content": [],
        "stop_reason": null, "stop_sequence": null, "stop_details": null, "container": null,
        "context_management": null, "diagnostics": null,
        "usage": { "input_tokens": 30, "cache_read_input_tokens": 60,
                   "cache_creation_input_tokens": 10, "output_tokens": 1 } } });
    vec![
        (
            "deepseek",
            vec![text.clone(), deepseek],
            tokens(40, 60, 0, 7),
        ),
        ("ollama", vec![text, ending, alone], tokens(90, 10, 0, 7)),
        (
            "openai",
            vec![
                json!({ "type": "response.output_text.delta", "delta": "OK" }),
                openai,
            ],
            tokens(30, 50, 20, 7),
        ),
        (
            "anthropic",
            vec![
                start,
                json!({ "type": "content_block_start", "index": 0,
                        "content_block": { "type": "text", "text": "", "citations": null } }),
                json!({ "type": "content_block_delta", "index": 0,
                        "delta": { "type": "text_delta", "text": "OK" } }),
                json!({ "type": "content_block_stop", "index": 0 }),
                json!({ "type": "message_delta", "context_management": null,
                        "delta": { "stop_reason": "end_turn", "stop_sequence": null,
                                   "stop_details": null, "container": null },
                        "usage": { "output_tokens": 7 } }),
                json!({ "type": "message_stop" }),
            ],
            tokens(30, 60, 10, 7),
        ),
    ]
    .try_into()
    .unwrap()
}

#[tokio::test]
async fn every_provider_reports_its_usage_in_its_own_way() {
    for (provider, events, expected) in answers() {
        let server = FakeServer::streaming(&events).await;
        let home = tempfile::tempdir().unwrap();
        let home = Home::isolated_in(home.path());
        let workspace = Workspace::open(home.clone()).unwrap();
        use_provider(&workspace, provider, &server.url, "large").await;
        workspace.test_provider(provider).await.unwrap();
        let records = Ledger::open(&home).unwrap().records(0, now() + 1).unwrap();
        assert_eq!(records.len(), 1, "{provider}");
        assert_eq!(records[0].tokens, Some(expected), "{provider}");
        assert_eq!(records[0].feature, Feature::Test);
        // The stand-in runs on this computer.
        assert_eq!((records[0].local, records[0].cost), (true, Some(0)));
        assert!(records[0].time >= records[0].writing && records[0].writing.is_some());
    }
}

#[tokio::test]
async fn failed_and_stopped_requests_are_counted_when_they_reached_the_model() {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let workspace = std::sync::Arc::new(workspace);
    let cut = json!({ "choices": [{ "delta": { "content": "x" }, "finish_reason": "length" }],
                      "usage": { "prompt_tokens": 5, "completion_tokens": 3 } });
    let server = FakeServer::streaming(&[cut]).await;
    use_provider(&workspace, "ollama", &server.url, "large").await;
    let error = workspace.test_provider("ollama").await.unwrap_err();
    assert_eq!(error.code, "ai_reply_cut");
    assert_eq!(
        workspace
            .usage(1, &Zone::default(), false)
            .unwrap()
            .total
            .output,
        3
    );

    // Refused at the door: nothing was used. The wish for the usage could be
    // the reason, so it is sent once more without.
    let body = json!({ "error": { "message": "unknown field" } }).to_string();
    let server = FakeServer::start(400, "application/json", body).await;
    use_provider(&workspace, "ollama", &server.url, "large").await;
    let error = workspace.test_provider("ollama").await.unwrap_err();
    assert_eq!(error.code, "ai_bad_request");
    assert!(server.last_request().1.get("stream_options").is_none());
    assert_eq!(
        workspace
            .usage(1, &Zone::default(), false)
            .unwrap()
            .total
            .requests,
        1
    );
    // Nobody is there at all.
    use_provider(&workspace, "ollama", "http://127.0.0.1:9", "large").await;
    for _ in 0..2 {
        let error = workspace.test_provider("ollama").await.unwrap_err();
        assert_eq!(error.code, "ai_unreachable");
    }
    let usage = workspace.usage(1, &Zone::default(), false).unwrap();
    assert_eq!((usage.total.requests, usage.total.unpriced), (1, 0));
    let failures = usage.failures.iter().map(|it| (&*it.code, it.requests));
    assert_eq!(
        failures.collect::<Vec<_>>(),
        [
            ("ai_unreachable", 2),
            ("ai_bad_request", 1),
            ("ai_reply_cut", 1)
        ]
    );

    // The user closed the window: nobody receives the progress.
    let text = json!({ "choices": [{ "delta": { "content": "half" } }] });
    let server = FakeServer::streaming(&[text]).await;
    use_provider(&workspace, "ollama", &server.url, "large").await;
    use_as_default(&workspace, "ollama");
    let repo = TestRepo::new();
    let id = workspace.add(&repo.path).await.unwrap().id;
    let (progress, mut events) = mpsc::channel(1);
    let ask = workspace.ask_about(&id, None, "Why?", Language::English, &progress);
    // Leave after learning where it runs, before receiving any of the text.
    let leave = async move {
        assert_eq!(events.recv().await, Some(Progress::Model { local: true }));
    };
    let (stopped, ()) = tokio::join!(ask, leave);
    assert_eq!(stopped.unwrap_err().code, "cancelled");
    let usage = workspace.usage(1, &Zone::default(), false).unwrap();
    assert_eq!(usage.total.requests, 2);
    assert_eq!(usage.projects.len(), 2);
    // To stop is no failure.
    assert_eq!(usage.failures.len(), 3);
}

#[tokio::test]
async fn reads_what_earlier_versions_wrote() {
    let folder = tempfile::tempdir().unwrap();
    let old = json!({ "at": now() - 60, "project": "", "provider": "ollama", "model": "small",
        "local": true, "feature": "chat", "cost": 0,
        "tokens": { "input": 10, "cached": 0, "cache_write": 0, "output": 5 } });
    let mut new = old.clone();
    new["time"] = json!(3000);
    new["writing"] = json!(2000);
    let mut refused = old.clone();
    refused["tokens"] = Value::Null;
    refused["failed"] = json!("ai_unreachable");
    refused["reached"] = json!(false);
    std::fs::create_dir(folder.path().join("usage")).unwrap();
    for line in [old, new, refused] {
        let month = &rfc3339(line["at"].as_i64().unwrap())[..7];
        let file = folder.path().join(format!("usage/{month}.jsonl"));
        let before = std::fs::read_to_string(&file).unwrap_or_default();
        std::fs::write(file, format!("{before}{line}\n")).unwrap();
    }
    let workspace = Workspace::open(Home::isolated_in(folder.path())).unwrap();
    let usage = workspace.usage(2, &Zone::default(), false).unwrap();
    let [model] = &usage.models[..] else {
        panic!("{:?}", usage.models)
    };
    // The time is only that of one of them.
    assert_eq!(
        (model.sum.requests, model.time, model.timed),
        (2, Some(3000), 1)
    );
    assert_eq!(model.speed, Some(2.5));
    assert_eq!(usage.failures.len(), 1);
}

#[tokio::test]
async fn a_project_can_ask_another_model_than_the_usual_one() {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let workspace = std::sync::Arc::new(workspace);
    let answer = |text: &str| {
        let choices = json!([{ "delta": { "content": text }, "finish_reason": "stop" }]);
        [json!({ "choices": choices })]
    };
    let usual = FakeServer::streaming(&answer("usual")).await;
    let other = FakeServer::streaming(&answer("other")).await;
    use_provider(&workspace, "ollama", &usual.url, "small").await;
    use_provider(&workspace, "custom", &other.url, "from the settings").await;
    use_as_default(&workspace, "ollama");
    let repo = TestRepo::new();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    let id = entry.id.clone();
    let (progress, _events) = mpsc::channel(64);
    let ask = async |chat: Option<&str>| {
        let answer = workspace.ask_about(&id, chat, "Why?", Language::English, &progress);
        answer.await.unwrap()
    };
    let first = ask(None).await;
    assert_eq!(
        (first.text.as_str(), first.source.model.as_str()),
        ("usual", "small")
    );

    entry.chat_model = Some(ModelChoice {
        provider: "custom".to_owned(),
        model: "large".to_owned(),
    });
    workspace.update(entry).unwrap();
    let second = ask(Some(&first.chat.id)).await;
    assert_eq!(second.text, "other");
    let (_, body) = other.last_request();
    assert_eq!(body["model"], "large");
    // The model hears what was said, not who said it or what it cost.
    assert!(!body.to_string().contains("small"));
    let chat = workspace.chat(&id, &first.chat.id).unwrap();
    let models = chat
        .messages
        .iter()
        .map(|said| said.source.as_ref().map(|s| s.model.as_str()));
    let models: Vec<_> = models.collect();
    assert_eq!(models, [None, Some("small"), None, Some("large")]);
    // Everything else still goes to the usual model.
    repo.write("x.txt", "x\n");
    repo.git(&["add", "--all"]);
    let message = workspace.write_commit_message(&id, Language::English, &progress);
    assert_eq!(message.await.unwrap(), "usual");
}

#[tokio::test]
async fn costs_follow_the_price_of_the_moment_and_the_one_of_the_user() {
    let folder = tempfile::tempdir().unwrap();
    let home = Home::isolated_in(folder.path());
    let workspace = Workspace::open(home.clone()).unwrap();
    let ledger = Ledger::open(&home).unwrap();
    let used = |provider: &str, url: Option<&str>, model: &str| {
        let spec = find_provider(provider).unwrap();
        let model = connect(Connection {
            base_url: url.unwrap_or(spec.base_url).to_owned(),
            model: model.to_owned(),
            key: Some("key".to_owned()),
            key_id: "main".to_owned(),
            spec,
        });
        let model = model.unwrap();
        let mut entry = ledger.begin(&model, "", Feature::Chat);
        entry.bill.reached = true;
        entry.bill.tokens = Some(tokens(1000, 0, 0, 100));
        entry.record().cost
    };
    let sonnet = "claude-sonnet-5-6";
    assert_eq!(used("anthropic", None, sonnet), Some(3_000_000));
    // Another service has its own prices.
    let elsewhere = Some("https://gateway.example.com");
    assert_eq!(used("anthropic", elsewhere, sonnet), None);
    assert_eq!(used("custom", elsewhere, "large"), None);
    let usage = workspace.usage(7, &Zone::fixed(120), false).unwrap();
    assert_eq!((usage.total.cost, usage.total.unpriced), (3_000_000, 2));

    // A price that is entered later counts for what had none.
    let price = Price {
        input: 10,
        cached: 1,
        cache_write: 10,
        output: 20,
    };
    workspace.set_price("custom", "large", Some(price)).unwrap();
    let usage = workspace.usage(7, &Zone::fixed(120), false).unwrap();
    assert_eq!((usage.total.cost, usage.total.unpriced), (3_012_000, 1));
    let custom = usage.models.iter().find(|item| item.provider == "custom");
    assert!(custom.unwrap().own_price);
    workspace.set_price("custom", "large", None).unwrap();
    assert_eq!(
        workspace
            .usage(7, &Zone::fixed(120), false)
            .unwrap()
            .total
            .unpriced,
        2
    );

    // A line that was cut off does not hide the others.
    let file = std::fs::read_dir(folder.path().join("usage")).unwrap();
    let file = file.flatten().next().unwrap().path();
    let mut text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.lines().count(), 3);
    text.push_str("{\"at\":17");
    std::fs::write(&file, text).unwrap();
    assert_eq!(
        workspace
            .usage(7, &Zone::fixed(120), false)
            .unwrap()
            .total
            .requests,
        3
    );
    assert_eq!(
        workspace
            .usage(0, &Zone::default(), false)
            .unwrap_err()
            .code,
        "bad_request"
    );
}
