//! Readings that do not know their branch: the first one after an update, and
//! those in the middle of a rebase.

use super::super::claim::Claim;
use super::super::shelf::candidates;
use super::super::{Agent, Findings, paper};
use super::*;

const NOW: &str = "2026-12-26";

fn scan(board: &mut Board, text: &str, current: Option<&str>) {
    let file = candidates(&["TODO.md".to_owned()]).remove(0);
    let findings = paper::read(&file, text, |_| NOW.to_owned());
    let branches = Branches {
        current: current.map(str::to_owned),
        all: vec!["main".to_owned(), "work".to_owned()],
    };
    board.recognise(&findings, &branches);
    board.leave(&findings, &branches);
    board.merge(Findings::of(findings, Vec::new()), None, NOW);
    board.come_back(&branches, NOW);
}

/// What only this version writes is not there.
fn as_before_the_update(board: &mut Board) {
    board.more.branch = None;
    for card in &mut board.cards {
        card.more.seen = None;
        card.more.given = None;
    }
}

fn give(card: &mut Card, name: &str) {
    card.claim(Claim {
        agent: Agent::Claude,
        talk: Some(name.to_owned()),
        task: None,
        title: String::new(),
        model: String::new(),
        at: NOW.to_owned(),
    });
}

/// Each card with the conversations it was given to.
fn given(board: &Board) -> Vec<(String, Vec<String>)> {
    let talks = |card: &Card| {
        let talks = card.more.claims.iter();
        talks.filter_map(|one| one.talk.clone()).collect()
    };
    let cards = board.cards.iter();
    cards
        .map(|card| (card.title.clone(), talks(card)))
        .collect()
}

#[test]
fn the_first_reading_after_an_update_loses_nothing() {
    let text = "- [ ] Export\n- [ ] Sort\n- [ ] Sort\n- [ ] Print\n";
    let mut board = Board::default();
    scan(&mut board, text, Some("main"));
    let ids: Vec<String> = board.cards.iter().map(|card| card.id.clone()).collect();
    for (at, card) in board.cards.iter_mut().enumerate() {
        give(card, &format!("talk {at}"));
        card.more.weight = Some(2);
        card.set_labels(&["mine".to_owned()]);
    }
    let export = &mut board.cards[0];
    export.change("My own words", "And why", Stage::Doing, NOW);
    let before = given(&board);
    as_before_the_update(&mut board);
    // Once more, as the next reading knows the branch.
    for _ in 0..2 {
        scan(&mut board, text, Some("main"));
        assert!(board.more.away.is_empty(), "nothing is on another branch");
        assert_eq!(given(&board), before);
        let now: Vec<String> = board.cards.iter().map(|card| card.id.clone()).collect();
        assert_eq!(now, ids);
        let has_all = |card: &Card| card.more.weight == Some(2) && card.labels == ["mine"];
        assert!(board.cards.iter().all(has_all));
        assert_eq!(board.cards[0].stage, Stage::Doing);
        assert_eq!(board.cards[0].note, "And why");
    }
}

#[test]
fn an_update_on_another_branch_loses_nothing_either() {
    let text = "- [ ] Export\n- [ ] Sort\n";
    let mut board = Board::default();
    scan(&mut board, text, Some("main"));
    give(&mut board.cards[0], "mine");
    board.cards[0].change("My own words", "", Stage::Doing, NOW);
    as_before_the_update(&mut board);
    // The file is not on the branch where the new version reads first.
    scan(&mut board, "", Some("work"));
    assert_eq!(board.more.away.len(), 1);
    scan(&mut board, text, Some("main"));
    let mine = given(&board)
        .into_iter()
        .find(|(title, _)| title == "My own words");
    assert_eq!(mine.unwrap().1, ["mine"]);
}

#[test]
fn a_rebase_that_was_read_in_the_middle_loses_nothing() {
    let mut board = Board::default();
    scan(&mut board, "- [ ] Tests\n- [ ] Sort\n", Some("work"));
    give(&mut board.cards[0], "mine");
    let conflict = "<<<<<<< HEAD\n- [x] Tests\n=======\n- [ ] Tests\n>>>>>>> work\n- [ ] Sort\n";
    scan(&mut board, conflict, None);
    let is_there = |board: &Board| given(board).iter().any(|(_, talks)| talks == &["mine"]);
    assert!(is_there(&board));
    // The user takes the ticked line. The next reading is on the way or after
    // the end of the rebase.
    for branches in [&[None, Some("work")][..], &[Some("work")]] {
        let mut board = board.clone();
        for branch in branches {
            scan(&mut board, "- [x] Tests\n- [ ] Sort\n", *branch);
            assert!(is_there(&board), "{branch:?}");
            assert!(board.more.away.is_empty());
        }
    }
    // Something of the user on the other line is not mixed with it.
    give(
        board
            .cards
            .iter_mut()
            .find(|card| card.was_done_box())
            .unwrap(),
        "other",
    );
    scan(&mut board, "- [x] Tests\n- [ ] Sort\n", None);
    assert!(given(&board).iter().any(|(_, talks)| talks == &["other"]));
    assert_eq!(board.more.away.len(), 1);
}
