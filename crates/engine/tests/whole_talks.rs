//! The files of one conversation: one card, one text from the first word to the
//! last, and all of them deleted or none. All of them are made up.
#![allow(clippy::unwrap_used)]

mod common;
#[path = "whole_talks/version_1_0_0.rs"]
mod version_1_0_0;

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use common::talks::{Fixture, answer, fixture, user};
use owo_git_domain::board::Stage;
use owo_git_domain::board::lookup::Shown;
use owo_git_domain::board::trash::Cause;
use owo_git_domain::board::{Agent, Origin};
use owo_git_engine::talks::{Refusal, Removal};
use owo_git_engine::workspace::{BoardView, SeenTalk};
use serde_json::{Value, json};
use version_1_0_0 as old;

/// A request and its answer a minute later. Clone it for a copy in another file.
fn turn(at: i64, text: &str) -> Vec<Value> {
    let mut said = answer(at - 1, &format!("a{at}"), "", Value::Null);
    said["message"]["content"][0]["text"] = json!(format!("{text}: ready."));
    vec![user(at, json!(text)), said]
}

/// What Claude Code puts in front when it goes on with less to remember.
fn summary(at: i64) -> Vec<Value> {
    let mut event = user(at, json!("It was about a list of customers."));
    event["isCompactSummary"] = json!(true);
    vec![event]
}

impl Fixture {
    async fn scan(&self) -> BoardView {
        let board = self.workspace.scan_board(&self.id, None, None);
        board.await.unwrap()
    }

    /// What is said in a conversation, and where another file begins.
    async fn words(&self, talk: &str) -> Vec<(String, bool)> {
        let page = self
            .workspace
            .read_talk(&self.id, Agent::Claude, talk, None, 100);
        let said = page.await.unwrap().messages.into_iter();
        said.map(|said| (said.text, said.new_file)).collect()
    }

    /// One that nobody touched for a day.
    fn resting(&self, talk: &str, title: &str, parts: &[Vec<Value>]) -> PathBuf {
        self.claude(talk, title, &parts.concat());
        let place = self.home.path().join("agents").join(self.place());
        let file = place.join(format!("{talk}.jsonl"));
        touch(&file, 86_400);
        file
    }

    async fn plan(&self, talk: &str) -> Vec<Removal> {
        let talks = [talk.to_owned()];
        let plan = self.workspace.plan_removal(&self.id, &talks);
        plan.await.unwrap()
    }

    /// Agrees to what `plan` said.
    async fn delete(&self, plan: &[Removal]) -> Vec<Removal> {
        let seen = plan.iter().map(|removal| SeenTalk {
            talk: removal.talk.clone(),
            bytes: removal.bytes,
        });
        let seen: Vec<SeenTalk> = seen.collect();
        let done = self.workspace.remove_talks(&self.id, &seen);
        done.await.unwrap().talks
    }
}

fn touch(file: &Path, seconds_ago: u64) {
    let at = SystemTime::now() - Duration::from_secs(seconds_ago);
    let file = std::fs::File::options().write(true).open(file).unwrap();
    file.set_modified(at).unwrap();
}

/// The cards of conversations by title, with the conversation they lead to.
fn cards(board: &BoardView) -> Vec<(&str, &str)> {
    let own = |shown: &&Shown| shown.card.origin == Origin::Talk;
    let cards = board.cards.iter().filter(own).map(|shown| &shown.card);
    let mut cards: Vec<_> = cards
        .map(|card| (&card.title[..], &card.sources[0].talk[..]))
        .collect();
    cards.sort_unstable();
    cards
}

fn card<'a>(board: &'a BoardView, talk: &str) -> &'a Shown {
    let mut cards = board.cards.iter();
    cards
        .find(|shown| shown.card.origin == Origin::Talk && shown.card.sources[0].talk == talk)
        .unwrap()
}

fn trash(board: &BoardView) -> Vec<(&str, Cause, Option<&str>)> {
    let trash = board.trash.iter();
    let mut trash: Vec<_> = trash
        .map(|item| (&item.talk[..], item.cause, item.newer.as_deref()))
        .collect();
    trash.sort_unstable_by_key(|(talk, _, _)| *talk);
    trash
}

#[tokio::test]
async fn however_often_it_goes_on_it_is_one_card_and_one_text() {
    let it = fixture().await;
    let turns = [
        turn(400, "Import the customers"),
        turn(390, "Now the suppliers"),
        turn(380, "And the invoices"),
        turn(370, "Then the receipts"),
        turn(360, "Print all of them"),
    ];
    // Summed up in the same file, which has nothing to do with another one.
    let alone = [
        turn(350, "Sign-in"),
        summary(345),
        turn(340, "With a password"),
    ];
    it.resting("alone", "Sign-in", &alone);
    it.resting("first", "Import", &turns[..2]);
    let board = it.scan().await;
    assert_eq!(cards(&board), [("Import", "first"), ("Sign-in", "alone")]);
    let id = card(&board, "first").card.id.clone();
    let labels = ["mine".to_owned()];
    it.workspace.label_card(&it.id, &id, &labels).unwrap();

    // Once.
    let second = [summary(385), turns[1].clone(), turns[2].clone()];
    it.resting("second", "Import", &second);
    let board = it.scan().await;
    assert_eq!(cards(&board), [("Import", "second"), ("Sign-in", "alone")]);
    assert_eq!((board.talks, board.trash.len()), (2, 0));

    // Three times, and with another name in the end.
    let third = [summary(375), turns[2].clone(), turns[3].clone()];
    it.resting("third", "Import", &third);
    let fourth = [summary(365), turns[3].clone(), turns[4].clone()];
    it.resting("fourth", "[review] Import and print", &fourth);
    let board = it.scan().await;
    assert_eq!(
        cards(&board),
        [("Import and print", "fourth"), ("Sign-in", "alone")]
    );
    assert_eq!((board.talks, board.trash.len()), (2, 0));
    let shown = card(&board, "fourth");
    assert_eq!((&shown.card.id, shown.card.stage), (&id, Stage::Review));
    assert_eq!(shown.card.labels, ["mine"]);
    assert_eq!(shown.fork, None);

    // Any of its files leads to all of it, and what was copied is there once.
    let words = it.words("fourth").await;
    let begins: Vec<&str> = words
        .iter()
        .filter(|(_, new_file)| *new_file)
        .map(|(text, _)| &text[..])
        .collect();
    assert_eq!(words.len(), 10);
    assert_eq!(words[0].0, "Import the customers");
    assert_eq!(
        begins,
        ["And the invoices", "Then the receipts", "Print all of them"]
    );
    assert_eq!(it.words("first").await, words);
    assert!(it.words("alone").await.iter().all(|(_, new)| !new));
    // Words of the first file and of the last one.
    let wanted = ["customers".to_owned(), "print".to_owned()];
    let found = it.workspace.mentions(&it.id, &wanted).await.unwrap();
    let found: Vec<&str> = found.iter().map(|hit| &hit.card[..]).collect();
    assert_eq!(found, [&id[..]]);
}

#[tokio::test]
async fn what_the_user_did_to_the_cards_of_an_old_board_ends_up_on_one() {
    let it = fixture().await;
    let (start, on) = (
        turn(400, "Import the customers"),
        turn(300, "Only the new ones"),
    );
    it.resting("first", "Import", std::slice::from_ref(&start));
    // Each file for itself, as version 1.0.0 took them.
    it.resting("second", "New ones", std::slice::from_ref(&on));
    let board = it.scan().await;
    let (first, second) = (card(&board, "first"), card(&board, "second"));
    let (id, workspace) = (&it.id, &it.workspace);
    let label = |card: &Shown, label: &str| {
        let labels = [label.to_owned()];
        workspace.label_card(id, card, &labels).unwrap();
    };
    label(first, "mine");
    label(second, "api");
    workspace.weigh_card(id, first, Some(2)).unwrap();
    let words = ("In my words", "Before the fair");
    workspace
        .change_card(id, first, words.0, words.1, Stage::Done, false)
        .unwrap();
    workspace
        .change_card(
            id,
            second,
            "New ones",
            &second.card.note,
            Stage::Planned,
            false,
        )
        .unwrap();

    it.resting("second", "New ones", &[start, on]);
    let board = it.scan().await;
    assert_eq!(cards(&board), [("In my words", "second")]);
    let whole = card(&board, "second");
    assert_eq!(whole.card.id, first.card.id);
    assert_eq!((&whole.card.note[..], whole.own_weight), (words.1, Some(2)));
    assert_eq!(whole.card.stage, Stage::Planned);
    let mut labels = whole.card.labels.clone();
    labels.sort();
    assert_eq!(labels, ["api", "mine"]);

    // A window that still shows both of them can go on with either.
    for (shown, name) in [(first, "one"), (second, "two")] {
        label(shown, name);
        let board = workspace.board(id).unwrap();
        assert_eq!(card(&board, "second").card.labels, [name]);
    }
    assert_eq!(cards(&it.scan().await).len(), 1);
}

#[tokio::test]
async fn an_old_one_that_was_only_talk_makes_way_for_the_new_one() {
    let it = fixture().await;
    let start = turn(400, "Import the customers");
    let before = [start.clone(), turn(390, "From a table?")];
    let file = it.resting("before", "Import", &before);
    let after = [start.clone(), turn(300, "From a web page")];
    it.resting("after", "Import", &after);
    let board = it.scan().await;
    assert_eq!(cards(&board), [("Import", "after")]);
    let resent = [("before", Cause::Resent, Some("after"))];
    assert_eq!(trash(&board), resent);
    // Both can be read, each for itself.
    assert_eq!(it.words("before").await[2].0, "From a table?");
    assert_eq!(it.words("after").await[2].0, "From a web page");

    // It is news until the user has heard of it, and only then.
    let bytes = std::fs::metadata(&file).unwrap().len();
    assert_eq!(board.trash_news.talks, ["before"]);
    assert_eq!(board.trash_news.bytes, bytes);
    assert_eq!(board.trash[0].files.len(), 1);
    assert_eq!(it.scan().await.trash_news.talks, ["before"]);
    let told = it.workspace.tell_trash(&it.id, &board.trash_news.talks);
    assert!(told.unwrap().trash_news.talks.is_empty());
    it.resting("asked", "", &[vec![user(200, json!("Hello?"))]]);
    assert_eq!(it.scan().await.trash_news.talks, ["asked"]);

    // Version 1.0.0 opens the board, with the word that it knows.
    let second = it.home.path().join(format!("boards/{}.more.json", it.id));
    let text = std::fs::read_to_string(&second).unwrap();
    let saved: old::File = serde_json::from_str(&text).unwrap();
    assert_eq!(saved.schema_version, 1);
    let known = saved.content.board.trash.iter();
    let known: Vec<_> = known.map(|item| (&item.talk[..], item.cause)).collect();
    assert!(known.contains(&("before", old::Cause::Copy)));
    // What it leaves behind is no news, and nothing gets lost without the
    // third file.
    std::fs::remove_file(second.with_file_name(format!("{}.beyond.json", it.id))).unwrap();
    let board = it.scan().await;
    assert!(board.trash_news.talks.is_empty());
    assert!(trash(&board).contains(&resent[0]));

    // On the board again, both cards stay apart.
    let talks = ["before".to_owned()];
    let back = it.workspace.put_talks_back(&it.id, &talks, true);
    let board = back.await.unwrap();
    assert_eq!(cards(&board), [("Import", "after"), ("Import", "before")]);
}

#[tokio::test]
async fn an_old_one_that_was_used_later_or_changed_a_file_stays() {
    let it = fixture().await;
    let start = turn(400, "Import the customers");
    // Only words, but both were used at the same time, under the same name.
    let late = [
        start.clone(),
        turn(390, "From a table"),
        turn(200, "Go on with it"),
    ];
    it.resting("late", "Import", &late);
    it.resting("other", "Import", &[start, turn(300, "From a web page")]);
    // It was over in time, but it changed something.
    let start = turn(380, "Export the invoices");
    let mut edited = turn(370, "As a table");
    let input = json!({ "file_path": it.file("a.rs") });
    edited.insert(1, answer(370, "e", "Edit", input));
    it.resting("wrote", "Export", &[start.clone(), edited]);
    it.resting("again", "Export again", &[start, turn(290, "As a page")]);

    let board = it.scan().await;
    let expected = [
        ("Export", "wrote"),
        ("Export again", "again"),
        ("Import", "late"),
        ("Import", "other"),
    ];
    assert_eq!(cards(&board), expected);
    assert_eq!((trash(&board), board.trash_news.bytes), (vec![], 0));
    // The older one leads to the other, and not the other way round.
    let fork = |talk: &str| {
        let fork = card(&board, talk).fork.as_ref();
        fork.map(|source| (source.talk.clone(), source.title.clone()))
    };
    let to = |talk: &str, title: &str| Some((talk.to_owned(), title.to_owned()));
    assert_eq!(fork("late"), to("other", "Import"));
    assert_eq!(fork("wrote"), to("again", "Export again"));
    assert_eq!((fork("other"), fork("again")), (None, None));
    // And both cards are still there after the next look.
    assert_eq!(cards(&it.scan().await), expected);
}

#[tokio::test]
async fn all_files_of_a_conversation_are_deleted_or_none() {
    let it = fixture().await;
    let turns = [
        turn(400, "Import the customers"),
        turn(390, "Now the suppliers"),
        turn(380, "And the invoices"),
        turn(370, "From a table?"),
    ];
    let one = it.resting("part-one", "Import", &turns[..2]);
    let two = it.resting("part-two", "Import", &turns[1..]);
    let after = [turns[2].clone(), turn(300, "From a web page")];
    let new = it.resting("sent-again", "Import", &after);
    let board = it.scan().await;
    let resent = [("part-two", Cause::Resent, Some("sent-again"))];
    assert_eq!(trash(&board), resent);
    let size = |file: &Path| std::fs::metadata(file).unwrap().len();
    let files = board.trash[0].files.iter();
    let files: Vec<_> = files.map(|file| (&file.talk[..], file.bytes)).collect();
    assert_eq!(files, [("part-one", size(&one)), ("part-two", size(&two))]);
    assert_eq!(board.trash[0].bytes, size(&one) + size(&two));

    // Because of one of them, both stay: it is open, or was written just now.
    let plan = it.plan("part-two").await;
    assert_eq!((plan[0].pieces, plan[0].refused), (2, None));
    it.open("part-one", "idle");
    let refused = it.plan("part-two").await;
    assert_eq!(refused[0].refused, Some(Refusal::Running));
    assert_eq!(it.delete(&plan).await[0].refused, Some(Refusal::Running));
    let opened = it.home.path().join("agents/claude/sessions/part-one.json");
    std::fs::remove_file(opened).unwrap();
    touch(&one, 60);
    assert_eq!(it.delete(&plan).await[0].refused, Some(Refusal::Running));
    assert!(one.exists() && two.exists());

    touch(&one, 86_400);
    it.scan().await;
    let plan = it.plan("part-two").await;
    let done = it.delete(&plan).await;
    assert_eq!((done[0].refused, done[0].pieces), (None, 2));
    assert!(!one.exists() && !two.exists() && new.exists());
    let left = std::fs::read_dir(new.parent().unwrap()).unwrap();
    assert_eq!(left.count(), 1);
    assert_eq!(trash(&it.scan().await), []);
}
