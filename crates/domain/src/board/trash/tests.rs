use super::super::{Ask, Card, Kin, Source, Stage};
use super::*;

fn talk(id: &str, day: u8, answers: &[&str]) -> Talk {
    let ask = Ask {
        at: format!("2026-12-{day:02}"),
        text: format!("ask {id}"),
        ..Ask::default()
    };
    Talk {
        agent: Agent::Claude,
        model: String::new(),
        id: id.to_owned(),
        title: String::new(),
        requests: vec![ask],
        offers: Vec::new(),
        updated_at: format!("2026-12-{day:02}"),
        course: Course {
            answers: answers.iter().map(|&answer| answer.to_owned()).collect(),
            ..Course::default()
        },
        kin: Kin::default(),
    }
}

fn spared() -> Spared {
    Spared {
        active_since: "2026-12-20".to_owned(),
        ..Spared::default()
    }
}

fn sorted(talks: &[Talk], spared: &Spared) -> (Vec<String>, Vec<(String, Cause)>) {
    let (kept, trash) = sort_out(talks.to_vec(), spared);
    let kept = kept.into_iter().map(|talk| talk.id).collect();
    let trash = trash.into_iter().map(|item| (item.talk, item.cause));
    (kept, trash.collect())
}

#[test]
fn what_nobody_answered_goes_and_says_why() {
    let mut limit = talk("limit", 3, &[]);
    limit.course.trouble = Some(Cause::Limit);
    let mut command = talk("command", 2, &[]);
    command.requests.clear();
    command.course.command = "/model".to_owned();
    let talks = [
        limit,
        command,
        talk("silent", 1, &[]),
        talk("good", 1, &["1"]),
    ];
    let (kept, trash) = sort_out(talks.to_vec(), &spared());
    assert_eq!(kept.len(), 1);
    let short = trash.iter().map(|item| (item.opening.as_str(), item.cause));
    let short: Vec<_> = short.collect();
    assert_eq!(
        short,
        [
            ("ask limit", Cause::Limit),
            ("/model", Cause::Command),
            ("ask silent", Cause::Unanswered)
        ]
    );
}

#[test]
fn nothing_that_still_matters_goes() {
    // It was used up later, after some work.
    let mut later = talk("later", 1, &["1"]);
    later.course.trouble = Some(Cause::Limit);
    // Somebody may be waiting for the first answer.
    let running = talk("running", 21, &[]);
    let mut marked = talk("marked", 1, &[]);
    marked.title = "[WIP] Sign-in".to_owned();
    let back = talk("back", 1, &[]);
    let mut spared = spared();
    spared.put_back.insert("back".to_owned());
    spared.unanswered.insert("touched".to_owned());
    let talks = [later, running, marked, back, talk("touched", 1, &[])];
    let (kept, trash) = sorted(&talks, &spared);
    assert_eq!(kept, ["later", "running", "marked", "back", "touched"]);
    assert_eq!(trash, []);
}

#[test]
fn an_old_copy_goes_unless_it_knows_more() {
    let talks = [
        talk("old", 1, &["1", "2"]),
        talk("own way", 2, &["1", "3"]),
        talk("new", 4, &["1", "2", "4"]),
    ];
    let (kept, trash) = sorted(&talks, &spared());
    assert_eq!(kept, ["own way", "new"]);
    assert_eq!(trash, [("old".to_owned(), Cause::Copy)]);
    let (_, trash) = sort_out(talks.to_vec(), &spared());
    assert_eq!(trash[0].newer.as_deref(), Some("new"));
    // The newer one has less, because its first answers were enough.
    let talks = [talk("long", 1, &["1", "2"]), talk("short", 2, &["1"])];
    assert_eq!(sorted(&talks, &spared()).1, []);
    // Of two that are the same, the last one stays, whatever comes first.
    let same = [talk("b", 1, &["1"]), talk("a", 1, &["1"])];
    assert_eq!(sorted(&same, &spared()).0, ["b"]);
    let mut other = same.clone();
    other[1].agent = Agent::Codex;
    assert_eq!(sorted(&other, &spared()).0, ["b", "a"]);
}

#[test]
fn both_files_of_a_conversation_have_to_agree() {
    let talks = [talk("moved", 1, &[]), talk("moved", 2, &["1"])];
    assert_eq!(sorted(&talks, &spared()).0, ["moved"]);
    let talks = [talk("moved", 1, &[]), talk("moved", 2, &[])];
    assert_eq!(sorted(&talks, &spared()).1.len(), 1);
}

#[test]
fn a_card_the_user_changed_keeps_its_conversation() {
    let mut board = Board::default();
    for (id, edited) in [("a", true), ("b", false)] {
        let mut card = Card::manual(id.to_owned(), "Card", "", Stage::Doing, "2026-12-01");
        card.origin = Origin::Talk;
        card.edited = edited;
        card.sources = vec![Source {
            agent: Agent::Claude,
            talk: format!("talk {id}"),
            title: String::new(),
            at: String::new(),
            quote: String::new(),
        }];
        board.cards.push(card);
    }
    let kept: Vec<_> = board.talks_of_kept_cards().into_iter().collect();
    assert_eq!(kept, ["talk a"]);
    let ids = ["silent".to_owned(), "made up".to_owned()];
    board.more.trash = sort_out(vec![talk("silent", 1, &[])], &spared()).1;
    board.put_talks_back(&ids, true);
    assert_eq!(board.more.put_back.iter().collect::<Vec<_>>(), ["silent"]);
    board.put_talks_back(&ids, false);
    assert!(board.more.put_back.is_empty());
}
