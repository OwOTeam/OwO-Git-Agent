//! A list or a plan of a project that gets another name or another folder.
#![allow(clippy::unwrap_used)]

mod common;

use common::talks::{Fixture, fixture};
use owo_git_domain::board::Agent;
use owo_git_domain::board::lookup::Shown;
use owo_git_domain::board::numbering::CardRef;
use owo_git_engine::workspace::{BoardView, ClaimWish};
use serde_json::json;

const LIST: &str = "# To do\r\n\r\n- [ ] Export\r\n- [ ] Sort\r\n- [ ] Themes\r\n";

async fn scan(it: &Fixture) -> BoardView {
    let board = it.workspace.scan_board(&it.id, None, None);
    board.await.unwrap()
}

/// Reads these files, whatever the program would do by itself.
async fn choose(it: &Fixture, files: &[(&str, bool)]) -> BoardView {
    let files = files.iter().map(|(path, used)| ((*path).to_owned(), *used));
    let board = it.workspace.scan_board(&it.id, None, Some(files.collect()));
    board.await.unwrap()
}

fn card<'a>(board: &'a BoardView, title: &str) -> &'a Shown {
    let mut cards = board.cards.iter();
    cards.find(|shown| shown.card.title == title).unwrap()
}

fn path_of(shown: &Shown) -> &str {
    &shown.card.file.as_ref().unwrap().path
}

fn talk(it: &Fixture, name: &str) {
    let folder = it.repo.path.to_string_lossy();
    let special = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
    let place: String = folder.chars().map(special).collect();
    let folder = it.home.path().join("agents/claude/projects").join(place);
    let asked = json!({ "parentUuid": null, "type": "user", "timestamp": "2026-12-01T10:00:00.000Z",
        "cwd": it.repo.path, "message": { "content": "Write the export" } });
    // Without an answer, it would be in the trash.
    let answered = json!({ "type": "assistant", "timestamp": "2026-12-01T10:01:00.000Z",
        "message": { "stop_reason": "end_turn", "content": [{ "type": "text", "text": "Done." }] } });
    std::fs::create_dir_all(&folder).unwrap();
    let lines = format!("{asked}\n{answered}\n");
    std::fs::write(folder.join(format!("{name}.jsonl")), lines).unwrap();
}

/// A label, an importance and a conversation, as the user adds them.
fn give(it: &Fixture, card: &str) {
    let (workspace, id) = (&it.workspace, &it.id);
    let labels = ["mine".to_owned()];
    workspace.label_card(id, card, &labels).unwrap();
    workspace.weigh_card(id, card, Some(3)).unwrap();
    let wish = ClaimWish {
        agent: Agent::Claude,
        talk: Some("a".to_owned()),
        task: None,
        claimed: true,
    };
    workspace.claim_card(id, card, &wish).unwrap();
}

fn has_all(shown: &Shown) -> bool {
    let card = &shown.card;
    card.labels == ["mine"] && card.weight() == 3 && card.more.claims.len() == 1
}

/// Renames a file without telling Git, as an editor does it.
fn rename(it: &Fixture, old: &str, new: &str) {
    let [old, new] = [old, new].map(|path| it.repo.path.join(path));
    std::fs::create_dir_all(new.parent().unwrap()).unwrap();
    std::fs::rename(old, new).unwrap();
}

#[tokio::test]
async fn a_list_in_another_folder_keeps_its_cards() {
    let it = fixture().await;
    it.repo.write("TODO.md", LIST);
    it.repo.commit("docs: list");
    talk(&it, "a");
    let export = card(&scan(&it).await, "Export").card.id.clone();
    give(&it, &export);
    let seen = scan(&it).await.numbering;

    rename(&it, "TODO.md", "docs/TODO.md");
    // Before the commit, after it, and once more.
    for step in 0..3 {
        if step == 1 {
            it.repo.commit("docs: move the list");
        }
        let board = scan(&it).await;
        let now = card(&board, "Export");
        assert_eq!(path_of(now), "docs/TODO.md");
        assert!(has_all(now) && now.card.id != export);
        let lines = board.cards.iter().filter(|one| one.card.file.is_some());
        assert_eq!(lines.count(), 3);
    }
    // A window that still shows the board from before means the same card.
    let old = CardRef::new(&export, Some(seen));
    let board = it.workspace.weigh_card(&it.id, old, Some(1)).unwrap();
    assert_eq!(card(&board, "Export").card.weight(), 1);
}

#[tokio::test]
async fn a_file_that_was_read_is_read_under_its_new_name() {
    // The user chose the first one, and the second one is read by itself.
    for (old, new) in [("web/TODO.md", "app/TODO.md"), ("TODO.md", "notes/TODO.md")] {
        let it = fixture().await;
        it.repo.write(old, LIST);
        it.repo.write("other/TODO.md", "- [ ] Something else\n");
        it.repo.commit("docs: list");
        talk(&it, "a");
        let chosen = [(old, true)];
        let files = if old == "TODO.md" { &[][..] } else { &chosen };
        let export = card(&choose(&it, files).await, "Export").card.id.clone();
        give(&it, &export);
        rename(&it, old, new);
        for _ in 0..2 {
            let board = scan(&it).await;
            let now = card(&board, "Export");
            assert!(has_all(now) && path_of(now) == new);
            let read = board.files.iter().filter(|file| file.used);
            let read: Vec<&str> = read.map(|file| &file.path[..]).collect();
            assert_eq!(read, [new]);
        }
        // It can be turned off as before, and then it stays like that.
        choose(&it, &[(new, false)]).await;
        assert!(scan(&it).await.files.iter().all(|file| !file.used));
    }
}

#[tokio::test]
async fn a_file_that_is_still_there_was_not_renamed() {
    let it = fixture().await;
    it.repo.write("TODO.md", LIST);
    it.repo.commit("docs: list");
    talk(&it, "a");
    let export = card(&scan(&it).await, "Export").card.id.clone();
    give(&it, &export);
    // Git does not list it any more, but the user has not moved it.
    it.repo.write(".gitignore", "/TODO.md\n");
    it.repo.git(&["rm", "-q", "--cached", "TODO.md"]);
    it.repo.write("docs/TODO.md", LIST);
    let board = scan(&it).await;
    let now = card(&board, "Export");
    assert_eq!(path_of(now), "docs/TODO.md");
    assert!(!has_all(now) && now.card.labels.is_empty());
}

#[tokio::test]
async fn a_new_place_that_the_user_turned_off_is_left_alone() {
    let it = fixture().await;
    it.repo.write("TODO.md", LIST);
    it.repo.write("docs/TODO.md", "- [ ] Old\n");
    it.repo.commit("docs: lists");
    choose(&it, &[("docs/TODO.md", false)]).await;
    std::fs::remove_file(it.repo.path.join("docs/TODO.md")).unwrap();
    scan(&it).await;
    rename(&it, "TODO.md", "docs/TODO.md");
    let board = scan(&it).await;
    assert!(board.cards.is_empty() && board.files.iter().all(|file| !file.used));
}

#[tokio::test]
async fn a_list_can_have_another_name_on_another_branch() {
    let it = fixture().await;
    it.repo.write("TODO.md", LIST);
    it.repo.commit("docs: list");
    talk(&it, "a");
    let board = scan(&it).await;
    for title in ["Export", "Themes"] {
        give(&it, &card(&board, title).card.id);
    }
    // There, the file is in another folder, and one line of it is gone.
    it.repo.git(&["switch", "-q", "-c", "work"]);
    std::fs::remove_file(it.repo.path.join("TODO.md")).unwrap();
    let shorter = LIST.replace("- [ ] Themes\r\n", "");
    it.repo.write("docs/TODO.md", &shorter);
    it.repo.commit("docs: move the list");
    for _ in 0..2 {
        let board = scan(&it).await;
        assert!(has_all(card(&board, "Export")));
        let away = &board.away[0];
        assert_eq!((&away.path[..], away.count), ("TODO.md", 1));
        it.repo.git(&["switch", "-q", "main"]);
        let board = scan(&it).await;
        assert!(board.away.is_empty());
        for title in ["Export", "Themes"] {
            let now = card(&board, title);
            assert!(has_all(now) && path_of(now) == "TODO.md");
        }
        it.repo.git(&["switch", "-q", "work"]);
    }
}
