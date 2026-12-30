//! The three files of a board. What 0.1.0 does with the first one is in
//! `board_files.rs`.

use owo_git_domain::board::rest::Rest;
use owo_git_domain::board::{Board, Stage};
use serde_json::{Value, json};

use super::{Disk, LATER_TEXT, assert_complete, knows_the_same, with};
use crate::common::TestRepo;
use crate::version_1_0_0::board as old;

fn first() -> Value {
    let source = json!({ "agent": "claude", "talk": "t", "title": "Title", "at": LATER_TEXT,
        "quote": "Why?" });
    let card = json!({ "id": "c1", "title": "Export", "note": "As a table", "stage": "done",
        "origin": "file", "reason": "steps_left", "labels": ["mine"], "open_steps": ["Test"],
        "sources": [source], "file": { "path": "TODO.md", "line": 3, "done": 1, "all": 2 },
        "unsorted": true, "edited": true, "found_stage": "doing", "merged_into": "c2",
        "updated_at": LATER_TEXT });
    json!({ "cards": [card], "scanned_at": LATER_TEXT, "talks": 3,
        "overview": { "text": "All well.", "at": LATER_TEXT, "left_out": 1 },
        "above": { "wanted": true, "used": true, "talks": 2 }, "files": { "TODO.md": true },
        "shelf": [{ "path": "PLAN.md", "used": true }] })
}

fn second() -> Value {
    let labels = json!({ "found": ["a"], "added": ["b"], "removed": ["c"] });
    let entry = json!({ "title": "Sort", "note": "By name" });
    let claim = json!({ "agent": "codex", "talk": "t", "task": "abcd1234", "title": "Title",
        "model": "gpt-5.5", "at": LATER_TEXT });
    let card = json!({ "stage": "archived", "found_stage": "review", "more": {
        "archived_at": LATER_TEXT, "news": true, "watched": true, "finished": [entry],
        "marked": 2,
        "seen": { "path": "TODO.md", "file": "f", "line": 3, "text": "- [ ] Export",
            "alone": true },
        "weight": 3, "labels": labels, "given": entry, "branch": "main", "claims": [claim] } });
    let away = json!({ "id": "c9", "path": "TODO.md", "branch": "side", "by_hand": true,
        "stage": "planned", "found": "idea", "unsorted": true, "words": "w", "raw": "r",
        "own": entry, "weight": 1, "labels": labels, "claims": [claim] });
    let board = json!({ "rules": 1, "order": "mine", "mine": ["c1"],
        "suggested": { "at": LATER_TEXT, "cards": [{ "id": "c1", "reason": "Soon" }] },
        "trash": [{ "agent": "claude", "talk": "x", "title": "Old", "opening": "Hi",
            "cause": "copy", "newer": "t", "at": LATER_TEXT, "bytes": 9 }],
        "put_back": ["y"], "away": [away], "branch": "main",
        "talks": [{ "agent": "claude", "talk": "t", "title": "Title", "model": "opus",
            "at": LATER_TEXT }],
        "numbering": { "number": 4, "moved": { "c0": "c1" } } });
    json!({ "board": board, "cards": { "c1": card }, "first": "f1" })
}

#[tokio::test]
async fn a_board() {
    let mut rest = second();
    rest["before"] = second();
    rest["before"]["before"] = Value::Null;
    knows_the_same::<Board, old::Board>(&first());
    knows_the_same::<Rest, old::Rest>(&rest);
    let link = json!({ "agent": "claude", "talk": "t", "title": "Title", "at": LATER_TEXT });
    let binned = json!({ "agent": "codex", "talk": "b", "title": "Gone", "opening": "Hi",
        "at": LATER_TEXT, "since": LATER_TEXT, "files": [{ "talk": "b", "bytes": 9 }],
        "missing": true });
    let beyond = json!({ "before": { "t": ["s"] }, "forks": { "f": link }, "told": ["x"],
        "binned": [binned], "returned": [link], "back": { "y": LATER_TEXT },
        "alone": { "x": { "cause": "copy", "at": LATER_TEXT } }, "deleted": ["d"],
        "archive": { "t": true }, "renamed": { "A.md": "B.md" },
        "trash": { "x": { "resent": true, "alone": true,
            "files": [{ "talk": "x", "bytes": 9 }, { "talk": "w", "bytes": 8 }] } } });
    assert_complete::<old::Beyond>(&beyond);

    let disk = Disk::new();
    let repo = TestRepo::new();
    let id = disk.open().add(&repo.path).await.unwrap().id;
    let file = |ending: &str| format!("boards/{id}.{ending}");
    disk.put(&file("json"), &first());
    disk.put(&file("more.json"), &rest);
    disk.put(&file("beyond.json"), &beyond);
    let added = disk.open().add_card(&id, "By hand", "", Stage::Idea);
    added.unwrap();

    let mut read = disk.read::<old::Board>(&file("json"));
    let new = read["cards"].as_array_mut().unwrap().pop().unwrap();
    assert_eq!((&new["title"], read), (&json!("By hand"), first()));
    // It remembers what it was before, for a change that is cut off.
    let mut read = disk.read::<old::Rest>(&file("more.json"));
    let stamps = [
        ("/first", read["before"]["first"].clone()),
        ("/before", Value::Null),
    ];
    assert_eq!(read["before"], with(&rest, &stamps));
    read["before"]["first"] = read["first"].clone();
    let before = read["before"].take();
    // Nobody has made that task, so nobody works on it any more.
    let no_task = [("/cards/c1/more/claims/0/task", Value::Null)];
    assert_eq!(read, with(&before, &no_task));
    assert_eq!(disk.read::<old::Beyond>(&file("beyond.json")), beyond);
}
