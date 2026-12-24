//! Signing in with ChatGPT and using the plan, against a stand-in for OpenAI.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::model::{AiPolicy, Language};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{ProviderChange, Workspace};
use serde_json::{Value, json};
use tokio::sync::mpsc;

struct OpenAi {
    process: Child,
    url: String,
}

impl Drop for OpenAi {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl OpenAi {
    async fn start() -> Self {
        let program = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/agents/openai");
        let mut process = Command::new(program)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = process.stdout.take().unwrap();
        let mut line = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(output), &mut line).unwrap();
        OpenAi {
            process,
            url: line.trim().to_owned(),
        }
    }

    async fn get(&self, path: &str) -> Value {
        let url = format!("{}{path}", self.url);
        reqwest::get(url).await.unwrap().json().await.unwrap()
    }
}

fn open(home: &std::path::Path, openai: &OpenAi) -> Arc<Workspace> {
    let workspace = Workspace::open(Home::isolated_in(home)).unwrap();
    Arc::new(workspace.with_chatgpt(&openai.url))
}

/// What the browser does: the stand-in agrees at once and sends it back.
async fn sign_in(workspace: &Arc<Workspace>, other: bool, more: &str) -> String {
    let url = workspace.chatgpt_sign_in(other).await.unwrap();
    assert_eq!(
        workspace.chatgpt().await.unwrap().url.as_deref(),
        Some(url.as_str())
    );
    let page = reqwest::get(format!("{url}{more}")).await.unwrap();
    let text = page.text().await.unwrap();
    for _ in 0..200 {
        if workspace.chatgpt().await.unwrap().url.is_none() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    text
}

#[tokio::test]
async fn signs_in_asks_with_the_plan_and_signs_out() {
    let openai = OpenAi::start().await;
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), &openai);
    assert!(!workspace.chatgpt().await.unwrap().signed_in);

    let page = sign_in(&workspace, false, "").await;
    assert!(page.contains("You are signed in"), "{page}");
    let view = workspace.chatgpt().await.unwrap();
    assert!(view.signed_in && view.plan, "{view:?}");
    assert_eq!(view.email.as_deref(), Some("someone@example.com"));
    // Hidden models are left out, and the first one is taken.
    assert_eq!(view.model, "gpt-first");
    let models = workspace.provider_models("chatgpt").await.unwrap();
    assert_eq!(models, ["gpt-first", "gpt-second"]);
    assert_eq!(
        workspace.settings().default_provider.as_deref(),
        Some("chatgpt")
    );
    let shown = serde_json::to_string(&workspace.providers().await).unwrap()
        + &serde_json::to_string(&view).unwrap();
    assert!(!shown.contains("access-") && !shown.contains("refresh-"));

    let repo = TestRepo::new();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.ai_policy = AiPolicy::Allow;
    let id = workspace.update(entry).unwrap().id;
    let (progress, _events) = mpsc::channel(64);
    let answer = workspace.ask_about(&id, None, "Why?", Language::English, &progress);
    let answer = answer.await.unwrap();
    assert_eq!(answer.text, "Because.");
    assert_eq!(answer.source.cost, Some(0));
    assert_eq!(answer.used.len(), 1);

    let seen = openai.get("/seen").await;
    let first = &seen["authorize"][0];
    assert_eq!(first["client_id"], "dynamic_agent_client");
    assert_eq!(first["agent_name_hint"], "OwO! Git Agent");
    assert_eq!(first["code_challenge_method"], "S256");
    let request = &seen["responses"][0];
    assert_eq!(
        (&request["store"], &request["stream"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(request["tools"][0]["type"], "namespace");
    assert!(request.get("max_output_tokens").is_none());

    // The stand-in gives access for ten seconds, so each request renews it, and
    // every token for that works only once.
    workspace.provider_models("chatgpt").await.unwrap();
    assert!(openai.get("/seen").await["renewed"].as_u64().unwrap() >= 3);

    assert!(workspace.chatgpt_sign_out().await.unwrap());
    let view = workspace.chatgpt().await.unwrap();
    assert!(!view.signed_in && view.email.is_some());
    let error = workspace.provider_models("chatgpt").await.unwrap_err();
    assert_eq!(error.code, "chatgpt_signed_out");

    // Again: the same program for OpenAI, also after a new start.
    let workspace = open(home.path(), &openai);
    sign_in(&workspace, false, "").await;
    let seen = openai.get("/seen").await;
    let again = &seen["authorize"][1];
    assert_eq!(again["client_id"], "oaiapp_1");
    assert!(again.get("agent_name_hint").is_none());
    assert_eq!(again["ext_agent_host_id"], first["ext_agent_host_id"]);
    assert_eq!(seen["revoked"], 1);
}

#[tokio::test]
async fn says_why_a_sign_in_did_not_work() {
    let openai = OpenAi::start().await;
    for (more, code) in [
        ("&stand_in=deny", "chatgpt_declined"),
        ("&stand_in=no_plan", "chatgpt_declined"),
        ("&stand_in=bad_signature", "chatgpt_sign_in_failed"),
        ("&stand_in=other_nonce", "chatgpt_sign_in_failed"),
        ("&stand_in=no_client", "chatgpt_sign_in_failed"),
        ("&stand_in=other_issuer", "chatgpt_sign_in_failed"),
    ] {
        let home = tempfile::tempdir().unwrap();
        let workspace = open(home.path(), &openai);
        sign_in(&workspace, false, more).await;
        let view = workspace.chatgpt().await.unwrap();
        assert_eq!(view.error, Some(code), "{more}");
        assert!(!view.plan);
        // Without the plan the account is known, but cannot be asked.
        assert_eq!(view.signed_in, more.ends_with("no_plan"), "{more}");
    }
}

#[tokio::test]
async fn access_to_the_plan_never_goes_anywhere_else() {
    let openai = OpenAi::start().await;
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), &openai);
    for (base_url, key) in [
        ("https://evil.example/v1", None),
        ("", Some("x".to_owned())),
    ] {
        let change = ProviderChange {
            base_url: base_url.to_owned(),
            model: "x".to_owned(),
            key,
        };
        let error = workspace
            .save_provider("chatgpt", change)
            .await
            .unwrap_err();
        assert_eq!(error.code, "bad_request");
    }
    // An answer that belongs to no attempt is turned away.
    let url = workspace.chatgpt_sign_in(false).await.unwrap();
    let url = reqwest::Url::parse(&url).unwrap();
    let back = url.query_pairs().find(|(name, _)| name == "redirect_uri");
    let back = back.unwrap().1.into_owned();
    let wrong = reqwest::get(format!("{back}?code=x&state=wrong&client_id=oaiapp_9")).await;
    assert_eq!(wrong.unwrap().status(), 404);
    assert!(workspace.chatgpt().await.unwrap().url.is_some());
    workspace.chatgpt_cancel();
    assert!(workspace.chatgpt().await.unwrap().url.is_none());
}
