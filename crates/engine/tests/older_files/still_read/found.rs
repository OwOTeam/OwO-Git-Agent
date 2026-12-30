//! Secrets that were found, the state of updates, and the line of heavy work.

use owo_git_domain::leaks::Answer;
use owo_git_domain::queue::Queue;
use owo_git_engine::store::{read_json, write_json};
use owo_git_engine::workspace::Mark;
use serde_json::json;

use super::{Disk, LATER, LATER_TEXT, assert_complete, knows_the_same, with};
use crate::common::TestRepo;
use crate::version_1_0_0::found as old;

#[tokio::test]
async fn secrets() {
    let disk = Disk::new();
    let repo = TestRepo::new();
    let id = disk.open().add(&repo.path).await.unwrap().id;
    let leak = json!({ "id": "l1", "kind": "key", "service": "GitHub", "hint": "ghp_…",
        "certain": true, "places": [{ "commit": "a1", "path": ".env", "line": 3, "mark": "m1" }],
        "more_places": 2, "remotes": ["origin"], "answer": "open", "answered_at": 1,
        "told_at": 2 });
    let leaks = json!({ "rules": 1, "seen": ["a1"], "cut_at": "b2",
        "job": { "ends": ["a1"], "without": ["b2"], "done": 1, "total": 3 },
        "failure": { "code": "git_failed", "at": 4 }, "unread": ["c3"], "leaks": [leak],
        "more": 1, "readers": { "origin": "private" }, "readers_at": 5, "tags_at": 6 });
    let file = format!("leaks/{id}.json");
    disk.knows_the_same::<old::Leaks>(&file, &leaks, || disk.open().leaked(&id).map(drop));
    let mark = |id: &str| json!({ "id": id, "path": ".env", "kind": "password", "at": LATER_TEXT });
    knows_the_same::<Mark, old::Mark>(&mark("m1"));
    let marks = json!({ "projects": { &id: [mark("m1"), mark("m2")] } });
    let place = "not-secret.json";
    disk.put(place, &marks);
    let workspace = disk.open();
    let program = || workspace.not_secret(&id).map(drop);
    disk.knows_the_same::<old::Marks>(place, &marks, program);

    let answer = workspace.answer_leak(&id, "l1", Answer::Later).await;
    answer.unwrap();
    let read = disk.read::<old::Leaks>(&file);
    let at = read["leaks"][0]["answered_at"].clone();
    let changes = [
        ("/leaks/0/answer", json!("later")),
        ("/leaks/0/answered_at", at),
    ];
    assert_eq!(read, with(&leaks, &changes));
    let expected = json!({ "projects": { &id: [mark("m2")] } });
    assert_eq!(disk.read::<old::Marks>(place), expected);
}

/// Written before the program is replaced. After a failed update, 1.0.0 reads it
/// to tell the user what happened.
#[tokio::test]
async fn the_state_of_updates() {
    let archive = json!({ "package": "deb", "name": "a.tar.gz", "url": "https://example.com/a",
        "signature_url": "https://example.com/a.sig", "size": 9 });
    let latest = json!({ "version": "9.9.9", "notes": "New.", "page": "https://example.com",
        "published_at": LATER_TEXT, "archive": archive });
    let update = json!({ "checked_at": LATER, "latest": latest, "told": "9.9.9",
        "installing": "9.9.9",
        "result": { "version": "9.9.8", "succeeded": true, "seen": true } });
    assert_complete::<old::Update>(&update);
    let disk = Disk::new();
    disk.put("update.json", &update);
    drop(disk.open());
    let result = json!({ "version": "9.9.9", "succeeded": false, "seen": false });
    let changes = [("/installing", json!(null)), ("/result", result)];
    let expected = with(&update, &changes);
    assert_eq!(disk.read::<old::Update>("update.json"), expected);
}

/// Commands that wait can be of both versions at the same time. It takes fields
/// that it does not know, but no new words.
#[test]
fn the_line_of_heavy_work() {
    let bytes = json!({ "temporary": 1, "project": 2 });
    let ticket = json!({ "id": 1, "command": "make", "digest": "d", "project": "Shop",
        "folder": "/shop", "branch": "main", "who": "codex", "importance": "blocking",
        "asked_at": 1, "counted": 2, "counted_at": 3, "expected": 4, "jumped_at": 5,
        "called_at": 6, "lacks_space": true, "needs": bytes, "started_at": 7, "gave_way": true,
        "process": { "id": 8, "started": "now" }, "cancelled": true });
    let queue = json!({ "last_id": 1, "paused": true, "at_once": 2, "tickets": [ticket] });
    knows_the_same::<Queue, old::Queue>(&queue);
    let disk = Disk::new();
    disk.put("queue.json", &queue);
    let file = disk.0.path().join("queue.json");
    let read: Queue = read_json(&file).unwrap().unwrap();
    write_json(&file, &read).unwrap();
    assert_eq!(disk.read::<old::Queue>("queue.json"), queue);
}
