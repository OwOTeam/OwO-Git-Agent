//! Two windows show the same board, and one of them is older. What the user
//! does there means the line they see, or nothing.
#![allow(clippy::unwrap_used)]

mod common;

use common::talks::{Fixture, fixture};
use owo_git_domain::board::Stage;
use owo_git_domain::board::lines::SeenLine;
use owo_git_domain::board::lookup::Shown;
use owo_git_domain::board::numbering::CardRef;
use owo_git_domain::board::order::Rule;
use owo_git_engine::Result;
use owo_git_engine::workspace::{BoardView, TaskWish};
use serde_json::Value;

const SAME: &str = "- [ ] Tests\n- [ ] Tests\n";
const MARKED: &str = "- [ ] [WIP] Tests\n- [ ] Tests\n";

async fn scan(it: &Fixture) -> BoardView {
    let board = it.workspace.scan_board(&it.id, None, None);
    board.await.unwrap()
}

/// A project with this list, and its board.
async fn list(text: &str) -> (Fixture, BoardView) {
    let it = fixture().await;
    it.repo.write("TODO.md", text);
    it.repo.commit("docs: list");
    let board = scan(&it).await;
    (it, board)
}

/// Another window reads the file after somebody changed it.
async fn becomes(it: &Fixture, text: &str) -> BoardView {
    it.repo.write("TODO.md", text);
    scan(it).await
}

fn shown(board: &BoardView, line: usize) -> &Shown {
    let mut cards = board.cards.iter();
    let card = cards.find(|one| one.card.file.as_ref().unwrap().line == Some(line));
    card.unwrap()
}

fn line(board: &BoardView, line: usize) -> SeenLine {
    shown(board, line).line.clone().unwrap()
}

/// How a window names the card of this line.
fn at(board: &BoardView, line: usize) -> CardRef {
    shown(board, line).into()
}

/// What an older window gets for something that is not certain any more.
fn is_refused<T: std::fmt::Debug>(answer: Result<T>) {
    assert_eq!(answer.unwrap_err().code, "file_changed");
}

#[tokio::test]
async fn an_older_window_ticks_the_line_it_shows_or_none() {
    // In the file as it was read, the number says which one it is.
    let (it, older) = list(SAME).await;
    let (workspace, id) = (&it.workspace, &it.id);
    let ticked = workspace.tick_line(id, &line(&older, 2), true).await;
    let ticked = ticked.unwrap();
    assert_eq!(it.repo.read("TODO.md"), "- [ ] Tests\n- [x] Tests\n");
    // "Undo" gets the line from the answer.
    let back = workspace.tick_line(id, &ticked.line, false).await;
    assert!(back.is_ok());
    assert_eq!(it.repo.read("TODO.md"), SAME);

    // The first one is `[WIP]` now, or the second one, or the first one is done
    // and the second one was begun. Whether anybody has read it since then makes
    // no difference.
    let swapped = "- [x] Tests\n- [ ] [WIP] Tests\n";
    for (before, after) in [(SAME, MARKED), (MARKED, swapped), (MARKED, SAME)] {
        for is_read in [false, true] {
            let older = becomes(&it, before).await;
            it.repo.write("TODO.md", after);
            if is_read {
                scan(&it).await;
            }
            for number in [1, 2] {
                let line = line(&older, number);
                is_refused(workspace.tick_line(id, &line, true).await);
                let labels = ["api".to_owned()];
                is_refused(workspace.plan_labels(id, &line, &labels).await);
                is_refused(workspace.write_labels(id, &line, &labels).await);
            }
            assert_eq!(it.repo.read("TODO.md"), after);
        }
    }
}

#[tokio::test]
async fn a_line_with_words_of_its_own_is_found_after_other_changes() {
    let (it, older) = list("- [ ] Tests\n- [ ] Sort\n").await;
    let (workspace, id) = (&it.workspace, &it.id);
    let newer = becomes(&it, "- [ ] New\n- [ ] Sort\n- [ ] [WIP] Tests\n").await;
    is_refused(workspace.tick_line(id, &line(&older, 1), true).await);
    let ticked = workspace.tick_line(id, &line(&older, 2), true).await;
    let ticked = ticked.unwrap();
    let text = "- [ ] New\n- [x] Sort\n- [ ] [WIP] Tests\n";
    assert_eq!(it.repo.read("TODO.md"), text);

    // Labels, and taking them back after somebody else added a line.
    let labels = ["api".to_owned()];
    let written = workspace.write_labels(id, &line(&newer, 3), &labels).await;
    let written = written.unwrap();
    assert_eq!(written.line.text, "- [ ] [WIP-api] Tests");
    let text = it.repo.read("TODO.md");
    becomes(&it, &format!("- [ ] More\n{text}")).await;
    let back = workspace.write_labels(id, &written.line, &[]).await;
    assert_eq!(back.unwrap().line.line, 4);
    // The same words once more, and nobody knows which one was ticked.
    becomes(&it, &format!("- [ ] Sort\n{text}")).await;
    is_refused(workspace.tick_line(id, &ticked.line, false).await);
}

#[tokio::test]
async fn new_lines_go_into_the_file_that_was_seen() {
    let (it, _) = list("- [ ] Sort\n").await;
    let (workspace, id) = (&it.workspace, &it.id);
    let mut wish = TaskWish {
        path: Some("TODO.md".to_owned()),
        title: Some("Print".to_owned()),
        stage: Stage::Idea,
        cards: Vec::new(),
        merge: Vec::new(),
        seen: None,
    };
    is_refused(workspace.write_tasks(id, &wish).await);
    wish.seen = Some(workspace.plan_tasks(id, &wish).await.unwrap().seen);
    it.repo.write("TODO.md", "- [ ] Sort\n- [ ] More\n");
    is_refused(workspace.write_tasks(id, &wish).await);
    assert_eq!(it.repo.read("TODO.md"), "- [ ] Sort\n- [ ] More\n");
    wish.seen = Some(workspace.plan_tasks(id, &wish).await.unwrap().seen);
    workspace.write_tasks(id, &wish).await.unwrap();
    let text = "- [ ] Sort\n- [ ] More\n- [ ] Print\n";
    assert_eq!(it.repo.read("TODO.md"), text);
}

#[tokio::test]
async fn what_stays_on_the_board_goes_to_the_same_line_too() {
    let (it, older) = list(SAME).await;
    let (workspace, id) = (&it.workspace, &it.id);
    let newer = becomes(&it, MARKED).await;
    assert_eq!((older.numbering, newer.numbering), (0, 1));
    assert_eq!(at(&older, 1).id, at(&newer, 2).id);
    workspace.weigh_card(id, at(&older, 1), Some(3)).unwrap();
    let weighed = workspace.weigh_card(id, at(&older, 2), Some(1)).unwrap();
    let weights = |board: &BoardView| [1, 2].map(|line| shown(board, line).own_weight);
    assert_eq!(weights(&weighed), [Some(3), Some(1)]);
    let ids = || -> Vec<String> { [2, 1].map(|line| at(&older, line).id).into() };
    let arrange = || workspace.arrange_board(id, Rule::Mine, Some(ids()), Some(older.numbering));
    let sorted = arrange().unwrap();
    assert_eq!(sorted.order.mine, [2, 1].map(|line| at(&sorted, line).id));

    // Nobody can follow two steps.
    let board = becomes(&it, "- [ ] [WIP-api] Tests\n- [ ] Tests\n").await;
    assert_eq!((board.numbering, weights(&board)), (2, [Some(3), Some(1)]));
    let first = || at(&older, 1);
    is_refused(workspace.label_card(id, first(), &["api".to_owned()]));
    is_refused(workspace.weigh_card(id, first(), Some(2)));
    let change = workspace.change_card(id, first(), "Mine", "", Stage::Done, false);
    is_refused(change);
    is_refused(workspace.place_card(id, first(), (Stage::Done, false), None));
    is_refused(arrange());
    assert_eq!(workspace.board(id).unwrap(), board);

    // One of them says the same as before, so what the user kept stays with it.
    // Nobody can be certain, so no older window can change it.
    let board = becomes(&it, "- [x] Tests\n- [ ] [WIP-api] Tests\n").await;
    assert_eq!((board.numbering, weights(&board)), (3, [Some(1), Some(3)]));
}

#[tokio::test]
async fn without_a_number_only_what_is_there_once_can_be_meant() {
    let (it, board) = list("- [ ] Tests\n- [ ] [api] Tests\n- [ ] Sort\n").await;
    let (workspace, id) = (&it.workspace, &it.id);
    let labels = ["mine".to_owned()];
    is_refused(workspace.weigh_card(id, &at(&board, 1).id, Some(2)));
    is_refused(workspace.label_card(id, &at(&board, 2).id, &labels));
    let sort = &at(&board, 3).id;
    assert!(workspace.weigh_card(id, sort, Some(2)).is_ok());
    assert!(workspace.label_card(id, sort, &labels).is_ok());
}

#[tokio::test]
async fn a_board_without_the_number_begins_with_none() {
    let (it, older) = list(SAME).await;
    let file = it.home.path().join(format!("boards/{}.more.json", it.id));
    let numbering = || {
        let saved: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        saved["content"]["board"].get("numbering").cloned()
    };
    // Nothing is written about it before the first step.
    assert_eq!((older.numbering, numbering()), (0, None));
    assert_eq!(becomes(&it, MARKED).await.numbering, 1);
    assert_eq!(numbering().unwrap()["number"], 1);
}
