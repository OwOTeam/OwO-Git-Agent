//! The board with conversations in the folders of both agents.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};

use common::TestRepo;
use common::server::{FakeServer, chat_reply};
use owo_git_domain::board::{Agent, Origin, Reason, Stage};
use owo_git_domain::model::{Language, Settings};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{BoardView, ProviderChange, Workspace};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::mpsc;

struct Fixture {
    repo: TestRepo,
    home: TempDir,
    workspace: Workspace,
    id: String,
}

async fn fixture() -> Fixture {
    let repo = TestRepo::new();
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    workspace
        .save_settings(Settings {
            read_claude: Some(true),
            read_codex: Some(true),
            ..Settings::default()
        })
        .unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    Fixture {
        repo,
        home,
        workspace,
        id,
    }
}

fn lines(events: &[Value]) -> String {
    events.iter().map(|event| format!("{event}\n")).collect()
}

fn write(file: PathBuf, bytes: &[u8]) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, bytes).unwrap();
}

fn asked(folder: &Path, at: &str, text: &str) -> Value {
    json!({ "parentUuid": null, "type": "user", "timestamp": at, "cwd": folder, "message": { "content": text } })
}

fn answered(at: &str, text: &str) -> Value {
    json!({ "parentUuid": null, "type": "assistant", "timestamp": at,
        "message": { "stop_reason": "end_turn", "content": [{ "type": "text", "text": text }] } })
}

impl Fixture {
    fn claude(&self, folder: &Path, name: &str, events: &[Value]) {
        let path = folder.to_string_lossy();
        let special = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
        let place: String = path.chars().map(special).collect();
        let file = format!("agents/claude/projects/{place}/{name}.jsonl");
        write(self.home.path().join(file), lines(events).as_bytes());
    }

    async fn scan(&self) -> BoardView {
        let board = self.workspace.scan_board(&self.id, None, None);
        board.await.unwrap()
    }
}

fn overview(board: &BoardView) -> Vec<(&str, Stage)> {
    let cards = board.cards.iter();
    cards
        .map(|item| (item.card.title.as_str(), item.card.stage))
        .collect()
}

const REPLY: &str =
    "Done.\n\n## Not done yet\n- Paging for the audit log\n- Export as a spreadsheet file\n";

#[tokio::test]
async fn a_conversation_becomes_cards_and_later_work_settles_them() {
    let it = fixture().await;
    let path = it.repo.path.clone();
    let title = |title: &str| json!({ "type": "custom-title", "customTitle": title });
    let mut events = vec![
        title("[WIP] Audit log"),
        asked(&path, "2026-12-01T10:00:00.000Z", "Show the audit log"),
        answered("2026-12-01T11:00:00.000Z", REPLY),
    ];
    it.claude(&path, "a", &events);
    let board = it.scan().await;
    assert_eq!(board.talks, 1);
    let mut found = overview(&board);
    found.sort_by_key(|(title, _)| *title);
    assert_eq!(
        found,
        [
            ("Audit log", Stage::Doing),
            ("Export as a spreadsheet file", Stage::Idea),
            ("Paging for the audit log", Stage::Idea),
        ]
    );
    let leftover = board
        .cards
        .iter()
        .find(|item| item.card.origin == Origin::Leftover)
        .unwrap();
    assert_eq!(leftover.card.reason, Some(Reason::Mentioned));
    assert!(leftover.card.sources[0].quote.starts_with("Not done yet\n"));

    // The mark changes, and a commit does one of the leftovers.
    events.push(title("[done] Audit log"));
    it.claude(&path, "a", &events);
    it.repo.write("x.txt", "x");
    it.repo.commit("feat: paging for the audit log");
    assert_eq!(
        overview(&it.scan().await),
        [
            ("Audit log", Stage::Done),
            ("Export as a spreadsheet file", Stage::Idea)
        ]
    );
}

#[tokio::test]
async fn cards_of_the_user_survive_a_scan_and_a_restart() {
    let it = fixture().await;
    let path = it.repo.path.clone();
    it.claude(
        &path,
        "a",
        &[
            asked(&path, "2026-12-01T10:00:00.000Z", "Show the audit log"),
            answered("2026-12-01T11:00:00.000Z", REPLY),
        ],
    );
    let board = it.scan().await;
    let mut found = board.cards.iter();
    let export = found.find(|item| item.card.title.starts_with("Export"));
    let id = &export.unwrap().card.id;
    let (title, note) = ("CSV export", "with a header");
    let change = it
        .workspace
        .change_card(&it.id, id, title, note, Stage::Planned, false);
    change.unwrap();
    let board = it
        .workspace
        .add_card(&it.id, " Dark mode ", "", Stage::Idea)
        .unwrap();
    let manual = board
        .cards
        .iter()
        .find(|item| item.card.origin == Origin::Manual)
        .unwrap();
    let manual = manual.card.id.clone();
    it.scan().await;

    let again = Workspace::open(Home::isolated_in(it.home.path())).unwrap();
    let board = again.board(&it.id).unwrap();
    assert!(overview(&board).contains(&("CSV export", Stage::Planned)));
    assert!(overview(&board).contains(&("Dark mode", Stage::Idea)));
    // Found cards would come back, so only cards of the user can be deleted.
    assert_eq!(
        again.remove_card(&it.id, id).unwrap_err().code,
        "bad_request"
    );
    assert_eq!(
        again.remove_card(&it.id, "nope").unwrap_err().code,
        "unknown_card"
    );
    assert_eq!(
        again.remove_card(&it.id, &manual).unwrap().cards.len(),
        board.cards.len() - 1
    );
    assert_eq!(
        again
            .add_card(&it.id, "  ", "", Stage::Idea)
            .unwrap_err()
            .code,
        "bad_request"
    );
}

/// Leaves a packed conversation where Codex would.
fn codex(home: &Path, folder: &Path, id: &str, text: &str) {
    let event = |at: &str, kind: &str, payload: Value| json!({ "timestamp": at, "type": kind, "payload": payload });
    let request = json!({ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": text }] });
    let events = lines(&[
        event(
            "2026-12-02T10:00:00Z",
            "session_meta",
            json!({ "id": id, "cwd": folder }),
        ),
        event("2026-12-02T10:00:01Z", "response_item", request),
        event(
            "2026-12-02T10:05:00Z",
            "event_msg",
            json!({ "type": "task_complete", "last_agent_message": "Sorted." }),
        ),
    ]);
    let packed = ruzstd::encoding::compress_to_vec(
        events.as_bytes(),
        ruzstd::encoding::CompressionLevel::Fastest,
    );
    let file = format!("agents/codex/sessions/2026/12/02/rollout-{id}.jsonl.zst");
    write(home.join(file), &packed);
}

#[tokio::test]
async fn reads_packed_conversations_of_codex() {
    let it = fixture().await;
    codex(it.home.path(), &it.repo.path, "c1", "Sort users by login");
    let names = json!({ "id": "c1", "thread_name": "User list" }).to_string();
    write(
        it.home.path().join("agents/codex/session_index.jsonl"),
        names.as_bytes(),
    );

    let board = it.scan().await;
    assert_eq!(overview(&board), [("User list", Stage::Done)]);
    assert_eq!(board.cards[0].card.sources[0].agent, Agent::Codex);
    // The earlier request is recognised while a new idea is typed.
    let hits = it
        .workspace
        .look_up(&it.id, "sort the users by login")
        .await
        .unwrap();
    assert_eq!(hits[0].quote, "Sort users by login");
}

#[tokio::test]
async fn looking_at_one_project_loses_nothing_of_another() {
    let it = fixture().await;
    let second = TestRepo::new();
    let id = it.workspace.add(&second.path).await.unwrap().id;
    // Codex keeps all projects in one place, so each scan meets both files.
    codex(it.home.path(), &it.repo.path, "c1", "Sort users by login");
    codex(it.home.path(), &second.path, "c2", "Print shipping labels");
    let own = [("Sort users by login", Stage::Done)];
    assert_eq!(overview(&it.scan().await), own);
    let other = it.workspace.scan_board(&id, None, None).await.unwrap();
    assert_eq!(overview(&other), [("Print shipping labels", Stage::Done)]);
    assert_eq!(overview(&it.scan().await), own);
}

#[tokio::test]
async fn other_projects_stay_out_and_the_folder_above_is_a_choice() {
    let it = fixture().await;
    let path = it.repo.path.clone();
    let above = path.parent().unwrap().to_path_buf();
    let twin = PathBuf::from(format!("{}-two", path.display()));
    let talk = |folder: &Path, text: &str| {
        [
            asked(folder, "2026-12-01T10:00:00.000Z", text),
            answered("2026-12-01T11:00:00.000Z", "ok"),
        ]
    };
    // `repo-two` starts with the same letters as `repo`.
    it.claude(&twin, "t", &talk(&twin, "Another project"));
    it.claude(&above, "u", &talk(&above, "Plan both parts"));
    // Without conversations of its own, the project uses the folder above.
    let board = it.scan().await;
    assert_eq!(overview(&board), [("Plan both parts", Stage::Done)]);
    let folder = board.above.unwrap();
    assert_eq!((folder.talks, folder.used), (1, true));

    it.claude(&path, "a", &talk(&path, "Own work"));
    assert_eq!(overview(&it.scan().await), [("Own work", Stage::Done)]);
    let both = it.workspace.scan_board(&it.id, Some(true), None);
    assert_eq!(both.await.unwrap().cards.len(), 2);
    // The decision is remembered.
    assert_eq!(it.scan().await.cards.len(), 2);
}

#[tokio::test]
async fn a_damaged_conversation_does_not_stop_the_others() {
    let it = fixture().await;
    let path = it.repo.path.clone();
    it.claude(
        &path,
        "good",
        &[
            asked(&path, "2026-12-01T10:00:00.000Z", "Fix the login"),
            answered("2026-12-01T11:00:00.000Z", "Fixed."),
        ],
    );
    let place = it.home.path().join("agents/codex/sessions/2026/12/02");
    write(place.join("bad.jsonl.zst"), b"not packed at all");
    write(place.join("half.jsonl"), b"{\"timestamp\":\"2026");
    assert_eq!(it.scan().await.talks, 1);
}

#[tokio::test]
async fn a_model_tidies_the_board_and_can_be_undone() {
    let reply = json!({ "overview": "One thing is open.", "cards": [
        { "title": "Rate limit", "note": "Asked for once.", "stage": "planned", "conversations": [1], "replaces": [1] },
        { "title": "Invented", "note": "", "stage": "idea", "conversations": [7], "replaces": [] } ] });
    let server = FakeServer::streaming(&chat_reply(&reply.to_string())).await;
    let fixture = fixture().await;
    let change = ProviderChange {
        name: None,
        base_url: server.url.clone(),
        model: "test-model".to_owned(),
        key: None,
    };
    let saved = fixture.workspace.save_provider("custom", change);
    saved.await.unwrap();
    let settings = Settings {
        default_provider: Some("custom".to_owned()),
        read_claude: Some(true),
        read_codex: Some(true),
        ..Settings::default()
    };
    fixture.workspace.save_settings(settings).unwrap();
    let summarize = async || {
        let (progress, mut events) = mpsc::channel(16);
        let listen = async { while events.recv().await.is_some() {} };
        let work = async {
            let progress = progress;
            let workspace = &fixture.workspace;
            workspace
                .summarize_board(&fixture.id, Language::English, &progress)
                .await
        };
        tokio::join!(work, listen).0
    };
    assert_eq!(summarize().await.unwrap_err().code, "no_conversations");
    let path = fixture.repo.path.clone();
    let request = "Add a rate limit. The token is ghp_0123456789abcdefghij";
    fixture.claude(
        &path,
        "a",
        &[
            asked(&path, "2026-12-01T10:00:00.000Z", request),
            answered("2026-12-01T11:00:00.000Z", "Which limit?"),
        ],
    );
    let board = summarize().await.unwrap();
    let titles: Vec<&str> = board
        .cards
        .iter()
        .map(|item| item.card.title.as_str())
        .collect();
    // Only the card with a real conversation, in the place of the one found by the rules.
    assert_eq!(titles, ["Rate limit"]);
    assert_eq!(board.overview.unwrap().text, "One thing is open.");
    let (_, body) = server.last_request();
    assert!(body.to_string().contains("rate limit") && !body.to_string().contains("ghp_"));

    let board = fixture.workspace.forget_summary(&fixture.id).unwrap();
    assert!(board.overview.is_none() && board.cards[0].card.title.starts_with("Add a rate limit"));
}

#[tokio::test]
async fn reads_nothing_before_the_user_agreed() {
    let it = fixture().await;
    let path = it.repo.path.clone();
    let request = asked(&path, "2026-12-01T10:00:00.000Z", "Show the audit log");
    let events = [request, answered("2026-12-01T11:00:00.000Z", REPLY)];
    it.claude(&path, "a", &events);
    let decide = |claude, codex| {
        let settings = Settings {
            read_claude: claude,
            read_codex: codex,
            ..Settings::default()
        };
        it.workspace.save_settings(settings).unwrap();
    };
    decide(None, None);
    // Counted by their files, so that the question can say what it is about.
    let sources = it.workspace.talk_sources().await.unwrap();
    assert_eq!((sources[0].found, sources[0].talks), (true, 1));
    assert!(!sources[1].found);
    let board = it.scan().await;
    assert_eq!((board.talks, board.cards.len()), (0, 0));
    assert!(
        it.workspace
            .look_up(&it.id, "audit log")
            .await
            .unwrap()
            .is_empty()
    );

    decide(Some(true), None);
    assert_eq!(it.scan().await.talks, 1);
    // Taking it back also takes back what was read.
    decide(Some(false), Some(false));
    let board = it.scan().await;
    assert_eq!((board.talks, board.cards.len()), (0, 0));
}
