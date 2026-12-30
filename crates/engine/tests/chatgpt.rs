//! Signing in with ChatGPT and using the plan, against a stand-in for OpenAI.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use common::keyring::FakeKeyring;
use owo_git_domain::model::{AiPolicy, Language};
use owo_git_engine::store::{Home, Refusal};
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
async fn codex_knows_what_is_left_if_it_uses_the_same_account() {
    let openai = OpenAi::start().await;
    let home = tempfile::tempdir().unwrap();
    let codex = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/agents/codex");
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let workspace = workspace
        .with_chatgpt(&openai.url)
        .with_agents("/no/claude".as_ref(), codex.as_ref());
    let workspace = Arc::new(workspace);
    let codex = async |refresh| {
        let plans = workspace.plans(refresh).await.unwrap();
        // The address is only there to compare.
        let shown = serde_json::to_string(&plans).unwrap();
        assert!(!shown.contains("example.com"), "{shown}");
        plans.into_iter().find(|plan| plan.name == "Codex").unwrap()
    };
    let before = codex(true).await;
    assert_eq!(before.kind.as_deref(), Some("plus"));
    assert!(!before.with_chatgpt);

    sign_in(&workspace, false, "").await;
    // Known at once, without starting Codex again.
    let after = codex(false).await;
    assert!(after.with_chatgpt);
    assert_eq!(after.windows[0].left, 15);

    workspace.chatgpt_sign_out().await.unwrap();
    assert!(!codex(false).await.with_chatgpt);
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
        // Not "signed out": nobody was signed in before.
        ("&stand_in=refuse", "chatgpt_refused"),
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
async fn after_a_refusal_the_same_registration_is_used_once_more() {
    let openai = OpenAi::start().await;
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), &openai);
    for _ in 0..3 {
        sign_in(&workspace, false, "&stand_in=refuse").await;
        let view = workspace.chatgpt().await.unwrap();
        assert_eq!(view.error, Some("chatgpt_refused"));
        assert!(!view.signed_in && view.email.is_none());
    }
    // The third one starts from the beginning, so nobody is stuck.
    let seen = openai.get("/seen").await;
    let clients: Vec<&str> = (0..3)
        .map(|at| seen["authorize"][at]["client_id"].as_str().unwrap())
        .collect();
    assert_eq!(
        clients,
        ["dynamic_agent_client", "oaiapp_1", "dynamic_agent_client"]
    );
    let again = &seen["authorize"][1];
    assert!(again.get("agent_name_hint").is_none() && again.get("login_hint").is_none());

    sign_in(&workspace, false, "").await;
    assert!(workspace.chatgpt().await.unwrap().plan);
}

#[tokio::test]
async fn a_silent_connection_does_not_keep_the_answer_waiting() {
    let openai = OpenAi::start().await;
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), &openai);
    let url = workspace.chatgpt_sign_in(false).await.unwrap();
    let page = reqwest::Url::parse(&url).unwrap();
    let back = page.query_pairs().find(|(name, _)| name == "redirect_uri");
    let back = reqwest::Url::parse(&back.unwrap().1).unwrap();
    // Browsers open some in advance.
    let _silent = tokio::net::TcpStream::connect(("127.0.0.1", back.port().unwrap())).await;
    let answer = tokio::time::timeout(Duration::from_secs(5), reqwest::get(url)).await;
    let text = answer.unwrap().unwrap().text().await.unwrap();
    assert!(text.contains("You are signed in"), "{text}");
}

#[tokio::test]
async fn access_is_renewed_when_openai_allows_it_and_used_until_it_ends() {
    let openai = OpenAi::start().await;
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), &openai);
    // It ends soon, but the time to renew it has not come.
    sign_in(&workspace, false, "&stand_in=early").await;
    workspace.provider_models("chatgpt").await.unwrap();
    let seen = openai.get("/seen").await;
    assert_eq!((&seen["renewed"], &seen["refused"]), (&json!(0), &json!(0)));

    // Renewing is refused: asked for once, and what is left can be used.
    sign_in(&workspace, false, "&stand_in=last").await;
    workspace.provider_models("chatgpt").await.unwrap();
    assert!(workspace.chatgpt().await.unwrap().signed_in);
    assert_eq!(openai.get("/seen").await["refused"], 1);
    tokio::time::sleep(Duration::from_millis(3100)).await;
    let error = workspace.provider_models("chatgpt").await.unwrap_err();
    assert_eq!(error.code, "chatgpt_signed_out");
    let view = workspace.chatgpt().await.unwrap();
    assert!(!view.signed_in && view.email.is_some());

    // The next sign-in is for the same account, so OpenAI need not ask again.
    sign_in(&workspace, false, "").await;
    let seen = openai.get("/seen").await;
    let last = seen["authorize"].as_array().unwrap().last().unwrap();
    assert_eq!(last["login_hint"], "someone@example.com");
    assert!(last["id_token_hint"].as_str().unwrap().contains('.'));
    assert!(workspace.chatgpt().await.unwrap().signed_in);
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
            name: None,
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

#[tokio::test]
async fn an_unread_session_is_not_a_signed_out_one() {
    let openai = OpenAi::start().await;
    let home = tempfile::tempdir().unwrap();
    let keyring = FakeKeyring::new();
    let open = || {
        let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
        let workspace = workspace.with_chatgpt(&openai.url);
        Arc::new(workspace.with_keyring(keyring.clone()))
    };
    let workspace = open();
    sign_in(&workspace, false, "").await;

    keyring.always(Refusal::Silent);
    let unread = workspace.chatgpt().await.unwrap_err();
    assert_eq!(unread.code, "key_unreadable");
    let views = workspace.providers().await;
    let view = views.iter().find(|view| view.spec.plan).unwrap();
    assert!(view.key_unread && view.set_up && !view.ready);
    let asked = workspace.provider_models("chatgpt").await.unwrap_err();
    assert_eq!(asked.code, "key_unreadable");
    let failed = workspace.chatgpt_sign_out().await.unwrap_err();
    assert_eq!(failed.code, "key_unreadable");
    assert_eq!(openai.get("/seen").await["revoked"], 0);

    // Every request renews the access, and each token for that works only once.
    // So what the keyring does not take must not be lost.
    keyring.takes_nothing(Refusal::Silent);
    let failed = workspace.chatgpt_sign_out().await.unwrap_err();
    assert_eq!(failed.code, "keyring_failed");
    assert_eq!(openai.get("/seen").await["revoked"], 0);
    let before = keyring.entry("chatgpt");
    for _ in 0..2 {
        workspace.provider_models("chatgpt").await.unwrap();
    }
    assert_eq!(keyring.entry("chatgpt"), before);
    keyring.works();
    workspace.provider_models("chatgpt").await.unwrap();
    assert_ne!(keyring.entry("chatgpt"), before);
    // Also known after a new start.
    open().provider_models("chatgpt").await.unwrap();
}
