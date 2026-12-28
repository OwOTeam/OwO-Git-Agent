//! What the user puts away: into the trash, from which everything comes back as
//! it was, and into the archive, which this program shares with nobody. All
//! conversations and all files of the desktop app are made up.
#![allow(clippy::unwrap_used)]

mod common;
#[path = "whole_talks/version_1_0_0.rs"]
mod version_1_0_0;

use std::path::{Path, PathBuf};

use common::talks::{Fixture, ago, find, fixture, ids, touch, turn, user};
use owo_git_domain::board::archived::{ArchivedTalk, Archiver};
use owo_git_domain::board::order::Rule;
use owo_git_domain::board::trash::Cause;
use owo_git_domain::board::{Agent, Origin, Stage};
use owo_git_domain::model::Settings;
use owo_git_engine::talks::{Protection, Refusal};
use owo_git_engine::workspace::{BoardView, Lately, SeenTalk};
use serde_json::{Value, json};
use version_1_0_0 as old;

impl Fixture {
    async fn archive(&self, talk: &str, archived: bool) -> Vec<ArchivedTalk> {
        let talks = ids(&[talk]);
        let list = self.workspace.archive_talks(&self.id, &talks, archived);
        list.await.unwrap()
    }

    async fn archived(&self) -> Vec<(String, Archiver)> {
        let list = self.workspace.archive(&self.id).await.unwrap();
        list.into_iter().map(|one| (one.talk, one.by)).collect()
    }

    /// Three conversations that nobody touched for a day.
    fn three(&self) -> [PathBuf; 3] {
        [
            self.resting("export", "Export", &[turn(400, "Export the invoices")]),
            self.resting("import", "Import", &[turn(390, "Import the customers")]),
            self.resting("paging", "Paging", &[turn(380, "Show ten on a page")]),
        ]
    }

    /// A file of the desktop app, where it would keep it.
    fn app(&self, name: &str, text: &str) -> PathBuf {
        let folder = "agents/claude-app/claude-code-sessions/account/organisation";
        let folder = self.home.path().join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(format!("local_{name}.json"));
        std::fs::write(&file, text).unwrap();
        file
    }

    fn known_to_app(&self, talk: &str, before: &[&str], archived: bool) -> PathBuf {
        let session = json!({ "sessionId": format!("local_{talk}"), "cliSessionId": talk,
            "priorCliSessionIds": before, "isArchived": archived, "title": "Only in the app" });
        self.app(talk, &session.to_string())
    }
}

/// The cards of conversations as they are shown.
fn titles(board: &BoardView) -> Vec<&str> {
    let shown = board.cards.iter().map(|shown| &shown.card);
    let own = shown.filter(|card| card.origin == Origin::Talk);
    own.map(|card| &card.title[..]).collect()
}

fn trash(board: &BoardView) -> Vec<(&str, Cause)> {
    let trash = board.trash.iter();
    trash.map(|item| (&item.talk[..], item.cause)).collect()
}

fn read(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap()
}

#[tokio::test]
async fn out_of_the_trash_a_card_is_what_it_was() {
    let it = fixture().await;
    let files = it.three();
    let before = files.each_ref().map(|file| read(file));
    let (workspace, id) = (&it.workspace, &it.id[..]);
    let board = it.scan().await;
    let mut cards = board.cards.iter();
    let import = cards.find(|one| one.card.title == "Import").unwrap();
    workspace
        .label_card(id, import, &["mine".to_owned()])
        .unwrap();
    workspace.weigh_card(id, import, Some(2)).unwrap();
    workspace
        .change_card(id, import, "My import", "Later", Stage::Planned, false)
        .unwrap();
    let order: Vec<String> = board.cards.iter().map(|one| one.card.id.clone()).collect();
    let was = workspace
        .arrange_board(id, Rule::Mine, Some(order), None)
        .unwrap();

    let board = it.bin(&["import"]).await.unwrap();
    assert_eq!(titles(&board).len(), 2);
    assert!(!titles(&board).contains(&"My import"));
    assert_eq!(trash(&board), [("import", Cause::Moved)]);
    assert_eq!(board.trash[0].bytes, before[1].len() as u64);
    // The user knows it already, and those at work do not count it.
    assert!(board.trash_news.talks.is_empty());
    let work = it.work().await;
    assert_eq!((work.actors.len(), work.trashed), (2, 1));
    // Twice is the same, as from two windows.
    assert_eq!(it.bin(&["import"]).await.unwrap().trash.len(), 1);
    assert_eq!(it.bin(&["nobody"]).await.unwrap_err(), "unknown_talk");
    // No file was moved.
    assert_eq!(files.each_ref().map(|file| read(file)), before);

    // Version 1.0.0 opens the board. It knows nothing of this trash, so there
    // the card is simply on the board.
    let second = it.home.path().join(format!("boards/{id}.more.json"));
    let saved: old::File = serde_json::from_str(&read(&second)).unwrap();
    assert!(saved.content.board.trash.is_empty());

    let back = it.put_back("import").await;
    assert_eq!(back.cards, was.cards);
    assert!(back.trash.is_empty());
}

#[tokio::test]
async fn whoever_goes_on_with_it_gets_it_back() {
    let it = fixture().await;
    let [_, import, _] = it.three();
    it.scan().await;
    it.bin(&["import", "paging"]).await.unwrap();
    let parts = [
        turn(390, "Import the customers"),
        turn(300, "Now the suppliers"),
    ];
    it.resting("import", "Import", &parts);
    let board = it.scan().await;
    assert_eq!(trash(&board), [("paging", Cause::Moved)]);
    assert!(titles(&board).contains(&"Import"));
    let returned: Vec<&str> = board.returned.iter().map(|one| &one.title[..]).collect();
    assert_eq!(returned, ["Import"]);
    let told = it.workspace.tell_trash(&it.id, &ids(&["import"])).unwrap();
    assert!(told.returned.is_empty());

    // It is as if it had never been there: in a new file, it is still one.
    let next = [
        turn(300, "Now the suppliers"),
        turn(200, "And the invoices"),
    ];
    it.bin(&["paging", "import"]).await.unwrap();
    it.put_back("import").await;
    it.resting("import-2", "Import", &[&parts[..], &next[1..]].concat());
    let board = it.scan().await;
    let mut both = titles(&board);
    both.sort_unstable();
    assert_eq!(both, ["Export", "Import"]);
    std::fs::remove_file(import.with_file_name("import-2.jsonl")).unwrap();
    touch(&import, 0);
    assert_eq!(it.bin(&["import"]).await.unwrap_err(), "talk_running");
}

#[tokio::test]
async fn what_is_in_use_does_not_go_there() {
    let it = fixture().await;
    let [export, _, _] = it.three();
    it.scan().await;
    assert_eq!(it.plan("import").await[0].refused, Some(Refusal::Wanted));
    it.open("import", "idle");
    assert_eq!(
        it.plan("import").await[0].protection,
        Some(Protection::Open)
    );
    assert_eq!(it.bin(&["import"]).await.unwrap_err(), "talk_running");
    // All of them, or none.
    let both = it.bin(&["paging", "import"]).await;
    assert_eq!(both.unwrap_err(), "talk_running");
    assert!(it.scan().await.trash.is_empty());
    touch(&export, 600);
    assert_eq!(
        it.plan("export").await[0].protection,
        Some(Protection::Recent)
    );
    assert_eq!(it.bin(&["export"]).await.unwrap_err(), "talk_running");
    it.archive("paging", true).await;
    assert_eq!(
        it.plan("paging").await[0].protection,
        Some(Protection::Archived)
    );
    assert_eq!(it.bin(&["paging"]).await.unwrap_err(), "talk_archived");

    // A task of this program can go on with it.
    let task = json!({ "schema_version": 1, "content": {
        "id": "abc123", "title": "Export", "agent": "claude", "permission": "auto", "push": false,
        "model": null, "state": "ready", "created_at": ago(400), "updated_at": ago(399),
        "tree": null, "beginning": { "files": "0", "head": null, "branch": null },
        "conversation": "export", "steps": [],
        "tokens": { "input": 0, "cached": 0, "cache_write": 0, "output": 0 } } });
    let folder = it.home.path().join("tasks").join(&it.id);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("abc123.json"), task.to_string()).unwrap();
    assert_eq!(it.bin(&["export"]).await.unwrap_err(), "talk_of_task");
}

#[tokio::test]
async fn three_files_are_one_conversation_here_too() {
    let it = fixture().await;
    let turns = [
        turn(400, "Import the customers"),
        turn(390, "Now the suppliers"),
        turn(380, "And the invoices"),
        turn(370, "Then the receipts"),
    ];
    let files = [
        it.resting("one", "Import", &turns[..2]),
        it.resting("two", "Import", &turns[1..3]),
        it.resting("three", "Import", &turns[2..]),
    ];
    it.scan().await;
    // Any of its files stands for it.
    let list = it.archive("one", true).await;
    assert_eq!((list.len(), &list[0].talk[..]), (1, "three"));
    assert!(it.work().await.actors.is_empty());
    assert!(it.archive("two", false).await.is_empty());

    let board = it.bin(&["two"]).await.unwrap();
    assert_eq!(trash(&board), [("three", Cause::Moved)]);
    assert_eq!(board.trash[0].files.len(), 3);
    assert!(titles(&board).is_empty());

    let plan = it.plan("three").await;
    assert_eq!((plan[0].pieces, plan[0].refused), (3, None));
    let seen = [SeenTalk {
        talk: "three".to_owned(),
        bytes: plan[0].bytes,
        ..SeenTalk::default()
    }];
    let done = it.workspace.remove_talks(&it.id, &seen).await.unwrap();
    assert!(done.board.trash.is_empty() && done.board.cards.is_empty());
    assert!(files.iter().all(|file| !file.exists()));
    // Nothing of its card is left behind.
    let kept = read(Path::new(&done.board.kept_in));
    assert!(!kept.contains("Import"));
}

#[tokio::test]
async fn the_desktop_app_and_the_user_both_archive() {
    let it = fixture().await;
    it.three();
    let app = it.known_to_app("import", &[], true);
    it.known_to_app("paging", &[], false);
    let before = read(&app);
    let was = it.scan().await;
    // It has its own list, and its card stays where it is.
    assert_eq!(it.archived().await, [("import".to_owned(), Archiver::App)]);
    assert_eq!(titles(&was).len(), 3);
    let work = it.work().await;
    assert_eq!((work.actors.len(), work.archived, work.older), (2, 1, 0));
    assert!(!work.actors.iter().any(|one| one.actor.id == "import"));
    let page = it.of("import").await;
    assert!(page.actor.archived);
    assert!(!it.of("export").await.actor.archived);

    // Taken out here, and nobody else hears of it.
    assert!(it.archive("import", false).await.is_empty());
    assert!(!find(&it.work().await, "import").archived);
    assert_eq!(read(&app), before);
    it.archive("export", true).await;
    assert_eq!(it.archived().await, [("export".to_owned(), Archiver::User)]);
    assert_eq!(it.scan().await.cards, was.cards);

    // Without the permission to read these conversations, nothing is read.
    let settings = Settings {
        read_claude: Some(false),
        read_codex: Some(true),
        ..it.workspace.settings()
    };
    it.workspace.save_settings(settings).unwrap();
    assert!(it.archived().await.is_empty());
}

#[tokio::test]
async fn what_the_app_says_can_be_missing_or_damaged() {
    let it = fixture().await;
    it.three();
    assert!(it.archived().await.is_empty());
    it.app("damaged", r#"{"cliSessionId":"import","isArchived":tr"#);
    it.app("other", r#"{"cliSessionId":["import"],"isArchived":true}"#);
    let large = " ".repeat(5 * 1024 * 1024);
    let text = format!(r#"{{"cliSessionId":"import","isArchived":true}}{large}"#);
    it.app("large", &text);
    assert!(it.archived().await.is_empty());
    assert_eq!(titles(&it.scan().await).len(), 3);
    // An older file of the same conversation is enough.
    it.known_to_app("elsewhere", &["paging"], true);
    assert_eq!(it.archived().await, [("paging".to_owned(), Archiver::App)]);
}

#[tokio::test]
async fn the_rules_leave_the_archive_alone() {
    let it = fixture().await;
    // Nobody answered, so the rules throw both away.
    it.resting("asked", "", &[vec![user(400, json!("Add paging"))]]);
    it.resting("silent", "", &[vec![user(390, json!("Sort the list"))]]);
    it.known_to_app("asked", &[], true);
    let board = it.scan().await;
    assert_eq!(trash(&board), [("silent", Cause::Unanswered)]);
    assert_eq!(it.archived().await.len(), 1);

    // Archived in the app after it went to the trash here: it is safe there.
    it.resting("export", "Export", &[turn(380, "Export the invoices")]);
    it.scan().await;
    it.bin(&["export"]).await.unwrap();
    it.known_to_app("export", &[], true);
    let board = it.scan().await;
    assert_eq!(trash(&board), [("silent", Cause::Unanswered)]);
    assert!(board.returned.is_empty());
    assert_eq!(it.archived().await.len(), 2);
    assert!(it.plan("export").await[0].refused.is_some());
}

#[tokio::test]
async fn conversations_of_codex_can_be_archived_too() {
    let it = fixture().await;
    let event = |at: i64, kind: &str, payload: Value| json!({ "timestamp": ago(at), "type": kind, "payload": payload });
    let words = json!([{ "type": "input_text", "text": "Sort the invoices" }]);
    let ask = json!({ "type": "message", "role": "user", "content": words });
    let done = json!({ "type": "task_complete", "last_agent_message": "Sorted." });
    let events = [
        event(
            400,
            "session_meta",
            json!({ "id": "codex", "cwd": it.repo.path }),
        ),
        event(400, "response_item", ask),
        event(398, "event_msg", done),
    ];
    let place = Path::new("codex/sessions/2026/12/25/rollout-codex.jsonl");
    it.write(place, &events);
    touch(&it.home.path().join("agents").join(place), 86_400);
    let list = it.archive("codex", true).await;
    assert_eq!((list[0].agent, list[0].by), (Agent::Codex, Archiver::User));
    let work = it.workspace.work(&it.id, Lately::All).await.unwrap();
    assert_eq!((work.actors.len(), work.archived), (0, 1));
}
