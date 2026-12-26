use super::super::archived::AppArchive;
use super::super::find::{Context, find};
use super::super::kin::tests::talk;
use super::super::order::{Beside, Rule};
use super::super::trash::{Spared, sort_out};
use super::super::{Stage, kin::whole};
use super::*;

const NOW: &str = "2026-12-26";
/// Between the ones that are there and what is said later.
const MOVED: &str = "2026-12-25T10:25:00Z";

/// As the service does it, with what the desktop app has in its archive.
fn scan(board: &mut Board, talks: &[Talk], app: &[&str]) {
    let mut archive = AppArchive::default();
    for id in app {
        archive.add((*id).to_owned(), Vec::new(), true);
    }
    let archived = board.archived(archive);
    let spared = Spared {
        active_since: NOW.to_owned(),
        archived: archived.clone(),
        ..board.spared()
    };
    let (kept, trash) = sort_out(talks.to_vec(), &spared);
    let findings = find(&kept, &Context::default());
    board.throw_away(trash);
    board.take_out_used(&kept, |talk| archived.holds(talk));
    board.join_talks(&findings.open, &kept);
    board.know(&kept);
    board.merge(findings, Some(kept.len()), NOW);
}

fn talks() -> Vec<Talk> {
    vec![
        talk("a", "Export", "u0 m1 u4 m5"),
        talk("b", "Import", "u10 m11"),
        talk("c", "Paging", "u20 m21"),
    ]
}

fn titles(board: &Board) -> Vec<String> {
    let shown = board.shown().into_iter();
    shown.map(|shown| shown.card.title).collect()
}

fn trash(board: &Board) -> Vec<(String, Cause)> {
    let trash = board.whole_trash();
    trash.map(|item| (item.talk, item.cause)).collect()
}

fn id_of(board: &Board, title: &str) -> String {
    let mut cards = board.cards.iter();
    cards.find(|card| card.title == title).unwrap().id.clone()
}

#[test]
fn a_card_comes_back_from_the_trash_as_it_was() {
    let mut board = Board::default();
    scan(&mut board, &talks(), &[]);
    let import = id_of(&board, "Import");
    let (export, paging) = (id_of(&board, "Export"), id_of(&board, "Paging"));
    let mut cards = board.cards.iter_mut();
    let card = cards.find(|card| card.id == import).unwrap();
    card.set_labels(&["mine".to_owned()]);
    card.change("My import", "Before the fair", Stage::Planned, NOW);
    let mine = vec![export.clone(), import.clone(), paging.clone()];
    board.arrange(Rule::Mine, Some(mine.clone()));
    let before = board.shown();

    board.bin(&talks()[1], MOVED);
    assert_eq!(titles(&board), ["Export", "Paging"]);
    scan(&mut board, &talks(), &[]);
    assert_eq!(titles(&board), ["Export", "Paging"]);
    assert_eq!(trash(&board), [("b".to_owned(), Cause::Moved)]);
    // The user did it, so it is no news, and version 1.0.0 does not see it.
    assert_eq!(board.new_in_trash().count(), 0);
    assert!(board.split().1.board.trash.is_empty());

    // Another order meanwhile, made without seeing it.
    assert!(board.place(&paging, Beside::Before(&export)));
    assert_eq!(
        board.more.mine,
        [&paging, &export, &import].map(Clone::clone)
    );
    board.arrange(Rule::Mine, Some(mine));

    board.put_talks_back(&["b".to_owned()], true, NOW);
    scan(&mut board, &talks(), &[]);
    assert_eq!(trash(&board), []);
    assert_eq!(board.shown(), before);
}

#[test]
fn one_without_a_change_by_the_user_comes_back_too() {
    let mut board = Board::default();
    scan(&mut board, &talks(), &[]);
    let before = board.shown();
    board.bin(&talks()[0], MOVED);
    scan(&mut board, &talks(), &[]);
    assert_eq!(titles(&board).len(), 2);
    board.put_talks_back(&["a".to_owned()], true, NOW);
    scan(&mut board, &talks(), &[]);
    assert_eq!(board.shown(), before);
}

#[test]
fn whoever_goes_on_with_it_has_it_on_the_board_again() {
    let mut board = Board::default();
    scan(&mut board, &talks(), &[]);
    board.bin(&talks()[1], MOVED);
    let mut later = talks();
    // In another file, as Claude Code does it now and then.
    later.push(talk("b2", "Import again", "u10 m11 u30 m31"));
    scan(&mut board, &later[..3], &[]);
    assert!(board.beyond.returned.is_empty());
    scan(&mut board, &later, &[]);
    let returned: Vec<&str> = board
        .beyond
        .returned
        .iter()
        .map(|one| &one.title[..])
        .collect();
    assert_eq!(returned, ["Import again"]);
    assert!(titles(&board).contains(&"Import again".to_owned()));
    assert!(board.beyond.binned.is_empty());
    board.tell(&["b2".to_owned()]);
    assert!(board.beyond.returned.is_empty());

    // A scan that began before it was put there takes nothing out again.
    let kept = whole(talks());
    board.bin(&kept[2], MOVED);
    board.take_out_used(&kept, |_| false);
    assert_eq!(board.beyond.binned.len(), 1);
}

#[test]
fn what_is_archived_is_never_in_the_trash() {
    let mut silent = talk("silent", "", "u40");
    silent.course.trouble = Some(Cause::Limit);
    let mut all = talks();
    all.push(silent);
    let mut board = Board::default();
    scan(&mut board, &all, &[]);
    assert_eq!(trash(&board), [("silent".to_owned(), Cause::Limit)]);
    board.bin(&all[0], MOVED);
    scan(&mut board, &all, &["silent", "a"]);
    assert_eq!(trash(&board), []);
    // Its card is where it was, and nobody has to hear of it.
    assert!(titles(&board).contains(&"Export".to_owned()));
    assert!(board.beyond.returned.is_empty());
}

#[test]
fn deleted_for_good_its_card_goes_too() {
    let mut board = Board::default();
    scan(&mut board, &talks(), &[]);
    let cards = &mut board.cards;
    cards.iter_mut().for_each(|card| card.more.weight = Some(1));
    board.bin(&talks()[1], MOVED);
    scan(&mut board, &talks(), &[]);
    board.forget_binned(&["b".to_owned(), "c".to_owned()]);
    scan(&mut board, &[talks().remove(0), talks().remove(2)], &[]);
    // The other one was not in the trash.
    assert_eq!(titles(&board).len(), 2);
    assert_eq!((board.cards.len(), trash(&board)), (2, Vec::new()));

    // One that only cannot be found now is not shown, and not forgotten.
    board.bin(&talks()[2], MOVED);
    scan(&mut board, &talks()[..1], &[]);
    assert_eq!((trash(&board), titles(&board).len()), (Vec::new(), 1));
    scan(&mut board, &talks(), &[]);
    assert_eq!(trash(&board), [("c".to_owned(), Cause::Moved)]);
}

#[test]
fn an_undo_leaves_nothing_behind() {
    let mut board = Board::default();
    scan(&mut board, &talks(), &[]);
    board.bin(&talks()[1], MOVED);
    scan(&mut board, &talks(), &[]);
    board.put_talks_back(&["b".to_owned()], true, NOW);
    assert!(board.more.put_back.is_empty() && board.beyond.back.is_empty());
    // It goes on in another file, and is still one conversation.
    let mut later = talks();
    later.push(talk("b2", "Import", "u10 m11 u30 m31"));
    scan(&mut board, &later, &[]);
    assert_eq!(titles(&board).len(), 3);

    // What the rules had put there, and the user back, stays that way.
    let mut silent = talks();
    silent.push(talk("silent", "Silent", "u40"));
    scan(&mut board, &silent, &[]);
    let ids = ["silent".to_owned()];
    board.put_talks_back(&ids, true, NOW);
    scan(&mut board, &silent, &[]);
    board.bin(&silent[3], NOW);
    scan(&mut board, &silent, &[]);
    assert_eq!(trash(&board), [("silent".to_owned(), Cause::Moved)]);
    board.put_talks_back(&ids, true, NOW);
    scan(&mut board, &silent, &[]);
    assert_eq!((trash(&board), titles(&board).len()), (Vec::new(), 4));
}

/// As a model writes it, for several conversations and a line of a plan.
fn written_by_a_model(board: &mut Board, talks: &[&str]) {
    let source = |talk: &&str| Source {
        agent: Agent::Claude,
        talk: (*talk).to_owned(),
        title: String::new(),
        at: String::new(),
        quote: String::new(),
    };
    let mut card = Card::manual("model".to_owned(), "In short", "", Stage::Doing, NOW);
    card.origin = Origin::Model;
    card.sources = talks.iter().map(source).collect();
    let mut plan = Card::manual("plan".to_owned(), "Plan", "", Stage::Planned, NOW);
    for card in &mut board.cards {
        card.merged_into = Some("model".to_owned());
    }
    plan.merged_into = Some("model".to_owned());
    board.cards.extend([card, plan]);
}

#[test]
fn the_card_of_a_model_goes_with_the_last_of_its_conversations() {
    let mut board = Board::default();
    let two = talks()[..2].to_vec();
    scan(&mut board, &two, &[]);
    written_by_a_model(&mut board, &["a", "b"]);
    assert_eq!(titles(&board), ["In short"]);
    board.bin(&two[0], MOVED);
    scan(&mut board, &two, &[]);
    assert_eq!(titles(&board), ["In short"]);
    // What it stood for besides them is on the board again.
    board.bin(&two[1], MOVED);
    scan(&mut board, &two, &[]);
    assert_eq!(titles(&board), ["Plan"]);

    // One is deleted for good, and the other one comes back.
    board.forget_deleted(&["a".to_owned()], &[]);
    scan(&mut board, &two[1..], &[]);
    assert_eq!(titles(&board), ["Plan"]);
    board.put_talks_back(&["b".to_owned()], true, NOW);
    scan(&mut board, &two[1..], &[]);
    assert_eq!(titles(&board), ["In short"]);
    // And goes, too.
    board.bin(&two[1], MOVED);
    scan(&mut board, &two[1..], &[]);
    assert_eq!(titles(&board), ["Plan"]);
    board.forget_deleted(&["b".to_owned()], &[]);
    scan(&mut board, &[], &[]);
    assert_eq!(titles(&board), ["Plan"]);
    assert!(board.cards.len() == 1 && board.beyond.deleted.is_empty());
}
