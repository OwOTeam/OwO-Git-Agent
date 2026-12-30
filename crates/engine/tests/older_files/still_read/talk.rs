//! Conversations with "Ask AI", and what agents asked each other. The second
//! file of a conversation is in `chats.rs`.

use owo_git_engine::ai::ToolReason;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Chat, Workspace};
use serde_json::{Value, json};

use super::{Disk, LATER, LATER_TEXT, assert_complete, knows_the_same, with};
use crate::common::TestRepo;
use crate::version_1_0_0::talk as old;

fn tokens() -> Value {
    json!({ "input": 1, "cached": 2, "cache_write": 3, "output": 4 })
}

async fn project(disk: &Disk) -> (TestRepo, String) {
    let repo = TestRepo::new();
    let id = disk.open().add(&repo.path).await.unwrap().id;
    (repo, id)
}

#[tokio::test]
async fn a_conversation() {
    let source = json!({ "provider": "ollama", "model": "gemma4", "local": true,
        "tokens": tokens(), "cost": 5 });
    let used = json!({ "tool": "read_file", "about": "a.txt", "server": "Docs",
        "outcome": "done" });
    let chat = json!({ "id": "abcd1234", "title": "Why", "created_at": LATER_TEXT,
        "updated_at": LATER_TEXT, "archived": true,
        "messages": [{ "speaker": "assistant", "text": "So.", "source": source,
            "used": [used] }] });
    knows_the_same::<Chat, old::Chat>(&chat);
    let reason = json!({ "error": "file_missing", "choices": ["b.txt"], "detail": "a.txt" });
    knows_the_same::<ToolReason, old::ToolReason>(&reason);

    let disk = Disk::new();
    let (_repo, id) = project(&disk).await;
    let file = format!("chats/{id}/abcd1234.json");
    disk.put(&file, &chat);
    let workspace = disk.open();
    let renamed = workspace.change_chat(&id, "abcd1234", "Renamed", false);
    renamed.unwrap();
    let changes = [("/title", json!("Renamed")), ("/archived", json!(false))];
    assert_eq!(disk.read::<old::Chat>(&file), with(&chat, &changes));
}

/// 1.0.0 takes a file that it cannot read for a damaged one, puts it aside, and
/// lets nobody ask for an hour.
#[tokio::test]
async fn what_agents_asked_each_other() {
    let asker = json!({ "connection": "c", "name": "codex", "agent": "antigravity" });
    let ask = json!({ "id": "one", "asker": asker, "agent": "claude", "talk": "t",
        "title": "Title", "question": "Why?", "talk_tokens": 9, "answer": "So.",
        "state": "done", "error": "ask_failed", "tokens": tokens(), "payer": "metered",
        "cost": 5, "started_at": LATER_TEXT, "ended_at": LATER_TEXT });
    let running = with(&ask, &[("/id", json!("two")), ("/state", json!("running"))]);
    let history = json!({ "asks": [ask, running], "starts": [LATER - 1, LATER] });
    assert_complete::<old::History>(&history);

    let disk = Disk::new();
    let (_repo, id) = project(&disk).await;
    let file = format!("asks/{id}.json");
    disk.put(&file, &history);
    Workspace::open_service(Home::isolated_in(disk.0.path())).unwrap();
    let read = disk.read::<old::History>(&file);
    let changes = [
        ("/asks/1/state", json!("stopped")),
        ("/asks/1/error", json!("ask_stopped")),
        ("/asks/1/ended_at", read["asks"][1]["ended_at"].clone()),
    ];
    assert_eq!(read, with(&history, &changes));
}
