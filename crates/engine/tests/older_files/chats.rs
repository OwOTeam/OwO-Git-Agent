//! An older reader knows neither tool reasons nor any new kind of outcome.

use std::collections::BTreeMap;

use super::{TestRepo, change, open, read};
use crate::common::asking::{ask, chat_calls, chat_server, fixture};
use crate::common::server::{FakeServer, chat_reply, stream_of};
use crate::version_1_0_0::talk::Speaker;
use crate::version_1_0_0::talk::{Chat, ForAnswer};
use owo_git_domain::chat::Consent;
use owo_git_domain::model::Language;
use serde_json::json;
use tokio::sync::mpsc;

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
    let kept: BTreeMap<usize, ForAnswer> = read(&more);
    assert_eq!(kept[&1].reasons.len(), 2);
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

#[tokio::test]
async fn version_1_0_0_can_read_and_continue_a_chat_with_context() {
    let server = chat_server(&[("read_file", json!({"path":"missing"}))]).await;
    let it = fixture(TestRepo::new(), "ollama", &server.url).await;
    let answer = ask(&it, Consent::No).await.0.unwrap();
    let (project, id) = (&it.id, &answer.chat.id);
    let home = &it.workspace.home().data;
    let file = |folder: &str| home.join(folder).join(project).join(format!("{id}.json"));
    let (main, more, context) = (file("chats"), file("chats.more"), file("chats.context"));

    let old: Chat = read(&main);
    let reasons: BTreeMap<usize, ForAnswer> = read(&more);
    assert_eq!(old.messages.len(), 2);
    assert_eq!(reasons[&1].reasons.len(), 1);
    assert!(context.is_file());
    let reopened = open(home);
    assert_eq!(
        reopened.chat_view(project, id).unwrap().context,
        answer.chat.context
    );
    assert_eq!(
        reopened.chats(project).unwrap()[0].context,
        answer.chat.context
    );

    change(&main, |chat: &mut Chat| {
        let older = crate::version_1_0_0::talk::Said {
            speaker: Speaker::User,
            text: "Asked with an older program.".into(),
            source: None,
            used: Vec::new(),
        };
        chat.messages.push(older);
        chat.messages.push(crate::version_1_0_0::talk::Said {
            speaker: Speaker::Assistant,
            text: "Answered with an older program.".into(),
            source: None,
            used: Vec::new(),
        });
    });
    assert!(reopened.chat_view(project, id).unwrap().context.is_none());
    assert!(reopened.chats(project).unwrap()[0].context.is_none());
    let (progress, _events) = mpsc::channel(32);
    let next = it
        .workspace
        .ask_about(project, Some(id), "And now?", Language::English, &progress)
        .await
        .unwrap();
    assert_eq!(next.chat.context.unwrap().messages, 6);
    let old: Chat = read(&main);
    assert_eq!(old.messages.len(), 6);
    let _: BTreeMap<usize, ForAnswer> = read(&more);
}
