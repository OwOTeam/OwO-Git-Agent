//! What a request that failed costs, or that nobody knows it.
#![allow(clippy::unwrap_used)]

mod common;

use common::server::{FakeServer, stream_of};
use owo_git_domain::prices::Price;
use owo_git_domain::zone::Zone;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{ProviderChange, UsageView, Workspace};
use serde_json::json;
use tokio::net::TcpListener;

/// Its server is here, but it runs somewhere else, so it can cost something.
const CLOUD: &str = "large:cloud";

struct World {
    workspace: Workspace,
    _home: tempfile::TempDir,
}

impl World {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        World {
            workspace: Workspace::open(Home::isolated_in(home.path())).unwrap(),
            _home: home,
        }
    }

    /// The code of the error, and what is written down then.
    async fn ask(&self, provider: &str, url: &str) -> (&'static str, UsageView) {
        let change = ProviderChange {
            name: None,
            base_url: url.to_owned(),
            model: CLOUD.to_owned(),
            key: Some("test-key".to_owned()),
        };
        self.workspace
            .save_provider(provider, change)
            .await
            .unwrap();
        let error = self.workspace.test_provider(provider).await.unwrap_err();
        (
            error.code,
            self.workspace.usage(1, &Zone::default(), false).unwrap(),
        )
    }
}

/// Takes the request and hangs up.
async fn silent() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut some = [0; 1024];
            let _ = tokio::io::AsyncReadExt::read(&mut socket, &mut some).await;
        }
    });
    url
}

#[tokio::test]
async fn only_what_was_refused_is_certain_to_be_free() {
    let body = || json!({ "error": { "message": "no" } }).to_string();
    for provider in ["ollama", "openai", "anthropic"] {
        for (status, code, counted) in [
            (504, "ai_unavailable", 1),
            (500, "ai_unavailable", 1),
            (429, "ai_rate_limited", 0),
            (401, "ai_key_rejected", 0),
        ] {
            let world = World::new();
            let server = FakeServer::start(status, "application/json", body()).await;
            let (said, usage) = world.ask(provider, &server.url).await;
            let name = format!("{provider} {status}");
            assert_eq!(said, code, "{name}");
            let total = usage.total;
            assert_eq!(
                (total.requests, total.unpriced),
                (counted, counted),
                "{name}"
            );
            assert_eq!(usage.failures[0].requests, 1, "{name}");
        }
        // The request went out, and the answer never came.
        let world = World::new();
        let (_, usage) = world.ask(provider, &silent().await).await;
        assert_eq!(usage.total.unpriced, 1, "{provider}");
        // Nobody was there.
        let world = World::new();
        let (said, usage) = world.ask(provider, "http://127.0.0.1:9").await;
        assert_eq!(
            (said, usage.total.requests),
            ("ai_unreachable", 0),
            "{provider}"
        );
    }
}

#[tokio::test]
async fn tokens_that_were_used_before_it_failed_are_paid() {
    let world = World::new();
    let price = Price {
        input: 2_000,
        cached: 1_000,
        cache_write: 2_000,
        output: 10_000,
    };
    let own = world.workspace.set_price("ollama", CLOUD, Some(price));
    own.unwrap();
    let events = [
        json!({ "choices": [{ "delta": { "content": "half" } }],
                "usage": { "prompt_tokens": 100, "completion_tokens": 7 } }),
        json!({ "error": { "message": "broke" } }),
    ];
    let server = FakeServer::start(200, "text/event-stream", stream_of(&events)).await;
    let (code, usage) = world.ask("ollama", &server.url).await;
    assert_eq!(code, "ai_unavailable");
    assert_eq!((usage.total.input, usage.total.output), (100, 7));
    assert_eq!(
        (usage.total.cost, usage.total.unpriced),
        (100 * 2_000 + 7 * 10_000, 0)
    );
    assert_eq!(usage.failures[0].requests, 1);
}
