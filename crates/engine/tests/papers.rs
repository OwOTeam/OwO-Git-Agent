//! Plans and to-do lists of a project on its board.
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;

use common::TestRepo;
use owo_git_domain::board::lines::SeenLine;
use owo_git_domain::board::{Origin, Reason, Stage};
use owo_git_domain::leaks::Reach;
use owo_git_domain::model::Settings;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{BoardView, Workspace};
use tempfile::TempDir;

struct Fixture {
    repo: TestRepo,
    _home: TempDir,
    workspace: Workspace,
    id: String,
}

async fn fixture(files: &[(&str, &str)]) -> Fixture {
    let repo = TestRepo::new();
    for (path, text) in files {
        repo.write(path, text);
    }
    repo.commit("docs: plans");
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    // Files of the project need no permission to read conversations.
    let settings = Settings {
        read_claude: Some(false),
        read_codex: Some(false),
        ..Settings::default()
    };
    workspace.save_settings(settings).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    Fixture {
        repo,
        _home: home,
        workspace,
        id,
    }
}

impl Fixture {
    async fn scan(&self, files: Option<(&str, bool)>) -> BoardView {
        let files = files.map(|(path, used)| BTreeMap::from([(path.to_owned(), used)]));
        let board = self.workspace.scan_board(&self.id, None, files);
        board.await.unwrap()
    }
}

/// Title and column, sorted by title.
fn cards(board: &BoardView) -> Vec<(&str, Stage)> {
    let mut cards: Vec<_> = board
        .cards
        .iter()
        .map(|shown| (shown.card.title.as_str(), shown.card.stage))
        .collect();
    cards.sort_unstable_by_key(|(title, _)| *title);
    cards
}

fn id_of(board: &BoardView, title: &str) -> String {
    let mut cards = board.cards.iter();
    let shown = cards.find(|shown| shown.card.title == title).unwrap();
    shown.card.id.clone()
}

fn line_of(board: &BoardView, title: &str) -> SeenLine {
    let mut cards = board.cards.iter();
    let shown = cards.find(|shown| shown.card.title == title).unwrap();
    shown.line.clone().unwrap()
}

const LIST: &str = "# To do\r\n\r\n- [ ] Export\r\n- [x] Sort\r\n- [ ] [idea] Themes\r\n";

#[tokio::test]
async fn usual_files_are_read_and_others_on_request() {
    let it = fixture(&[
        ("docs/TODO.md", LIST),
        ("PLAN.md", "# Next year\n\nFaster and nicer.\n"),
        ("docs/plans/window.md", "# A window\n- [x] one\n- [ ] two\n"),
    ])
    .await;
    let board = it.scan(None).await;
    assert_eq!(
        cards(&board),
        [
            ("Export", Stage::Planned),
            ("Next year", Stage::Idea),
            ("Sort", Stage::Done),
            ("Themes", Stage::Idea)
        ]
    );
    let waits = |board: &BoardView| {
        let waiting = board.cards.iter().filter(|shown| shown.card.unsorted);
        waiting
            .map(|shown| shown.card.title.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(waits(&board), ["Next year"]);
    let used: Vec<_> = board
        .files
        .iter()
        .map(|file| (&file.path[..], file.used))
        .collect();
    assert_eq!(
        used,
        [
            ("docs/TODO.md", true),
            ("PLAN.md", true),
            ("docs/plans/window.md", false)
        ]
    );

    // The choice is remembered, and so is where a card was put.
    let more = it.scan(Some(("docs/plans/window.md", true))).await;
    let plan = more
        .cards
        .iter()
        .find(|shown| shown.card.title == "A window")
        .unwrap();
    let file = plan.card.file.as_ref().unwrap();
    assert_eq!((plan.card.stage, file.done, file.all), (Stage::Doing, 1, 2));
    assert_eq!(plan.card.reason, Some(Reason::Begun));
    let card = id_of(&more, "Next year");
    let moved = it
        .workspace
        .change_card(&it.id, &card, "Next year", "", Stage::Doing, false);
    assert!(waits(&moved.unwrap()).is_empty());
    let again = it.scan(None).await;
    assert!(cards(&again).contains(&("Next year", Stage::Doing)) && waits(&again).is_empty());
    assert!(cards(&again).contains(&("A window", Stage::Doing)));

    // It can go back, also a plan that never waited, and stays there.
    let window = id_of(&again, "A window");
    for (card, title) in [(&card, "Next year"), (&window, "A window")] {
        let back = it
            .workspace
            .change_card(&it.id, card, title, "", Stage::Idea, true);
        assert!(waits(&back.unwrap()).contains(&title.to_owned()));
    }
    let mut waiting = waits(&it.scan(None).await);
    waiting.sort_unstable();
    assert_eq!(waiting, ["A window", "Next year"]);
    assert_eq!(
        it.repo.read("PLAN.md"),
        "# Next year\n\nFaster and nicer.\n"
    );
    // An idea by hand has no file that could be sorted.
    let noted = it.workspace.add_card(&it.id, "By hand", "", Stage::Idea);
    let noted = id_of(&noted.unwrap(), "By hand");
    let refused = it
        .workspace
        .change_card(&it.id, &noted, "By hand", "", Stage::Idea, true);
    assert_eq!(refused.unwrap_err().code, "bad_request");

    // A file that is not wanted takes its cards along, also those that were moved.
    let fewer = it.scan(Some(("PLAN.md", false))).await;
    assert!(!cards(&fewer).iter().any(|(title, _)| *title == "Next year"));
    // Something that is no plan cannot be asked for.
    let odd = it.scan(Some(("file.txt", true))).await;
    assert!(!odd.files.iter().any(|file| file.path == "file.txt"));
}

#[tokio::test]
async fn a_box_is_ticked_in_the_file_and_nothing_else() {
    let it = fixture(&[("TODO.md", LIST)]).await;
    let board = it.scan(None).await;
    let card = id_of(&board, "Export");
    let line = line_of(&board, "Export");
    // Somebody added a line meanwhile: the box is found again.
    it.repo.write(
        "TODO.md",
        &LIST.replace("- [ ] Export", "- [ ] First\r\n- [ ] Export"),
    );
    let ticked = it.workspace.tick_line(&it.id, &line, true).await.unwrap();
    let text = std::fs::read_to_string(it.repo.path.join("TODO.md")).unwrap();
    assert_eq!(
        text,
        LIST.replace("- [ ] Export", "- [ ] First\r\n- [x] Export")
    );
    assert!(cards(&ticked.board).contains(&("Export", Stage::Done)));
    let back = it.workspace.tick_line(&it.id, &ticked.line, false).await;
    let back = back.unwrap();
    assert!(cards(&back.board).contains(&("Export", Stage::Planned)));

    // A card the user moved follows the file as soon as that changes.
    let change = it
        .workspace
        .change_card(&it.id, &card, "Export", "soon", Stage::Doing, false);
    assert!(cards(&change.unwrap()).contains(&("Export", Stage::Doing)));
    let done = it.workspace.tick_line(&it.id, &back.line, true).await;
    let done = done.unwrap();
    assert!(cards(&done.board).contains(&("Export", Stage::Done)));

    // The words are gone, so there is nothing to tick, and the file stays.
    it.repo.write("TODO.md", "- [ ] Import\n");
    let error = it
        .workspace
        .tick_line(&it.id, &done.line, true)
        .await
        .unwrap_err();
    assert_eq!(error.code, "file_changed");
    assert_eq!(
        std::fs::read_to_string(it.repo.path.join("TODO.md")).unwrap(),
        "- [ ] Import\n"
    );
    assert_eq!(cards(&it.scan(None).await), [("Import", Stage::Planned)]);
}

#[tokio::test]
async fn files_are_read_before_anybody_was_asked_about_conversations() {
    let it = fixture(&[("TODO.md", LIST)]).await;
    it.workspace.save_settings(Settings::default()).unwrap();
    let board = it.scan(None).await;
    assert_eq!((board.cards.len(), board.scanned_at), (3, None));
}

#[tokio::test]
async fn only_a_box_can_be_ticked() {
    let it = fixture(&[("PLAN.md", "# A\n- [ ] one\n")]).await;
    let board = it.scan(None).await;
    assert!(
        board
            .cards
            .iter()
            .all(|shown| shown.card.origin == Origin::File)
    );
    // Labels go into the heading of a plan, but it has no box.
    let heading = line_of(&board, "A");
    assert_eq!((heading.line, &heading.text[..]), (1, "# A"));
    let refused = it.workspace.tick_line(&it.id, &heading, true).await;
    assert_eq!(refused.unwrap_err().code, "file_changed");
    // No other file is written, whatever a request says.
    it.repo.write("notes.md", "# A\n- [ ] one\n");
    let other = SeenLine {
        path: "notes.md".to_owned(),
        line: 2,
        text: "- [ ] one".to_owned(),
        ..heading
    };
    let refused = it.workspace.tick_line(&it.id, &other, true).await;
    assert_eq!(refused.unwrap_err().code, "file_changed");
    assert_eq!(it.repo.read("notes.md"), "# A\n- [ ] one\n");
}

#[tokio::test]
async fn who_can_read_it_depends_on_the_remote() {
    let it = fixture(&[("TODO.md", LIST)]).await;
    let readers = || it.workspace.readers(&it.id);
    assert_eq!(readers().await.unwrap(), Reach::Local);
    it.repo.with_remote();
    assert_eq!(readers().await.unwrap(), Reach::Private);
}

#[tokio::test]
async fn a_line_is_only_written_into_the_file_that_was_checked() {
    let it = fixture(&[("TODO.md", "- [ ] Tests\n- [ ] Tests\n")]).await;
    let git = it.repo.engine();
    let (old, new) = (["- [ ] Tests".to_owned()], ["- [x] Tests".to_owned()]);
    // The first one is gone since then, and the second line says the same.
    let seen = it.repo.read("TODO.md");
    let now = "- [ ] Sort\n- [ ] Tests\n- [ ] Tests\n";
    it.repo.write("TODO.md", now);
    let refused = git.edit_unchanged("TODO.md", &seen, 2, &old, &new).await;
    assert_eq!(refused.unwrap_err().code, "file_changed");
    assert_eq!(it.repo.read("TODO.md"), now);
    let done = git.edit_unchanged("TODO.md", now, 2, &old, &new).await;
    assert!(done.is_ok());
    assert_eq!(
        it.repo.read("TODO.md"),
        now.replacen("[ ] Tests", "[x] Tests", 1)
    );
}
