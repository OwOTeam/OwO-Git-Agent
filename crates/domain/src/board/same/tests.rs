use super::super::claim::Claim;
use super::super::order::{Rule, Suggested, Suggestion};
use super::super::shelf::candidates;
use super::super::{Agent, Findings, Stage, paper};
use super::*;

const NOW: &str = "2026-12-26";

fn read(path: &str, text: &str) -> Vec<Finding> {
    let file = candidates(&[path.to_owned()]).remove(0);
    paper::read(&file, text, |_| NOW.to_owned())
}

fn scan(board: &mut Board, text: &str) {
    let findings = read("TODO.md", text);
    board.recognise(&findings);
    board.merge(Findings::of(findings, Vec::new()), None, NOW);
}

fn titled<'a>(board: &'a mut Board, title: &str) -> &'a mut Card {
    let mut cards = board.cards.iter_mut();
    cards.find(|card| card.title == title).unwrap()
}

fn advice(board: &Board, title: &str) -> Option<String> {
    let shown = board.shown();
    let mut shown = shown.into_iter();
    shown.find(|one| one.card.title == title).unwrap().advice
}

/// `Export` with everything that a user and a model can add to a card.
fn board() -> Board {
    let mut board = Board::default();
    scan(&mut board, "- [ ] Sort\n- [ ] Export\n- [ ] Print\n");
    let card = titled(&mut board, "Export");
    card.change("Export", "", Stage::Doing, NOW);
    card.set_labels(&["mine".to_owned()]);
    card.more.weight = Some(2);
    card.claim(Claim {
        agent: Agent::Claude,
        talk: Some("talk".to_owned()),
        task: None,
        title: "Exporting".to_owned(),
        model: String::new(),
        at: NOW.to_owned(),
    });
    let id = card.id.clone();
    let others = ["Print", "Sort"].map(|title| titled(&mut board, title).id.clone());
    let [print, sort] = others;
    board.arrange(Rule::Mine, Some(vec![print, id.clone(), sort]));
    board.more.suggested = Some(Suggestion {
        at: NOW.to_owned(),
        cards: vec![Suggested {
            id,
            reason: "The others need it".to_owned(),
        }],
    });
    board
}

#[test]
fn another_mark_takes_nothing_from_a_card() {
    let mut board = board();
    let before = titled(&mut board, "Export").clone();
    // The user had moved it there already, and now its line says so, too.
    let text = "- [ ] Sort\n- [ ] [WIP-api] Export\n- [ ] Print\n";
    for _ in 0..2 {
        scan(&mut board, text);
        assert_eq!(board.cards.len(), 3);
        let card = titled(&mut board, "Export").clone();
        assert_eq!(card.id, read("TODO.md", text)[1].id);
        assert_ne!(card.id, before.id);
        assert_eq!((card.stage, card.weight()), (Stage::Doing, 2));
        assert_eq!(card.labels, ["api", "mine"]);
        assert_eq!(card.more.claims, before.more.claims);
        assert_eq!(board.more.mine[1], card.id);
        assert_eq!(board.more.mine.len(), 3);
        let advice = advice(&board, "Export");
        assert_eq!(advice.as_deref(), Some("The others need it"));
    }
    // A mark for another column is news, as a tick is. All the rest stays.
    let text = text.replace("WIP-api", "review");
    scan(&mut board, &text);
    let card = titled(&mut board, "Export");
    assert_eq!((card.stage, card.weight()), (Stage::Review, 2));
    assert_eq!(card.labels, ["mine"]);
    // Back to how it was, and ticked at the same time.
    scan(&mut board, "- [ ] Sort\n- [x] Export\n- [ ] Print\n");
    let card = titled(&mut board, "Export");
    assert_eq!((&card.id, card.stage), (&before.id, Stage::Done));
    assert_eq!(card.more.claims, before.more.claims);
}

#[test]
fn a_card_that_nobody_changed_is_not_an_old_tick_when_it_is_done() {
    let mut board = Board::default();
    scan(&mut board, "- [x] a\n- [x] b\n- [ ] [WIP] Export\n");
    scan(&mut board, "- [x] a\n- [x] b\n- [x] Export\n");
    assert_eq!(board.cards.len(), 2);
    assert_eq!(titled(&mut board, "Export").stage, Stage::Done);
}

#[test]
fn a_card_with_a_title_of_the_user_is_recognised() {
    let mut board = board();
    let card = titled(&mut board, "Export");
    card.change("Mine", "and why", Stage::Doing, NOW);
    // Older boards do not know what the line said.
    card.more.given = None;
    scan(&mut board, "- [ ] Sort\n- [ ] Export\n- [ ] Print\n");
    for mark in ["[WIP]", "[WIP-api]", "[!!doing]"] {
        scan(&mut board, &format!("- [ ] {mark} Export\n"));
        let [card] = &board.cards[..] else {
            panic!("one card stays")
        };
        assert_eq!((&card.title[..], &card.note[..]), ("Mine", "and why"));
        assert!(card.is_renamed() && card.more.claims.len() == 1);
    }
    // Its words are others now, so it is another task.
    scan(&mut board, "- [ ] [WIP] Export all\n");
    assert_eq!(board.cards.len(), 1);
    let card = titled(&mut board, "Export all");
    assert_eq!((card.weight(), card.more.claims.len()), (0, 0));
}

#[test]
fn lines_with_the_same_words_keep_their_own_cards_or_get_new_ones() {
    let same = "- [ ] Test\n- [ ] Test\n";
    let marked = "- [ ] [api] Test\n- [ ] [web] Test\n";
    for (before, after, expected) in [
        // The second line has the id of the first one from now on.
        (same, "- [ ] [WIP] Test\n- [ ] Test\n", vec![1, 2]),
        (same, "- [ ] Test\n- [ ] [WIP] Test\n", vec![1, 2]),
        (same, "- [ ] [WIP] Test\n- [x] [done] Test\n", vec![1, 2]),
        (marked, "- [ ] [db] Test\n- [ ] [app] Test\n", vec![1, 2]),
        // Both have the same mark now, so the second one has another id.
        (
            "- [ ] Test\n- [ ] [WIP] Test\n",
            "- [ ] [WIP] Test\n- [ ] [WIP] Test\n",
            vec![1, 2],
        ),
        // One was taken out, and another one came at the end.
        (marked, "- [ ] [web] Test\n- [ ] [db] Test\n", vec![2, 1]),
        // Nobody knows which one is gone, or which one is new.
        (same, "- [ ] [WIP] Test\n", vec![0]),
        (
            same,
            "- [ ] Test\n- [ ] [api] Test\n- [ ] [web] Test\n",
            vec![1, 0, 0],
        ),
    ] {
        let mut board = Board::default();
        scan(&mut board, before);
        for (card, weight) in board.cards.iter_mut().zip([1, 2]) {
            card.more.weight = Some(weight);
        }
        scan(&mut board, after);
        let line = |card: &&Card| card.file.as_ref().unwrap().line;
        let mut cards: Vec<&Card> = board.cards.iter().collect();
        cards.sort_by_key(line);
        let weights: Vec<u8> = cards.iter().map(|card| card.weight()).collect();
        assert_eq!(weights, expected, "{after}");
    }
}

#[test]
fn an_old_tick_or_another_file_is_not_the_same_line() {
    let mut board = Board::default();
    let old = "- [x] [api] Export\n- [x] Sort\n";
    scan(&mut board, &format!("{old}- [ ] Export\n"));
    titled(&mut board, "Export").more.weight = Some(3);
    // Beside the old tick, the line is still the only one that is new.
    scan(&mut board, &format!("{old}- [ ] [WIP] Export\n"));
    assert_eq!(titled(&mut board, "Export").weight(), 3);
    // Taken out, it does not become the task that was done long ago.
    scan(&mut board, old);
    let [card] = &board.cards[..] else {
        panic!("only the old ticks stay")
    };
    assert_eq!((card.more.finished.len(), card.weight()), (2, 0));

    let mut board = self::board();
    let there = read("docs/TODO.md", "- [ ] [WIP] Export\n");
    board.recognise(&there);
    assert_eq!(board, self::board());
}

#[test]
fn writing_a_label_into_the_file_keeps_the_advice() {
    let mut board = board();
    let id = titled(&mut board, "Export").id.clone();
    let file = candidates(&["TODO.md".to_owned()]).remove(0);
    let labels = ["docs".to_owned()];
    let text = "- [ ] Sort\n- [ ] Export\n- [ ] Print\n";
    let change = paper::labelled(&file, text, &id, &labels).unwrap();
    board.rename(&change.moved, &id, &labels);
    scan(&mut board, &text.replace(&change.old, &change.new));
    let card = titled(&mut board, "Export");
    assert_eq!((&card.id, &card.labels[..]), (&change.card, &labels[..]));
    assert_eq!(board.more.mine[1], change.card);
    let advice = advice(&board, "Export");
    assert_eq!(advice.as_deref(), Some("The others need it"));
}

#[test]
fn old_ticks_with_the_same_words_do_not_get_in_the_way() {
    let line = |mark: &str| format!("- [{mark} Export\n");
    let old = "- [x] Export\n- [x] Sort\n";
    // Marked, the first line leaves its id to the old tick below it. Ticked, it
    // looks like that one.
    for (before, after, stage) in [
        (" ]", " ] [WIP]", Stage::Doing),
        (" ] [WIP]", "x]", Stage::Done),
        (" ] [WIP]", "x] [api]", Stage::Done),
    ] {
        for is_first in [true, false] {
            let text = |mark: &str| match is_first {
                true => format!("{}{old}", line(mark)),
                false => format!("{old}{}", line(mark)),
            };
            let mut board = Board::default();
            scan(&mut board, &text(before));
            titled(&mut board, "Export").more.weight = Some(3);
            for _ in 0..2 {
                scan(&mut board, &text(after));
                assert_eq!(board.cards.len(), 2, "{}", text(after));
                let card = titled(&mut board, "Export");
                assert_eq!((card.stage, card.weight()), (stage, 3));
                let line = if is_first { 1 } else { 3 };
                assert_eq!(card.file.as_ref().unwrap().line, Some(line));
                assert_eq!(titled(&mut board, "TODO.md").more.finished.len(), 2);
            }
        }
    }
}

#[test]
fn a_line_is_found_in_a_file_that_is_newer_than_the_board() {
    let mut board = Board::default();
    scan(&mut board, "- [ ] Test\n- [ ] Test\n- [ ] Sort\n");
    let ids: Vec<String> = board.cards.iter().map(|card| card.id.clone()).collect();
    let lines = |text: &str| {
        let findings = read("TODO.md", text);
        let line = |id: &String| board.finding_of(id, &findings)?.file.as_ref()?.line;
        ids.iter().map(line).collect::<Vec<_>>()
    };
    let all = [Some(1), Some(2), Some(3)];
    assert_eq!(lines("- [ ] Test\n- [ ] Test\n- [ ] Sort\n"), all);
    // The second line has the id of the first card now.
    assert_eq!(lines("- [ ] [WIP] Test\n- [ ] Test\n- [x] Sort\n"), all);
    // One is gone or came: nobody knows which one. The others do not matter.
    let unclear = [None, None, Some(1)];
    assert_eq!(lines("- [ ] Sort\n- [ ] Test\n"), unclear);
    let three = "- [ ] Sort\n- [ ] Test\n- [ ] Test\n- [ ] [api] Test\n";
    assert_eq!(lines(three), unclear);
}

#[test]
fn no_two_cards_have_the_same_id() {
    let mut board = Board::default();
    scan(&mut board, "- [ ] **Name**: note\n- [ ] [WIP] Name: note\n");
    let [first, second] = &mut board.cards[..] else {
        panic!("two cards")
    };
    first.more.weight = Some(3);
    first.set_labels(&["one".to_owned()]);
    second.set_labels(&["two".to_owned()]);
    let ids = vec![first.id.clone(), second.id.clone()];
    board.arrange(Rule::Mine, Some(ids));
    // Without its mark, the second line has the id that the first one had.
    let text = "- [ ] Name: note\n";
    scan(&mut board, text);
    let [card] = &board.cards[..] else {
        panic!("one card stays")
    };
    assert_eq!(card.id, read("TODO.md", text)[0].id);
    assert_eq!((card.weight(), &card.title[..]), (3, "Name: note"));
    assert_eq!(card.labels, ["two", "one"]);
    let ids: BTreeSet<&String> = board.more.mine.iter().collect();
    assert_eq!(ids.len(), board.more.mine.len());
}

#[test]
fn a_reading_that_was_stopped_between_the_two_files_loses_nothing() {
    let before = board();
    let mut after = before.clone();
    let text = "- [ ] Sort\n- [ ] [WIP-api] Export\n- [ ] Print\n";
    scan(&mut after, text);
    let (_, rest) = after.split();
    assert_eq!(rest.board.numbering.moved.len(), 1);
    // The second file is new, and the first one is still the old one.
    for (first, _) in [before.split(), after.split()] {
        let mut both = first.join(rest.clone());
        scan(&mut both, text);
        let card = titled(&mut both, "Export").clone();
        assert_eq!(card.id, titled(&mut after, "Export").id);
        assert_eq!((card.stage, card.weight()), (Stage::Doing, 2));
        assert_eq!(card.labels, ["api", "mine"]);
        assert_eq!((card.more.claims.len(), both.cards.len()), (1, 3));
        assert_eq!(both.more.mine, after.more.mine);
        // The last step stays, but only the change that made it can be cut off.
        let numbering = both.split().1.board.numbering;
        assert_eq!((numbering.number, numbering.is_new), (1, false));
    }
}

#[test]
fn a_stopped_reading_does_not_mix_up_lines_with_the_same_words() {
    let mut before = Board::default();
    scan(&mut before, "- [ ] Test\n- [ ] Test\n");
    for (card, weight) in before.cards.iter_mut().zip([1, 2]) {
        card.more.weight = Some(weight);
    }
    let mut after = before.clone();
    // The second card gets the id that the first one had.
    scan(&mut after, "- [ ] [WIP] Test\n- [ ] Test\n");
    let (_, rest) = after.split();
    for (first, _) in [before.split(), after.split()] {
        let both = first.join(rest.clone());
        let ids = |board: &Board| {
            let cards = board.cards.iter();
            cards
                .map(|card| (card.id.clone(), card.weight()))
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&both), ids(&after));
    }
}
