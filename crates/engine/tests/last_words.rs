//! Nothing gets lost without a word: the last copy of a conversation, what is
//! left of a deletion, and what a later version wrote. All of it is made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::talks::{Fixture, find, fixture, ids, turn, user};
use owo_git_domain::board::trash::Cause;
use owo_git_engine::workspace::{BoardView, Lately};
use serde_json::{Value, json};

const DAY: i64 = 24 * 60;

/// Who is in the trash, why, beside which newer one, and whether that is gone.
fn trash(board: &BoardView) -> Vec<(&str, Cause, Option<&str>, bool)> {
    let trash = board.trash.iter();
    trash
        .map(|item| {
            let newer = item.newer.as_deref();
            (&item.talk[..], item.cause, newer, item.alone)
        })
        .collect()
}

fn on_board(board: &BoardView) -> Vec<&str> {
    let cards = board.cards.iter().map(|shown| &shown.card);
    let mut talks: Vec<&str> = cards.map(|card| &card.sources[0].talk[..]).collect();
    talks.sort_unstable();
    talks
}

fn file(it: &Fixture, talk: &str) -> std::path::PathBuf {
    let place = it.home.path().join("agents").join(it.place());
    place.join(format!("{talk}.jsonl"))
}

#[tokio::test]
async fn an_old_copy_stays_in_the_trash_when_the_newer_one_is_deleted() {
    let it = fixture().await;
    let start = turn(400, "Import the customers");
    let old = it.resting("old", "Import", std::slice::from_ref(&start));
    let both = [start, turn(300, "Now the suppliers")];
    let new = it.resting("new", "Import", &both);
    let board = it.scan().await;
    let copy = ("old", Cause::Copy, Some("new"), false);
    assert_eq!(trash(&board), [copy]);
    let board = it.bin(&["new"]).await.unwrap();
    assert_eq!(trash(&board)[1], copy);

    let done = it.delete(&it.plan("new").await).await;
    assert_eq!(done[0].refused, None);
    assert!(old.exists() && !new.exists());
    // It is neither deleted along, nor back without a word.
    let alone = ("old", Cause::Copy, None, true);
    let board = it.scan().await;
    assert_eq!((trash(&board), on_board(&board).len()), (vec![alone], 0));
    assert!(it.work().await.actors.is_empty());

    let board = it.put_back("old").await;
    assert_eq!((trash(&board).len(), on_board(&board)), (0, vec!["old"]));
    let talks = ids(&["old"]);
    let again = it.workspace.put_talks_back(&it.id, &talks, false);
    assert_eq!(trash(&again.await.unwrap()), [alone]);
}

#[tokio::test]
async fn a_conversation_is_in_the_list_with_all_of_its_files_or_not_at_all() {
    let it = fixture().await;
    let turns = [
        turn(10 * DAY, "Import the customers"),
        turn(8 * DAY, "Now the suppliers"),
        turn(8 * DAY - 60, "And the invoices"),
        turn(DAY, "Then the receipts"),
    ];
    it.resting("one", "Import", &turns[..1]);
    it.resting("two", "Import", &turns[..2]);
    it.resting("three", "Import", &turns[1..3]);
    it.resting("four", "Import", &turns[2..]);
    let past = [
        turn(20 * DAY, "Export the invoices"),
        turn(15 * DAY, "As a table"),
        turn(12 * DAY, "And as a page"),
    ];
    it.resting("past-one", "Export", &past[..2]);
    it.resting("past-two", "Export", &past[1..]);

    // The first one is a copy, and stands for the same conversation.
    let work = it.work().await;
    let whole = find(&work, "four");
    assert_eq!(whole.before, ["one", "two", "three"]);
    assert_eq!(whole.actor.began_at, find_time(&turns[0]));
    // One conversation is older, and not two files.
    assert_eq!((work.actors.len(), work.older), (1, 1));
    let page = it.of("four").await;
    assert_eq!((&page.goal[..], page.total), ("Import the customers", 8));
    assert_eq!(it.of("two").await, page);

    // The desks say the same.
    let since = find_time(&turns[1]);
    let desks = it.workspace.desks(&it.id, &since).await.unwrap().desks;
    assert_eq!((desks.len(), desks[0].before.len()), (1, 3));

    // One that is older than a week can be opened, also from the archive.
    let old = it.of("past-two").await;
    assert_eq!((&old.goal[..], old.total), ("Export the invoices", 6));
    let talks = ids(&["past-one"]);
    let list = it.workspace.archive_talks(&it.id, &talks, true);
    assert_eq!(list.await.unwrap().len(), 1);
    let page = it.of("past-one").await;
    assert!(page.actor.archived);
    assert_eq!((page.total, &page.actor.before), (6, &ids(&["past-one"])));
    let work = it.workspace.work(&it.id, Lately::All).await.unwrap();
    assert_eq!((work.actors.len(), work.archived), (1, 1));
}

fn find_time(turn: &[Value]) -> String {
    turn[0]["timestamp"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn a_window_can_be_a_moment_behind() {
    let it = fixture().await;
    let start = turn(400, "Import the customers");
    let asked = vec![user(390, json!("From a table?"))];
    it.resting("old", "Import", &[start.clone(), asked]);
    it.scan().await;
    it.resting("new", "Import", &[start, turn(300, "From a web page")]);
    // The rules had put it there meanwhile, so all is as it was wanted.
    let board = it.bin(&["old"]).await.unwrap();
    let resent = ("old", Cause::Resent, Some("new"), false);
    assert_eq!(trash(&board), [resent]);
    let talks = ids(&["old"]);
    let refused = it.workspace.archive_talks(&it.id, &talks, true).await;
    assert_eq!(refused.unwrap_err().code, "talk_in_trash");
    // Nothing was done in there that is not in the new one, too.
    let work = it.work().await;
    assert_eq!((work.actors.len(), work.trashed), (1, 1));
    assert_eq!(work.actors[0].before, ["old"]);
}

#[tokio::test]
async fn what_is_left_of_an_interrupted_deletion_is_there_again() {
    let it = fixture().await;
    let parts = [
        turn(400, "Import the customers"),
        turn(390, "Now the suppliers"),
        turn(380, "And the invoices"),
    ];
    it.resting("one", "Import", &parts[..2]);
    it.resting("two", "Import", &parts[1..]);
    it.scan().await;
    it.bin(&["two"]).await.unwrap();
    let (one, two) = (file(&it, "one"), file(&it, "two"));
    // The program was stopped before it deleted the second one.
    std::fs::remove_file(&one).unwrap();
    let left = two.with_file_name("two.jsonl.deleted");
    std::fs::rename(&two, &left).unwrap();
    let board = it.scan().await;
    assert!(two.exists() && !left.exists());
    assert_eq!(trash(&board), [("two", Cause::Moved, None, false)]);
    assert_eq!(board.trash[0].files.len(), 1);
}

#[tokio::test]
async fn what_a_later_version_wrote_keeps_nobody_from_the_board() {
    let it = fixture().await;
    let start = turn(400, "Import the customers");
    let early = [start.clone(), turn(390, "From a table")];
    it.resting("early", "Import", &early);
    it.resting("late", "Import, again", &[start, turn(300, "As a page")]);
    it.resting("other", "Export", &[turn(200, "Export the invoices")]);
    it.scan().await;
    let before = it.bin(&["other"]).await.unwrap();

    let third = it.home.path().join(format!("boards/{}.beyond.json", it.id));
    let read = || -> Value {
        let text = std::fs::read_to_string(&third).unwrap();
        serde_json::from_str(&text).unwrap()
    };
    let mut saved = read();
    let content = &mut saved["content"];
    content["new"] = json!([1, 2]);
    content["forks"]["early"]["new"] = json!("later");
    content["forks"]["x"] = json!({ "agent": "other", "talk": "y", "title": "", "at": "" });
    content["binned"][0]["new"] = json!({ "later": true });
    let mut unknown = content["binned"][0].clone();
    unknown["agent"] = json!("other");
    unknown["talk"] = json!("theirs");
    let binned = content["binned"].as_array_mut().unwrap();
    binned.insert(0, unknown);
    let back = json!([{ "agent": "claude", "talk": "late", "title": "L", "at": "", "new": 1 },
        { "agent": "other", "talk": "theirs" }]);
    content["returned"] = back;
    std::fs::write(&third, saved.to_string()).unwrap();

    // Only what cannot be understood at all is left out.
    let board = it.workspace.board(&it.id).unwrap();
    assert_eq!((&board.cards, &board.trash), (&before.cards, &before.trash));
    let fork = board.cards.iter().filter_map(|shown| shown.fork.as_ref());
    assert_eq!(
        fork.map(|fork| &fork.talk[..]).collect::<Vec<_>>(),
        ["late"]
    );
    let returned: Vec<&str> = board.returned.iter().map(|one| &one.talk[..]).collect();
    assert_eq!(returned, ["late"]);
    assert_eq!(trash(&it.scan().await).len(), 1);
}
