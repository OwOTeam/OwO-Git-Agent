use super::super::claim::Claim;
use super::super::find::{Context, find};
use super::super::kin::tests::talk;
use super::super::numbering::CardRef;
use super::super::order::{Suggested, Suggestion};
use super::super::trash::{Spared, sort_out};
use super::super::{Agent, Stage};
use super::*;

const NOW: &str = "2026-12-26";

/// As the service does it.
fn scan(board: &mut Board, talks: &[Talk]) {
    board.more.numbering.is_new = false;
    let spared = Spared {
        put_back: board.more.put_back.clone(),
        changed: board.talks_of_changed_cards(),
        active_since: NOW.to_owned(),
        ..Spared::default()
    };
    let (kept, trash) = sort_out(talks.to_vec(), &spared);
    let findings = find(&kept, &Context::default());
    board.throw_away(trash);
    board.join_talks(&findings.open, &kept);
    board.know(&kept);
    board.merge(findings, Some(kept.len()), NOW);
}

fn ids(board: &Board) -> Vec<String> {
    board.cards.iter().map(|card| card.id.clone()).collect()
}

fn of<'a>(board: &'a mut Board, title: &str) -> &'a mut Card {
    let mut cards = board.cards.iter_mut();
    cards.find(|card| card.title == title).unwrap()
}

fn files() -> [Talk; 3] {
    [
        talk("a", "Export", "u0 m1 u2 m3 u4 m5"),
        talk("b", "Export, part two", "u4 m5 u7 m8"),
        talk("other", "Paging", "u1 m2"),
    ]
}

/// A board on which every file still has a card, as version 1.0.0 left it.
fn old_board() -> (Board, String, String) {
    let mut board = Board::default();
    for talk in files() {
        let findings = find(&[talk], &Context::default());
        let cards = findings.open.into_iter().map(Card::found);
        board.cards.extend(cards);
    }
    let (a, b) = (board.cards[0].id.clone(), board.cards[1].id.clone());
    (board, a, b)
}

fn claim(talk: &str, task: Option<&str>) -> Claim {
    Claim {
        agent: Agent::Claude,
        talk: Some(talk.to_owned()),
        task: task.map(str::to_owned),
        title: String::new(),
        model: String::new(),
        at: NOW.to_owned(),
    }
}

#[test]
fn what_the_user_did_to_old_cards_is_on_the_one_that_is_left() {
    let (mut board, a, b) = old_board();
    let other = board.cards[2].id.clone();
    let list =
        |labels: &[&str]| -> Vec<String> { labels.iter().map(|&one| one.to_owned()).collect() };
    let first = of(&mut board, "Export");
    first.change("Export", "For the tax office", Stage::Planned, NOW);
    first.set_labels(&list(&["money"]));
    first.claim(claim("a", Some("task")));
    let second = of(&mut board, "Export, part two");
    second.set_labels(&list(&["!api"]));
    second.more.weight = Some(2);
    second.claim(claim("b", None));
    board.cards[2].claim(claim("a", None));
    board.more.mine = vec![a.clone(), other.clone(), b.clone()];
    let one = |id: &String| Suggested {
        id: id.clone(),
        reason: String::new(),
    };
    board.more.suggested = Some(Suggestion {
        at: NOW.to_owned(),
        cards: vec![one(&b), one(&other), one(&a)],
    });

    scan(&mut board, &files());
    assert_eq!(ids(&board), [a.clone(), other.clone()]);
    let card = board.card(&a).unwrap();
    // The title follows the newest file, because nobody wrote another one.
    assert_eq!(
        (&card.title[..], &card.note[..], card.stage),
        ("Export, part two", "For the tax office", Stage::Planned)
    );
    assert_eq!(
        (&card.labels, card.weight()),
        (&list(&["!api", "money"]), 2)
    );
    let sources: Vec<&str> = card.sources.iter().map(|one| &one.talk[..]).collect();
    assert_eq!(sources, ["b"]);
    let claims: Vec<_> = card
        .more
        .claims
        .iter()
        .map(|one| (&one.talk, &one.task))
        .collect();
    assert_eq!(claims, [(&Some("b".to_owned()), &Some("task".to_owned()))]);
    // Other cards that were given to the old file lead to the new one.
    let given = &board.card(&other).unwrap().more.claims[0];
    assert_eq!(given.talk.as_deref(), Some("b"));
    assert_eq!(board.more.mine, [a.clone(), other.clone()]);
    let list = board.more.suggested.as_ref().unwrap().cards.iter();
    assert_eq!(list.map(|one| &one.id).collect::<Vec<_>>(), [&a, &other]);
    // Whoever still sees two cards means this one with both.
    for id in [&a, &b] {
        assert_eq!(board.id_now(&CardRef::new(id, Some(0))), Some(a.clone()));
    }
    assert_eq!(board.known_talk(Agent::Claude, "a").unwrap().talk, "b");

    // Again changes nothing.
    let before = board.clone();
    scan(&mut board, &files());
    let numbering = before.more.numbering.clone();
    board.more.numbering = numbering;
    assert_eq!(board, before);
}

#[test]
fn an_archived_beginning_stays_away_and_says_that_it_goes_on() {
    let (mut board, a, _) = old_board();
    let first = of(&mut board, "Export");
    first.change("Export", "", Stage::Archived, "2026-12-25T10:06:00Z");
    scan(&mut board, &files());
    let card = board.card(&a).unwrap();
    assert_eq!((card.stage, card.more.news), (Stage::Archived, true));

    // The user moved the newer one, too, and that counts more.
    let (mut board, a, _) = old_board();
    of(&mut board, "Export").change("Export", "", Stage::Archived, NOW);
    of(&mut board, "Export, part two").change("Mine", "", Stage::Doing, NOW);
    scan(&mut board, &files());
    let card = board.card(&a).unwrap();
    assert_eq!((&card.title[..], card.stage), ("Mine", Stage::Doing));
}

#[test]
fn going_on_in_a_new_file_changes_no_card() {
    let mut board = Board::default();
    let [a, b, _] = files();
    scan(&mut board, std::slice::from_ref(&a));
    let id = ids(&board).remove(0);
    of(&mut board, "Export").change("Mine", "", Stage::Planned, NOW);
    scan(&mut board, &[a, b]);
    assert_eq!(ids(&board), [id]);
    assert_eq!(
        (&board.cards[0].title[..], board.more.numbering.number),
        ("Mine", 0)
    );
}

#[test]
fn two_that_parted_and_have_the_same_name_get_a_card_each() {
    let a = talk("a", "Export", "u0 m1 u2 m3! u4 m5!");
    let b = talk("b", "Export", "u0 m1 u2 m3! u20 m21");
    // Version 1.0.0 had one for both, called after the newer one.
    let mut board = Board::default();
    scan(&mut board, std::slice::from_ref(&a));
    let id = ids(&board).remove(0);
    let mut source = board.cards[0].sources[0].clone();
    source.talk = "b".to_owned();
    board.cards[0].sources.insert(0, source);
    board.cards[0].change("Export", "Mine", Stage::Planned, NOW);

    scan(&mut board, &[a.clone(), b.clone()]);
    assert_eq!(board.cards.len(), 2);
    let of = |board: &Board, talk: &str| {
        let mut cards = board.cards.iter();
        cards
            .find(|card| card.sources[0].talk == talk)
            .cloned()
            .unwrap()
    };
    let (old, new) = (of(&board, "a"), of(&board, "b"));
    assert!(old.id == id && old.note != "Mine");
    assert_eq!((&new.note[..], new.stage), ("Mine", Stage::Planned));
    // The page still shows one card, and means the newer one with it.
    let now = board.id_now(&CardRef::new(&id, Some(0)));
    assert_eq!(now, Some(new.id.clone()));
    // Only the older one says that somebody went another way from there.
    assert_eq!(
        board.fork_of(&old).map(|fork| fork.talk).as_deref(),
        Some("b")
    );
    assert_eq!(board.fork_of(&new), None);

    // The file of the older one is gone for good.
    scan(&mut board, &[b]);
    assert_eq!(of(&board, "b").note, "Mine");
    assert_eq!(board.cards.len(), 1);
}
