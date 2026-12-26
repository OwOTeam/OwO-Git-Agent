//! Asks a question the way the interface does, with a stand-in for the model.

use std::sync::Arc;

use owo_git_domain::chat::{Consent, Question};
use owo_git_domain::model::{Language, Settings};
use owo_git_engine::Result;
use owo_git_engine::ai::Progress;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Answered, ProviderChange, Workspace};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::TestRepo;
use super::server::{FakeServer, chat_reply, stream_of};

pub struct Fixture {
    pub repo: TestRepo,
    pub workspace: Arc<Workspace>,
    pub id: String,
    _home: tempfile::TempDir,
}

pub async fn fixture(repo: TestRepo, provider: &str, url: &str) -> Fixture {
    fixture_with(repo, provider, url, |workspace| workspace).await
}

/// The same with other stand-ins in the workspace.
pub async fn fixture_with(
    repo: TestRepo,
    provider: &str,
    url: &str,
    adapt: impl FnOnce(Workspace) -> Workspace,
) -> Fixture {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let workspace = Arc::new(adapt(workspace));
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

/// Asks, and answers every question of the model in the same way.
pub async fn ask(fixture: &Fixture, consent: Consent) -> (Result<Answered>, Vec<Question>, bool) {
    ask_while(fixture, consent, || ()).await
}

/// The same, but something happens before every answer to the model.
pub async fn ask_while(
    fixture: &Fixture,
    consent: Consent,
    meanwhile: impl Fn(),
) -> (Result<Answered>, Vec<Question>, bool) {
    let (progress, mut events) = mpsc::channel(8);
    let (workspace, id) = (Arc::clone(&fixture.workspace), fixture.id.clone());
    let answer = tokio::spawn(async move {
        workspace
            .ask_about(&id, None, "Why?", Language::English, &progress)
            .await
    });
    let (mut questions, mut changed) = (Vec::new(), false);
    while let Some(event) = events.recv().await {
        match event {
            Progress::Asks { id, question } => {
                questions.push(question);
                meanwhile();
                fixture.workspace.answer_chat(&id, consent).unwrap();
            }
            Progress::Changed => changed = true,
            _ => {}
        }
    }
    (answer.await.unwrap(), questions, changed)
}

pub fn chat_calls(calls: &[(&str, Value)]) -> Vec<Value> {
    let calls = calls.iter().enumerate().map(|(at, (name, input))| {
        json!({ "index": at, "id": format!("call_{at}"), "type": "function",
            "function": { "name": name, "arguments": input.to_string() } })
    });
    let calls: Vec<Value> = calls.collect();
    vec![
        json!({ "choices": [{ "delta": { "reasoning_content": "I need the file" } }] }),
        json!({ "choices": [{ "delta": { "content": "Let me look.", "tool_calls": calls } }] }),
        json!({ "choices": [{ "delta": {}, "finish_reason": "tool_calls" }],
            "usage": { "prompt_tokens": 10, "completion_tokens": 2 } }),
    ]
}

/// Calls the tools in the first round and answers in the second.
pub async fn chat_server(calls: &[(&str, Value)]) -> FakeServer {
    let mut last = chat_reply("Because.");
    last[2]["usage"] = json!({ "prompt_tokens": 20, "completion_tokens": 3 });
    let stream = "text/event-stream";
    FakeServer::in_turn(vec![
        (200, stream, stream_of(&chat_calls(calls))),
        (200, stream, stream_of(&last)),
    ])
    .await
}

/// The results the model got, in the order of its calls.
pub fn results(server: &FakeServer) -> Vec<String> {
    let body = server.body(1);
    let messages = body["messages"].as_array().unwrap().iter();
    messages
        .filter(|message| message["role"] == "tool")
        .map(|message| message["content"].as_str().unwrap().to_owned())
        .collect()
}
