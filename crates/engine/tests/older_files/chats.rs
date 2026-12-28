//! An older reader knows neither tool reasons nor any new kind of outcome.

use super::{TestRepo, change, open};
use crate::common::asking::{ask, chat_calls, chat_server, fixture};
use crate::common::server::{FakeServer, chat_reply, stream_of};
use owo_git_domain::chat::Consent;
use owo_git_domain::model::Language;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::mpsc;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Chat {
    id: String,
    title: String,
    created_at: String,
    updated_at: String,
    archived: bool,
    messages: Vec<Said>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Said {
    speaker: String,
    text: String,
    source: Option<Value>,
    used: Vec<Used>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Used {
    tool: String,
    about: String,
    server: Option<String>,
    outcome: Outcome,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Done,
    Failed,
    Refused,
    Running,
}

#[tokio::test]
async fn reasons_follow_the_message_and_tool_across_versions() {
    let events = "text/event-stream";
    let first = chat_calls(&[
        ("read_file", json!({"path":"file.txt"})),
        ("read_file", json!({"path":"missing"})),
    ]);
    let second = chat_calls(&[("read_file", json!({"path":".env"}))]);
    let server = FakeServer::in_turn(vec![
        (200, events, stream_of(&first)),
        (200, events, stream_of(&chat_reply("First."))),
        (200, events, stream_of(&second)),
        (200, events, stream_of(&chat_reply("Second."))),
    ])
    .await;
    let it = fixture(TestRepo::new(), "ollama", &server.url).await;
    let answer = ask(&it, Consent::No).await.0.unwrap();
    let (project, id) = (&it.id, &answer.chat.id);
    let home = &it.workspace.home().data;
    let file = |folder: &str| home.join(folder).join(project).join(format!("{id}.json"));
    let (main, more) = (file("chats"), file("chats.more"));
    assert!(more.is_file());
    it.workspace
        .change_chat(project, id, "Renamed", true)
        .unwrap();
    change(&main, |chat: &mut Chat| chat.title = "Old reader".into());
    let reopened = open(home);
    let chat = reopened.chat(project, id).unwrap();
    assert_eq!(chat.title, "Old reader");
    assert_eq!(chat.messages[1].reasons, answer.reasons);
    assert!(chat.messages[1].reasons[0].is_none());
    assert_eq!(
        chat.messages[1].reasons[1].as_ref().unwrap().error,
        "file_missing"
    );
    assert_eq!(reopened.chats(project).unwrap().len(), 1);
    let (progress, _events) = mpsc::channel(32);
    let next = it
        .workspace
        .ask_about(project, Some(id), "And now?", Language::English, &progress)
        .await
        .unwrap();
    let chat = reopened.chat(project, id).unwrap();
    assert_eq!(chat.messages[1].reasons, answer.reasons);
    assert_eq!(chat.messages[3].reasons, next.reasons);
    assert_eq!(next.reasons[0].as_ref().unwrap().error, "ai_sensitive_file");

    std::fs::write(&more, "damaged").unwrap();
    let still = reopened.chat(project, id).unwrap();
    assert_eq!(still.messages[3].used, next.used);
    assert!(
        still
            .messages
            .iter()
            .all(|message| message.reasons.is_empty())
    );
    reopened.remove_chat(project, id).unwrap();
    assert!(!main.exists() && !more.exists());
}

#[tokio::test]
async fn no_second_file_is_needed_for_successes_or_older_conversations() {
    let server = chat_server(&[("read_file", json!({"path":"file.txt"}))]).await;
    let it = fixture(TestRepo::new(), "ollama", &server.url).await;
    let answer = ask(&it, Consent::No).await.0.unwrap();
    let home = &it.workspace.home().data;
    assert!(!home.join("chats.more").exists());
    let reopened = open(home);
    let chat = reopened.chat(&it.id, &answer.chat.id).unwrap();
    assert!(chat.messages[1].reasons.is_empty());
    reopened.remove_chat(&it.id, &answer.chat.id).unwrap();
}
