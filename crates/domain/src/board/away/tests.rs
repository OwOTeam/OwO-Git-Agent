use super::super::shelf::candidates;
use super::super::writing::{Task, written};
use super::super::{Findings, paper};
use super::*;

const TEXT: &str = "- [ ] Export";

/// Without a text, the branch does not have the file.
fn read(text: &str) -> Vec<Finding> {
    if text.is_empty() {
        return Vec::new();
    }
    let file = candidates(&["TODO.md".to_owned()]).remove(0);
    paper::read(&file, text, |_| "2026-12-25".to_owned())
}

fn scan(board: &mut Board, text: &str, current: &str, all: &[&str]) {
    let branches = Branches {
        current: (!current.is_empty()).then(|| current.to_owned()),
        all: all.iter().map(|name| (*name).to_owned()).collect(),
    };
    let findings = read(text);
    board.recognise(&findings, &branches);
    board.leave(&findings, &branches);
    board.merge(Findings::of(findings, Vec::new()), None, "2026-12-26");
    board.come_back(&branches, "2026-12-26");
}

/// One task, written on the branch `work` and put into a column.
fn board() -> Board {
    let mut board = written_to(Stage::Doing);
    board.cards[0].more.weight = Some(2);
    board.cards[0].set_labels(&["api".to_owned()]);
    board
}

fn written_to(stage: Stage) -> Board {
    let file = candidates(&["TODO.md".to_owned()]).remove(0);
    let mut board = Board::default();
    let found = paper::read(&file, TEXT, |_| String::new());
    let finding = written(&found, &[1]).unwrap().remove(0);
    let task = Task::typed("Export", stage);
    board.settle(&task, finding, Some("work"), "2026-12-25");
    board
}

#[test]
fn a_task_comes_back_with_its_branch() {
    let mut board = board();
    let before = board.cards[0].clone();
    for current in ["main", "", "main"] {
        scan(&mut board, "", current, &["main", "work"]);
        assert_eq!((board.cards.len(), board.more.away.len()), (0, 1));
        assert_eq!(board.more.away[0].branch.as_deref(), Some("work"));
    }
    scan(&mut board, TEXT, "work", &["main", "work"]);
    assert!(board.more.away.is_empty());
    let card = &board.cards[0];
    assert_eq!((card.stage, card.weight()), (Stage::Doing, 2));
    assert_eq!((&card.labels, &card.more), (&before.labels, &before.more));
}

#[test]
fn reading_again_does_not_forget_the_branch() {
    // Nobody moved it, so every scan makes the card anew.
    let mut board = written_to(Stage::Planned);
    assert!(!board.cards[0].edited);
    scan(&mut board, TEXT, "work", &["main", "work"]);
    scan(&mut board, "", "main", &["main", "work"]);
    assert_eq!(board.more.away.len(), 1);
}

#[test]
fn the_line_counts_if_it_changed_meanwhile() {
    let mut board = board();
    scan(&mut board, "", "main", &["main", "work"]);
    scan(&mut board, "- [x] Export", "work", &["main", "work"]);
    assert_eq!(board.cards[0].stage, Stage::Done);
}

#[test]
fn a_task_is_recognised_if_its_line_got_another_mark_meanwhile() {
    let mut board = board();
    let before = board.cards[0].clone();
    scan(&mut board, "", "main", &["main", "work"]);
    assert!(!board.more.away[0].words.contains("Export"));
    // Somebody else worked on that branch.
    let text = "- [ ] [next-docs] Export";
    scan(&mut board, text, "work", &["main", "work"]);
    assert!(board.more.away.is_empty());
    let card = &board.cards[0];
    assert_eq!(card.id, read(text)[0].id);
    // The mark names the column where the line was anyway.
    assert_eq!((card.stage, card.weight()), (Stage::Doing, 2));
    assert_eq!(card.labels, ["docs", "api"]);
    assert_eq!(card.more.branch, before.more.branch);
    // Merged with yet another mark, and back again.
    for (text, current) in [("- [ ] [api] Export", "main"), (text, "work")] {
        scan(&mut board, text, current, &["main", "work"]);
        assert_eq!((board.cards.len(), board.more.away.len()), (1, 0));
        let card = &board.cards[0];
        assert_eq!((card.stage, card.weight()), (Stage::Doing, 2));
    }
}

#[test]
fn a_line_by_hand_keeps_what_the_user_did_to_it() {
    let all = ["main", "work"];
    let mut board = Board::default();
    scan(&mut board, TEXT, "main", &all);
    // Nobody misses the card of a line that nobody touched.
    scan(&mut board, "", "work", &all);
    assert_eq!((board.cards.len(), board.more.away.len()), (0, 0));

    scan(&mut board, TEXT, "main", &all);
    let card = &mut board.cards[0];
    card.change("Mine", "and why", Stage::Doing, "2026-12-26");
    card.more.weight = Some(2);
    card.set_labels(&["api".to_owned()]);
    let before = card.clone();
    for current in ["work", "", "work"] {
        scan(&mut board, "- [ ] Another", current, &all);
        assert_eq!(board.more.away[0].branch.as_deref(), Some("main"));
        assert_eq!((board.cards.len(), board.more.away.len()), (1, 1));
    }
    scan(&mut board, TEXT, "main", &all);
    let [card] = &board.cards[..] else {
        panic!("one card comes back")
    };
    assert_eq!((&card.title[..], &card.note[..]), ("Mine", "and why"));
    assert_eq!((card.stage, card.weight()), (Stage::Doing, 2));
    assert_eq!((&card.labels, &card.more), (&before.labels, &before.more));
    assert!(board.more.away.is_empty());
    // On its own branch, somebody took it out.
    scan(&mut board, "", "main", &all);
    assert_eq!((board.cards.len(), board.more.away.len()), (0, 0));
}

#[test]
fn a_done_line_does_not_join_the_old_ticks_when_it_comes_back() {
    let all = ["main", "work"];
    let text = "- [x] Export\n- [x] Sort\n- [x] Print";
    let mut board = Board::default();
    scan(&mut board, &text.replacen('x', " ", 1), "main", &all);
    let export = |board: &Board| {
        let mut cards = board.cards.iter();
        let card = cards.find(|card| card.title == "Export").unwrap();
        (card.stage, card.weight())
    };
    for card in &mut board.cards {
        card.more.weight = (card.title == "Export").then_some(2);
    }
    scan(&mut board, text, "main", &all);
    for current in ["work", "main", "main"] {
        let text = if current == "main" { text } else { "" };
        scan(&mut board, text, current, &all);
    }
    assert_eq!(export(&board), (Stage::Done, 2));
    assert_eq!((board.cards.len(), board.more.away.len()), (2, 0));
}

#[test]
fn without_a_known_branch_nothing_is_dropped() {
    let all = ["main", "work"];
    let mut board = Board::default();
    // No branch is checked out, or the board is older than this rule.
    scan(&mut board, TEXT, "", &all);
    board.cards[0].more.weight = Some(2);
    for current in ["work", "main"] {
        scan(&mut board, "", current, &all);
        assert_eq!((board.cards.len(), board.more.away.len()), (0, 1));
        assert_eq!(board.more.away[0].branch, None);
    }
    scan(&mut board, TEXT, "main", &all);
    assert_eq!((board.cards[0].weight(), board.more.away.len()), (2, 0));
}

#[test]
fn what_the_user_does_here_counts_more() {
    let mut board = board();
    scan(&mut board, "", "main", &["main", "work"]);
    // The same task is written down here, too, with something else.
    let file = candidates(&["TODO.md".to_owned()]).remove(0);
    let found = paper::read(&file, TEXT, |_| String::new());
    let finding = written(&found, &[1]).unwrap().remove(0);
    let mut card = Card::manual("own".to_owned(), "Export", "", Stage::Review, "");
    card.more.weight = Some(1);
    card.set_labels(&["mine".to_owned()]);
    let task = Task::of(&card);
    board.cards.push(card);
    let mut later = board.clone();
    board.settle(&task, finding, Some("main"), "2026-12-26");
    assert!(board.more.away.is_empty());
    scan(&mut board, TEXT, "main", &["main", "work"]);
    let known = |card: &Card| (card.stage, card.weight(), card.labels.clone());
    let own = (Stage::Review, 1, vec!["mine".to_owned()]);
    assert_eq!(known(&board.cards[0]), own);

    // What comes back only fills what is still open.
    later.cards.clear();
    let away = later.more.away.clone();
    scan(&mut later, TEXT, "main", &["main", "work"]);
    later.cards[0].more.weight = Some(1);
    later.more.away = away;
    scan(&mut later, TEXT, "main", &["main", "work"]);
    let expected = (Stage::Doing, 1, vec!["api".to_owned()]);
    assert_eq!(known(&later.cards[0]), expected);
}

#[test]
fn only_so_many_are_remembered() {
    let mut one = board();
    let card = one.cards.remove(0);
    let mut board = Board::default();
    for id in 0..MOST + 2 {
        let mut card = card.clone();
        card.id = id.to_string();
        board.cards.push(card);
    }
    let branches = Branches {
        current: Some("main".to_owned()),
        all: vec!["main".to_owned(), "work".to_owned()],
    };
    board.leave(&[], &branches);
    assert_eq!(board.more.away.len(), MOST);
    assert_eq!(board.more.away[0].id, "2");
}

#[test]
fn what_is_gone_for_good_is_forgotten() {
    // Somebody took the line out.
    let mut one = board();
    scan(&mut one, "", "work", &["main", "work"]);
    assert_eq!((one.cards.len(), one.more.away.len()), (0, 0));
    // The branch does not exist any more.
    let mut two = board();
    scan(&mut two, "", "main", &["main", "work"]);
    scan(&mut two, "", "main", &["main"]);
    assert!(two.more.away.is_empty());
    // Merged, the line is here, too.
    let mut three = board();
    scan(&mut three, TEXT, "main", &["main"]);
    assert_eq!((three.cards.len(), three.more.away.len()), (1, 0));
}
