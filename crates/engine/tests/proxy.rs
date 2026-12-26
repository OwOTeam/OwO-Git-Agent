//! What is meant for this computer does not take the way over a proxy.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::asking::fixture;
use common::server::FakeServer;
use owo_git_engine::mcp::{Client, START, Way};

const INSIDE: &str = "OWO_TEST_BEHIND_A_PROXY";

/// A proxy counts from the start of a program on, so the test starts itself
/// once more. There it asks, and here it looks at what the proxy got to see.
#[tokio::test(flavor = "multi_thread")]
async fn local_servers_are_asked_directly() {
    if std::env::var_os(INSIDE).is_some() {
        return ask_everybody().await;
    }
    let proxy = FakeServer::start(502, "text/plain", String::new()).await;
    let mut again = tokio::process::Command::new(std::env::current_exe().unwrap());
    again
        .arg("local_servers_are_asked_directly")
        .env(INSIDE, "1");
    for name in ["HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] {
        again.env(name, &proxy.url);
    }
    again.env_remove("NO_PROXY").env_remove("no_proxy");
    let output = again.output().await.unwrap();
    let seen = proxy.requests.lock().unwrap().clone();
    assert!(seen.is_empty(), "the proxy has seen {seen:?}");
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}");
}

/// Whether they understand the answer does not matter here.
async fn ask_everybody() {
    for provider in ["ollama", "custom", "openai", "anthropic"] {
        let server = FakeServer::start(500, "text/plain", String::new()).await;
        let fixture = fixture(TestRepo::new(), provider, &server.url).await;
        let _ = fixture.workspace.test_provider(provider).await;
        assert!(!server.requests.lock().unwrap().is_empty(), "{provider}");
    }
    let server = FakeServer::start(500, "text/plain", String::new()).await;
    let way = Way::Address {
        url: server.url.clone(),
        headers: Vec::new(),
    };
    let _ = Client::connect(&way, START).await;
    assert!(!server.requests.lock().unwrap().is_empty(), "MCP");
}
