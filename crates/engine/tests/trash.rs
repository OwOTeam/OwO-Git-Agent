//! The trash of the board, and deleting conversations from it. Everything lies
//! in a folder of its own: the real conversations are never touched.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use common::TestRepo;
use owo_git_domain::board::Stage;
use owo_git_domain::board::trash::Cause;
use owo_git_domain::model::Settings;
use owo_git_engine::store::Home;
use owo_git_engine::talks::{Refusal, Removal};
use owo_git_engine::workspace::{BoardView, SeenTalk, Workspace};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Fixture {
    _repo: TestRepo,
    home: TempDir,
    folder: PathBuf,
    workspace: Workspace,
    id: String,
}

async fn fixture() -> Fixture {
    let repo = TestRepo::new();
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let settings = Settings {
        read_claude: Some(true),
        read_codex: Some(true),
        ..Settings::default()
    };
    workspace.save_settings(settings).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    let special = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
    let name: String = repo.path.to_string_lossy().chars().map(special).collect();
    Fixture {
        folder: home.path().join("agents/claude/projects").join(name),
        _repo: repo,
        home,
        workspace,
        id,
    }
}

/// Lets a file look as if nobody had touched it for a day.
fn rest(file: &Path) {
    let yesterday = SystemTime::now() - Duration::from_secs(86_400);
    let file = std::fs::File::options().write(true).open(file).unwrap();
    file.set_modified(yesterday).unwrap();
}

impl Fixture {
    fn save(&self, talk: &str, events: &[Value]) -> PathBuf {
        let file = self.folder.join(format!("{talk}.jsonl"));
        std::fs::create_dir_all(&self.folder).unwrap();
        let lines: String = events.iter().map(|event| format!("{event}\n")).collect();
        std::fs::write(&file, lines).unwrap();
        rest(&file);
        file
    }

    fn ask(&self, day: u8, text: &str) -> Value {
        json!({ "parentUuid": null, "type": "user", "timestamp": format!("2026-12-{day:02}T10:00:00.000Z"),
            "cwd": self._repo.path, "message": { "content": text } })
    }

    async fn scan(&self) -> BoardView {
        let board = self.workspace.scan_board(&self.id, None, None);
        board.await.unwrap()
    }

    async fn plan(&self, talks: &[&str]) -> Vec<Removal> {
        let talks: Vec<String> = talks.iter().map(|&talk| talk.to_owned()).collect();
        let plan = self.workspace.plan_removal(&self.id, &talks);
        plan.await.unwrap()
    }

    /// Agrees to what `plan` said.
    async fn delete(&self, plan: &[Removal]) -> Vec<Removal> {
        let seen = plan.iter().map(|removal| SeenTalk {
            talk: removal.talk.clone(),
            bytes: removal.bytes,
            ..SeenTalk::default()
        });
        let seen: Vec<SeenTalk> = seen.collect();
        let done = self.workspace.remove_talks(&self.id, &seen);
        done.await.unwrap().talks
    }
}

fn say(day: u8, id: &str, text: &str) -> Value {
    json!({ "parentUuid": null, "type": "assistant", "timestamp": format!("2026-12-{day:02}T11:00:00.000Z"),
        "message": { "id": id, "stop_reason": "end_turn", "content": [{ "type": "text", "text": text }] } })
}

fn used_up(day: u8) -> Value {
    json!({ "parentUuid": null, "type": "assistant", "timestamp": format!("2026-12-{day:02}T11:00:00.000Z"),
        "isApiErrorMessage": true, "error": "rate_limit",
        "message": { "id": "e", "model": "<synthetic>", "stop_reason": "stop_sequence",
            "content": [{ "type": "text", "text": "You've hit your limit" }] } })
}

fn causes(board: &BoardView) -> Vec<(&str, Cause)> {
    let trash = board.trash.iter();
    let mut causes: Vec<_> = trash.map(|item| (item.talk.as_str(), item.cause)).collect();
    causes.sort_by_key(|(talk, _)| *talk);
    causes
}

fn titles(board: &BoardView) -> Vec<&str> {
    let mut titles: Vec<_> = board
        .cards
        .iter()
        .map(|shown| shown.card.title.as_str())
        .collect();
    titles.sort_unstable();
    titles
}

#[tokio::test]
async fn conversations_that_came_to_nothing_leave_the_board() {
    let it = fixture().await;
    it.save("limit", &[it.ask(1, "Add paging"), used_up(1)]);
    let stop = it.ask(2, "[Request interrupted by user]");
    it.save("stopped", &[it.ask(2, "Sort the list"), stop.clone()]);
    let command = "<command-name>/model</command-name>\n<command-args></command-args>";
    it.save("command", &[it.ask(3, command)]);
    // An answer, and then the credit was used up.
    it.save(
        "work",
        &[
            it.ask(4, "Sign-in"),
            say(4, "1", "Half done"),
            it.ask(5, "Go on"),
            used_up(5),
        ],
    );
    it.save(
        "old",
        &[
            it.ask(6, "Export"),
            say(6, "2", "Which format?"),
            it.ask(6, "CSV"),
            stop,
        ],
    );
    let copy = [
        it.ask(6, "Export"),
        say(6, "2", "Which format?"),
        it.ask(7, "XLSX"),
        say(7, "3", "Done"),
    ];
    it.save("new", &copy);

    let board = it.scan().await;
    assert_eq!(
        causes(&board),
        [
            ("command", Cause::Command),
            ("limit", Cause::Limit),
            // It has a question that is not in the new one.
            ("old", Cause::Resent),
            ("stopped", Cause::Interrupted),
        ]
    );
    assert_eq!(titles(&board), ["Export", "Sign-in"]);
    assert_eq!(board.talks, 2);
    let known = |talk: &str| board.trash.iter().find(|item| item.talk == talk).unwrap();
    assert_eq!(known("command").opening, "/model");
    assert_eq!(known("old").newer.as_deref(), Some("new"));
    assert!(known("limit").bytes > 100);

    // Back on the board, and it stays there after the next scan.
    let back = ["limit".to_owned()];
    let board = it
        .workspace
        .put_talks_back(&it.id, &back, true)
        .await
        .unwrap();
    assert_eq!(titles(&board), ["Add paging", "Export", "Sign-in"]);
    assert_eq!(causes(&it.scan().await).len(), 3);
    let board = it
        .workspace
        .put_talks_back(&it.id, &back, false)
        .await
        .unwrap();
    assert_eq!(causes(&board).len(), 4);

    // Somebody answered after all.
    it.save(
        "stopped",
        &[it.ask(2, "Sort the list"), say(8, "4", "Sorted")],
    );
    let board = it.scan().await;
    assert_eq!(titles(&board), ["Export", "Sign-in", "Sort the list"]);
}

#[tokio::test]
async fn a_card_the_user_moved_is_not_taken_away() {
    let it = fixture().await;
    // The title keeps it on the board, until somebody removes the mark.
    let title = |title: &str| json!({ "type": "custom-title", "customTitle": title });
    it.save("a", &[title("[WIP] Paging"), it.ask(1, "Add paging")]);
    let board = it.scan().await;
    assert_eq!((titles(&board), board.trash.len()), (vec!["Paging"], 0));
    let card = board.cards[0].card.id.clone();
    let workspace = &it.workspace;
    workspace
        .change_card(&it.id, &card, "Paging", "", Stage::Planned, false)
        .unwrap();
    it.save("a", &[title("Paging"), it.ask(1, "Add paging")]);
    let board = it.scan().await;
    assert_eq!((titles(&board), board.trash.len()), (vec!["Paging"], 0));
}

#[tokio::test]
async fn only_what_was_agreed_to_is_deleted() {
    let it = fixture().await;
    let limit = it.save("limit", &[it.ask(1, "Add paging"), used_up(1)]);
    let other = it.save("other", &[it.ask(2, "Sort the list"), used_up(2)]);
    let good = it.save("good", &[it.ask(3, "Sign-in"), say(3, "1", "Done")]);
    let results = it.folder.join("limit/tool-results");
    std::fs::create_dir_all(&results).unwrap();
    std::fs::write(results.join("1.txt"), "0123456789").unwrap();
    let memory = it.folder.join("memory/MEMORY.md");
    std::fs::create_dir_all(memory.parent().unwrap()).unwrap();
    std::fs::write(&memory, "keep").unwrap();
    it.scan().await;

    let plan = it.plan(&["limit", "good", "unknown"]).await;
    let bytes = std::fs::metadata(&limit).unwrap().len() + 10;
    assert_eq!((plan[0].bytes, plan[0].refused), (bytes, None));
    // Only what is in the trash can go.
    assert_eq!(plan[1].refused, Some(Refusal::Wanted));
    assert_eq!(plan[2].refused, Some(Refusal::Wanted));
    assert!(limit.exists() && results.exists());

    // It grew after the question.
    let mut old = plan.clone();
    old[0].bytes -= 1;
    assert_eq!(it.delete(&old).await[0].refused, Some(Refusal::Changed));
    assert!(limit.exists());

    let done = it.delete(&plan).await;
    assert_eq!(done[0].refused, None);
    assert!(!limit.exists() && !it.folder.join("limit").exists());
    assert!(good.exists() && other.exists() && memory.exists());
    assert_eq!(causes(&it.workspace.board(&it.id).unwrap()).len(), 1);
}

#[tokio::test]
async fn a_file_of_another_project_is_not_deleted_along_with_it() {
    let it = fixture().await;
    let other = TestRepo::new();
    let own = it.save("limit", &[it.ask(1, "Add paging"), used_up(1)]);
    // The conversation went on in another project, under the same id.
    let special = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
    let name: String = other.path.to_string_lossy().chars().map(special).collect();
    let folder = it.home.path().join("agents/claude/projects").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let mut asked = it.ask(2, "Add paging here, too");
    asked["cwd"] = json!(other.path);
    let theirs = folder.join("limit.jsonl");
    std::fs::write(&theirs, format!("{asked}\n{}\n", say(2, "1", "Done"))).unwrap();
    rest(&theirs);
    let id = it.workspace.add(&other.path).await.unwrap().id;
    it.workspace.scan_board(&id, None, None).await.unwrap();
    it.scan().await;

    let plan = it.plan(&["limit"]).await;
    assert_eq!(json!(plan[0].refused), json!("elsewhere"));
    it.delete(&plan).await;
    assert!(own.exists() && theirs.exists());
}

#[tokio::test]
async fn what_is_open_or_still_needed_stays() {
    let it = fixture().await;
    let open = it.save("open", &[it.ask(1, "Add paging"), used_up(1)]);
    let sessions = it.home.path().join("agents/claude/sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(sessions.join("4711.json"), r#"{"sessionId":"open"}"#).unwrap();
    let fresh = it.save("fresh", &[it.ask(1, "Sort the list"), used_up(1)]);
    std::fs::File::options()
        .write(true)
        .open(&fresh)
        .unwrap()
        .set_modified(SystemTime::now())
        .unwrap();
    // The copy still points to a result in the folder of the old one.
    let first = [it.ask(2, "Export"), say(2, "1", "Which format?")];
    let old = it.save("old", &first);
    let results = it.folder.join("old/tool-results");
    std::fs::create_dir_all(&results).unwrap();
    std::fs::write(results.join("1.txt"), "result").unwrap();
    let place = json!({ "type": "user", "message": { "content": [{ "type": "tool_result",
        "content": format!("saved to {}", results.join("1.txt").display()) }] } });
    let copy = [
        first[0].clone(),
        first[1].clone(),
        place,
        it.ask(3, "CSV"),
        say(3, "2", "Done"),
    ];
    it.save("new", &copy);
    it.scan().await;

    let plan = it.plan(&["open", "fresh", "old"]).await;
    let of = |talk: &str| plan.iter().find(|removal| removal.talk == talk).unwrap();
    assert_eq!(of("open").refused, Some(Refusal::Running));
    assert_eq!(of("fresh").refused, Some(Refusal::Running));
    assert_eq!((of("old").refused, of("old").files_stay), (None, true));
    assert_eq!(of("old").bytes, std::fs::metadata(&old).unwrap().len());

    it.delete(&plan).await;
    assert!(open.exists() && fresh.exists());
    assert!(!old.exists() && results.join("1.txt").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn links_are_neither_followed_nor_deleted() {
    let it = fixture().await;
    let elsewhere = tempfile::tempdir().unwrap();
    let real = it.save("real", &[it.ask(1, "Add paging"), used_up(1)]);
    let target = elsewhere.path().join("mine.jsonl");
    std::fs::rename(&real, &target).unwrap();
    std::os::unix::fs::symlink(&target, it.folder.join("link.jsonl")).unwrap();
    // A folder that leads out of the place of the conversations.
    let plain = it.save("plain", &[it.ask(2, "Sort the list"), used_up(2)]);
    std::fs::create_dir_all(it.folder.join("plain")).unwrap();
    std::fs::write(elsewhere.path().join("note.txt"), "keep").unwrap();
    std::os::unix::fs::symlink(elsewhere.path(), it.folder.join("plain/subagents")).unwrap();
    it.scan().await;

    let plan = it.plan(&["link", "plain"]).await;
    let of = |talk: &str| plan.iter().find(|removal| removal.talk == talk).unwrap();
    assert_eq!(of("link").refused, Some(Refusal::Failed));
    it.delete(&plan).await;
    assert!(target.exists() && !plain.exists());
    assert!(elsewhere.path().join("note.txt").exists());
}
