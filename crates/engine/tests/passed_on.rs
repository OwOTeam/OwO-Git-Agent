//! A model can run somewhere else although its server is on this computer.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::asking::fixture;
use common::server::{FakeServer, chat_reply};
use owo_git_domain::model::{AiPolicy, Language};
use owo_git_domain::zone::Zone;
use owo_git_engine::workspace::ProviderChange;
use serde_json::json;
use tokio::sync::mpsc;

/// Ollama on this computer passes some models on to its own servers.
#[tokio::test]
async fn a_model_that_runs_elsewhere_is_not_local() {
    let server = FakeServer::streaming(&chat_reply("ok")).await;
    let there = json!({ "name": "helper:latest", "remote_host": "https://ollama.com:443" });
    let here = json!({ "name": "small:latest" });
    *server.list.lock().unwrap() = json!({ "models": [there, here] });
    let fixture = fixture(TestRepo::new(), "ollama", &format!("{}/v1", server.url)).await;
    let ask = async |model: &str, policy| {
        let change = ProviderChange {
            name: None,
            base_url: format!("{}/v1", server.url),
            model: model.to_owned(),
            key: None,
        };
        let workspace = &fixture.workspace;
        workspace.save_provider("ollama", change).await.unwrap();
        let mut entry = workspace.repo(&fixture.id).unwrap();
        entry.ai_policy = policy;
        workspace.update(entry).unwrap();
        let (progress, _events) = mpsc::channel(64);
        let answer = workspace.ask_about(&fixture.id, None, "?", Language::English, &progress);
        answer.await.map(|_| ()).map_err(|error| error.code)
    };
    // The third one is a copy with a name that says nothing.
    for model in ["gemma4:cloud", "gpt-oss:120b-cloud", "helper"] {
        let refused = ask(model, AiPolicy::LocalOnly).await;
        assert_eq!(refused, Err("ai_local_only"), "{model}");
        let asked = ask(model, AiPolicy::Ask).await;
        assert_eq!(asked, Err("ai_consent_needed"), "{model}");
    }
    assert!(server.requests.lock().unwrap().is_empty());

    assert_eq!(ask("small", AiPolicy::LocalOnly).await, Ok(()));
    assert_eq!(ask("helper", AiPolicy::Allow).await, Ok(()));
    let usage = fixture.workspace.usage(7, &Zone::default(), false).unwrap();
    let local = |name: &str| usage.models.iter().find(|one| one.model == name);
    assert_eq!(local("small").map(|one| one.local), Some(true));
    assert_eq!(local("helper").map(|one| one.local), Some(false));
}
