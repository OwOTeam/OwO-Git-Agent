//! Two windows show the same board, and one of them is older. What the user
//! does there means the line they see, or nothing.
#![allow(clippy::unwrap_used)]

mod common;

use common::talks::{Fixture, fixture};
use owo_git_domain::board::numbering::CardRef;
use owo_git_domain::board::order::Rule;
use owo_git_domain::board::{Agent, Stage};
use owo_git_engine::Result;
use owo_git_engine::workspace::{BoardView, ClaimWish, TaskWish};
use serde_json::Value;

const SAME: &str = "- [ ] Tests\n- [ ] Tests\n";
const MARKED: &str = "- [ ] [WIP] Tests\n- [ ] Tests\n";

async fn scan(it: &Fixture) -> BoardView {
    let board = it.workspace.scan_board(&it.id, None, None);
    board.await.unwrap()
}

/// How a window names the card of this line that shows the board.
fn at(board: &BoardView, line: usize) -> CardRef {
    let mut cards = board.cards.iter();
    let card = cards.find(|one| one.card.file.as_ref().unwrap().line == Some(line));
    card.unwrap().into()
}

fn weights(board: &BoardView) -> [Option<u8>; 2] {
    [1, 2].map(|line| {
        let id = at(board, line).id;
        let card = board.cards.iter().find(|one| one.card.id == id);
        card.unwrap().own_weight
    })
}

/// What an older window gets for something that is not certain any more.
fn is_refused<T: std::fmt::Debug>(answer: Result<T>) {
    assert_eq!(answer.unwrap_err().code, "file_changed");
}

/// The first window has read `SAME`. The other one has read `MARKED` since then,
/// so the id of the first line belongs to the second one.
async fn two_windows() -> (Fixture, BoardView) {
    let it = fixture().await;
    it.repo.write("TODO.md", SAME);
    it.repo.commit("docs: list");
    let older = scan(&it).await;
    it.repo.write("TODO.md", MARKED);
    let newer = scan(&it).await;
    assert_eq!((older.numbering, newer.numbering), (0, 1));
    assert_eq!(at(&older, 1).id, at(&newer, 2).id);
    (it, older)
}

#[tokio::test]
async fn an_older_window_ticks_the_line_it_shows() {
    let (it, older) = two_windows().await;
    let (workspace, id) = (&it.workspace, &it.id);
    let ticked = workspace.tick_card(id, at(&older, 1), true).await;
    assert_eq!(it.repo.read("TODO.md"), "- [x] [WIP] Tests\n- [ ] Tests\n");
    assert_eq!(ticked.unwrap().numbering, 1);
    // Reading again without news is no step, so it goes on.
    scan(&it).await;
    let second = workspace.tick_card(id, at(&older, 2), true).await;
    assert!(second.is_ok());
    assert_eq!(it.repo.read("TODO.md"), "- [x] [WIP] Tests\n- [x] Tests\n");
}

#[tokio::test]
async fn an_older_window_gives_labels_to_the_line_it_shows() {
    let (it, older) = two_windows().await;
    let (workspace, id) = (&it.workspace, &it.id);
    let labels = ["api".to_owned()];
    let first = || at(&older, 1);
    let change = workspace.labels_in_file(id, first(), &labels).await;
    let change = change.unwrap();
    assert_eq!((change.line, &change.old[..]), (1, "- [ ] [WIP] Tests"));
    let written = workspace.write_labels(id, first(), &labels, &change.old);
    let board = written.await.unwrap();
    let text = "- [ ] [WIP-api] Tests\n- [ ] Tests\n";
    assert_eq!((it.repo.read("TODO.md"), board.numbering), (text.into(), 2));

    // This was another step, and nobody can follow two of them.
    is_refused(workspace.labels_in_file(id, first(), &labels).await);
    let again = workspace.write_labels(id, first(), &labels, &change.new);
    is_refused(again.await);
    is_refused(workspace.tick_card(id, first(), true).await);
    is_refused(workspace.label_card(id, first(), &labels));
    is_refused(workspace.weigh_card(id, first(), Some(3)));
    let change = workspace.change_card(id, first(), "Mine", "", Stage::Done, false);
    is_refused(change);
    let done = (Stage::Done, false);
    is_refused(workspace.place_card(id, first(), done, None));
    let ids = older.cards.iter().map(|one| one.card.id.clone());
    let mine = Some(ids.collect());
    is_refused(workspace.arrange_board(id, Rule::Mine, mine, Some(older.numbering)));
    assert_eq!(it.repo.read("TODO.md"), text);
    assert_eq!(workspace.board(id).unwrap(), board);
}

#[tokio::test]
async fn what_stays_on_the_board_goes_to_the_same_line_too() {
    let (it, older) = two_windows().await;
    let (workspace, id) = (&it.workspace, &it.id);
    let weighed = workspace.weigh_card(id, at(&older, 1), Some(3)).unwrap();
    assert_eq!(weights(&weighed), [Some(3), None]);
    let weighed = workspace.weigh_card(id, at(&older, 2), Some(1)).unwrap();
    assert_eq!(weights(&weighed), [Some(3), Some(1)]);
    let ids: Vec<String> = [2, 1].map(|line| at(&older, line).id).into();
    let sorted = workspace.arrange_board(id, Rule::Mine, Some(ids), Some(older.numbering));
    let sorted = sorted.unwrap();
    assert_eq!(sorted.order.mine, [2, 1].map(|line| at(&sorted, line).id));
}

#[tokio::test]
async fn undo_means_the_same_line_after_somebody_else_changed_a_mark() {
    let it = fixture().await;
    it.repo.write("TODO.md", SAME);
    it.repo.commit("docs: list");
    let (workspace, id) = (&it.workspace, &it.id);
    let first = at(&scan(&it).await, 1);
    let ticked = workspace.tick_card(id, first, true).await.unwrap();
    // The button knows the card from the answer.
    let undo = at(&ticked, 1);
    it.repo.write("TODO.md", "- [x] [WIP] Tests\n- [x] Tests\n");
    assert_eq!(scan(&it).await.numbering, undo.seen.unwrap() + 1);
    let back = workspace.tick_card(id, undo.clone(), false).await.unwrap();
    let text = "- [ ] [WIP] Tests\n- [x] Tests\n";
    assert_eq!(it.repo.read("TODO.md"), text);

    // The next mark is one too many for the same button.
    let text = text.replace("WIP", "review");
    it.repo.write("TODO.md", &text);
    assert_eq!(scan(&it).await.numbering, back.numbering + 1);
    is_refused(workspace.tick_card(id, undo, true).await);
    assert_eq!(it.repo.read("TODO.md"), text);
}

#[tokio::test]
async fn without_a_number_nothing_is_written_into_a_file() {
    let (it, older) = two_windows().await;
    let (workspace, id) = (&it.workspace, &it.id);
    let first = &at(&older, 1).id;
    let labels = ["api".to_owned()];
    is_refused(workspace.tick_card(id, first, true).await);
    let written = workspace.write_labels(id, first, &labels, "- [ ] Tests");
    is_refused(written.await);
    let noted = workspace.add_card(id, "Print", "", Stage::Idea).unwrap();
    let noted = noted.cards.iter().find(|one| one.card.title == "Print");
    let mut wish = TaskWish {
        path: Some("TODO.md".to_owned()),
        title: None,
        stage: Stage::Idea,
        cards: vec![noted.unwrap().card.id.clone()],
        merge: Vec::new(),
        seen: None,
    };
    is_refused(workspace.write_tasks(id, &wish).await);
    assert_eq!(it.repo.read("TODO.md"), MARKED);
    // The id of a card by hand never belongs to another one.
    wish.seen = Some(older.numbering);
    workspace.write_tasks(id, &wish).await.unwrap();

    // What only the board knows can be changed as before.
    assert!(workspace.weigh_card(id, first, Some(2)).is_ok());
    assert!(workspace.label_card(id, first, &labels).is_ok());
    let nobody = ClaimWish {
        agent: Agent::Claude,
        talk: Some("a".to_owned()),
        task: None,
        claimed: false,
    };
    assert!(workspace.claim_card(id, first, &nobody).is_ok());
}

#[tokio::test]
async fn a_board_without_the_number_begins_with_none() {
    let it = fixture().await;
    it.repo.write("TODO.md", SAME);
    it.repo.commit("docs: list");
    let older = scan(&it).await;
    let file = it.home.path().join(format!("boards/{}.more.json", it.id));
    let read = || -> Value { serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap() };
    let numbering = |saved: &Value| saved["content"]["board"].get("numbering").cloned();
    // Nothing is written about it before the first step.
    assert_eq!((older.numbering, numbering(&read())), (0, None));
    assert_eq!(it.workspace.board(&it.id).unwrap().numbering, 0);

    it.repo.write("TODO.md", MARKED);
    assert_eq!(scan(&it).await.numbering, 1);
    assert_eq!(numbering(&read()).unwrap()["number"], 1);
    let ticked = it.workspace.tick_card(&it.id, at(&older, 1), true).await;
    assert!(ticked.is_ok());
    assert_eq!(it.repo.read("TODO.md"), "- [x] [WIP] Tests\n- [ ] Tests\n");
}
