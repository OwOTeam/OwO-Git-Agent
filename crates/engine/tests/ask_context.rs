//! Context is the last request, including the cache, even when an answer takes
//! several requests. It is separate from billing.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::asking::{Fixture, chat_calls, fixture};
use common::server::{FakeServer, chat_reply, stream_of};
use owo_git_domain::chat::ContextBreakdown;
use owo_git_domain::model::{Language, ModelChoice};
use owo_git_engine::Result;
use owo_git_engine::ai::{ChatContext, Progress};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Answered, Workspace};
use serde_json::{Value, json};
use tokio::sync::mpsc;

const SSE: &str = "text/event-stream";

fn reply(prompt: u64, output: u64, cached: u64) -> (u16, &'static str, String) {
    let mut reply = chat_reply("It is a test.");
    reply[2]["usage"] = json!({
        "prompt_tokens": prompt, "completion_tokens": output,
        "prompt_tokens_details": { "cached_tokens": cached }
    });
    (200, SSE, stream_of(&reply))
}

async fn ask(
    it: &Fixture,
    chat: Option<&str>,
    text: &str,
) -> (Result<Answered>, Vec<Option<ChatContext>>) {
    let (progress, mut events) = mpsc::channel(16);
    let say = async move {
        it.workspace
            .ask_about(&it.id, chat, text, Language::English, &progress)
            .await
    };
    let collect = async {
        let mut contexts = Vec::new();
        while let Some(event) = events.recv().await {
            if let Progress::Context { context } = event {
                contexts.push(context);
            }
        }
        contexts
    };
    tokio::join!(say, collect)
}

#[tokio::test]
async fn last_round_counts_and_the_first_input_is_reused() {
    let calls = chat_calls(&[("read_file", json!({ "path": "file.txt" }))]);
    let server = FakeServer::in_turn(vec![
        (200, SSE, stream_of(&calls)),
        reply(22, 3, 5),
        reply(26, 4, 20),
        reply(24, 5, 0),
        reply(23, 6, 0),
        reply(27, 8, 0),
    ])
    .await;
    let it = fixture(TestRepo::new(), "ollama", &server.url).await;
    let (first, rounds) = ask(&it, None, "Why?").await;
    let first = first.unwrap();
    let id = first.chat.id.as_str();
    let counts = rounds
        .iter()
        .map(|round| round.as_ref().unwrap().total)
        .collect::<Vec<_>>();
    assert_eq!(counts, [12, 25]);
    assert_eq!(first.chat.context, rounds[1]);
    assert_eq!(first.source.tokens.unwrap().prompt(), 32);
    assert_eq!(
        first.chat.context.unwrap().breakdown,
        ContextBreakdown {
            looked_up: 12,
            conversation: 3,
            base: 10,
            other: 0
        }
    );

    let next = ask(&it, Some(id), "And now?")
        .await
        .0
        .unwrap()
        .chat
        .context
        .unwrap();
    assert_eq!(next.messages, 4);
    assert_eq!(next.breakdown.conversation, 20);
    assert_eq!(next.breakdown.base, 10);
    let omitted = ask(&it, Some(id), &"x".repeat(60_001))
        .await
        .0
        .unwrap()
        .chat
        .context
        .unwrap();
    assert_eq!(omitted.omitted, 4);
    assert_eq!(
        omitted.breakdown,
        ContextBreakdown {
            base: 10,
            other: 19,
            ..ContextBreakdown::default()
        }
    );
    assert_eq!(server.body(3)["messages"].as_array().unwrap().len(), 2);

    let mut project = it.workspace.repo(&it.id).unwrap();
    project.chat_model = Some(ModelChoice {
        provider: "ollama".into(),
        model: "different".into(),
    });
    it.workspace.update(project.clone()).unwrap();
    let changed = ask(&it, Some(id), "A different model.")
        .await
        .0
        .unwrap()
        .chat
        .context
        .unwrap();
    assert_eq!(changed.model, "different");
    assert_eq!(
        changed.breakdown,
        ContextBreakdown {
            other: 29,
            ..ContextBreakdown::default()
        }
    );
    project.chat_model = None;
    it.workspace.update(project).unwrap();
    let back = ask(&it, Some(id), "Back to the first model.")
        .await
        .0
        .unwrap()
        .chat
        .context
        .unwrap();
    assert_eq!(back.model, "test-model");
    assert_eq!(back.breakdown.other, back.total);
}

#[tokio::test]
async fn no_count_is_invented_and_failed_rounds_leave_the_saved_reading() {
    let calls = chat_calls(&[("read_file", json!({ "path": "file.txt" }))]);
    let server = FakeServer::in_turn(vec![
        (200, SSE, stream_of(&chat_reply("No usage."))),
        reply(20, 2, 0),
        (200, SSE, stream_of(&calls)),
        (500, "application/json", "{}".into()),
        (200, SSE, stream_of(&calls)),
        (200, SSE, stream_of(&chat_reply("No final usage."))),
    ])
    .await;
    let it = fixture(TestRepo::new(), "ollama", &server.url).await;
    let home = &it.workspace.home().data;
    let (first, events) = ask(&it, None, "Why?").await;
    let first = first.unwrap();
    assert_eq!(events, [None]);
    assert!(first.chat.context.is_none() && !home.join("chats.context").exists());
    let id = first.chat.id.as_str();
    let saved = ask(&it, Some(id), "Measure this.")
        .await
        .0
        .unwrap()
        .chat
        .context;
    assert_eq!(saved.as_ref().unwrap().total, 22);
    let side = home
        .join("chats.context")
        .join(&it.id)
        .join(format!("{id}.json"));
    let before = std::fs::read(&side).unwrap();
    let (failed, progress) = ask(&it, Some(id), "Fail on the next round.").await;
    assert!(failed.is_err());
    assert_eq!(progress[0].as_ref().unwrap().total, 12);
    let reopened = Workspace::open(Home::isolated_in(home)).unwrap();
    assert_eq!(reopened.chat_view(&it.id, id).unwrap().context, saved);
    let (unmeasured, events) = ask(&it, Some(id), "No final usage, please.").await;
    assert!(unmeasured.unwrap().chat.context.is_none());
    assert!(events[0].is_some() && events[1].is_none());
    assert_eq!(std::fs::read(&side).unwrap(), before);
    assert!(reopened.chat_view(&it.id, id).unwrap().context.is_none());
}

#[tokio::test]
async fn an_unreadable_context_file_does_not_hide_the_conversation() {
    let (status, content, body) = reply(20, 2, 0);
    let server = FakeServer::start(status, content, body).await;
    let it = fixture(TestRepo::new(), "ollama", &server.url).await;
    let first = ask(&it, None, "Why?").await.0.unwrap();
    let id = first.chat.id.as_str();
    let side = it
        .workspace
        .home()
        .data
        .join("chats.context")
        .join(&it.id)
        .join(format!("{id}.json"));
    let bad = |body: Value| std::fs::write(&side, body.to_string()).unwrap();
    bad(json!({ "schema_version": 1, "content": {} }));
    let view = it.workspace.chat_view(&it.id, id).unwrap();
    assert_eq!(view.chat.messages.len(), 2);
    assert!(view.context.is_none());
    let measured = ask(&it, Some(id), "Answer again.").await.0.unwrap();
    assert_eq!(measured.chat.context.unwrap().total, 22);
    it.workspace.remove_chat(&it.id, id).unwrap();
    assert!(!side.exists());
}
