use super::super::What;
use super::super::goes_on::Kind;
use super::super::links::{Dispatch, How};
use super::super::presence::Open;
use super::super::record::{Closing, Ending, apart};
use super::super::scene::{Played, scene};
use super::super::tests::{act, started};
use super::*;
use crate::board::kin::{self, Mark};
use crate::board::trash::Course;

const BRIEF: &str = "Sort the list of customers by their last order, and write the tests first.";

fn at(minute: u8) -> String {
    format!("2026-12-25T10:{minute:02}:00Z")
}

fn asked(minute: u8) -> Act {
    act(&format!("u{minute}"), &at(minute), What::Asked { by: None })
}

fn done(id: &str, minute: u8, what: What) -> Act {
    let to = Some(at(minute));
    let end = End::Done;
    let begun = act(id, &at(minute), what);
    Act { to, end, ..begun }
}

fn answered(minute: u8) -> Act {
    let model = "opus".to_owned();
    done(&format!("m{minute}"), minute, What::Answered { model })
}

fn record(id: &str, acts: Vec<Act>) -> Record {
    let answers = acts.iter().filter(|act| act.id.starts_with('m'));
    let answers = answers.map(|act| act.id.clone()).collect();
    let times = acts.iter().map(|act| act.from.clone());
    let endings = acts.iter().filter(|act| act.id.starts_with('m'));
    let endings = endings.map(|act| Ending {
        at: act.from.clone(),
        how: Closing::Said { question: None },
    });
    Record {
        agent: Agent::Claude,
        id: id.to_owned(),
        title: "The same".to_owned(),
        folder: "/p".to_owned(),
        helps: None,
        open: Some(Open::Busy),
        since: None,
        answers,
        log: Arc::new(Log {
            began_at: times.clone().min().unwrap_or_default(),
            active_at: times.max().unwrap_or_default(),
            endings: endings.collect(),
            acts: acts.into_iter().map(Arc::new).collect(),
            ..Log::default()
        }),
        before: Vec::new(),
        copied_until: String::new(),
    }
}

fn helper(id: &str, talk: &str, acts: Vec<Act>) -> Record {
    Record {
        helps: Some(talk.to_owned()),
        open: None,
        ..record(id, acts)
    }
}

/// What the board reads of the same file.
fn talk(record: &Record) -> Talk {
    let marks = record.log.acts.iter().filter_map(|act| {
        let kind = match act.what {
            What::Asked { .. } => Kind::Asked,
            What::Answered { .. } => Kind::Answered {
                done: act.end == End::Done,
            },
            _ => return None,
        };
        Some(Mark {
            id: act.id.clone(),
            at: act.from.clone(),
            until: act.from.clone(),
            kind,
            changes: false,
        })
    });
    let trail = Arc::new(marks.collect());
    Talk {
        agent: record.agent,
        id: record.id.clone(),
        title: String::new(),
        model: String::new(),
        requests: Vec::new(),
        offers: Vec::new(),
        updated_at: record.log.active_at.clone(),
        course: Course {
            trail,
            ..Course::default()
        },
        kin: Default::default(),
    }
}

fn joined_up(records: Vec<Record>) -> Vec<Record> {
    let talks = records.iter().filter(|record| record.helps.is_none());
    let talks = kin::whole(talks.map(talk).collect());
    whole(records, &Files::of(&talks))
}

fn play(records: Vec<Record>) -> Vec<Played> {
    let mut played = scene(&joined_up(records), &[], 0);
    played.sort_by(|a, b| a.actor.id.cmp(&b.actor.id));
    played
}

fn ids(played: &Played) -> Vec<&str> {
    played.acts.iter().map(|act| &act.id[..]).collect()
}

/// The id, the older ids, and everything that was done.
fn told(played: &[Played]) -> Vec<(&str, Vec<&str>, Vec<&str>)> {
    let told = played.iter().map(|one| {
        let older = one.before.iter().map(String::as_str).collect();
        (&one.actor.id[..], older, ids(one))
    });
    told.collect()
}

#[test]
fn a_conversation_that_was_continued_twice_is_one() {
    // The user typed the last one to go on elsewhere. It has no answer.
    let mut a = record(
        "a",
        vec![asked(0), answered(1), asked(2), answered(3), asked(4)],
    );
    Arc::make_mut(&mut a.log).opening = BRIEF.to_owned();
    let b = record("b", vec![asked(2), answered(3), asked(5), answered(6)]);
    let c = record("c", vec![answered(6), asked(7), answered(8)]);
    let mut lead = record("lead", vec![done("c1", 0, started(None, false))]);
    let tells = done(
        "c2",
        9,
        What::Told {
            whom: Some("a".to_owned()),
        },
    );
    let log = Arc::make_mut(&mut lead.log);
    log.acts.push(Arc::new(tells));
    log.dispatches.push(Dispatch {
        id: "c1".to_owned(),
        actor: "lead".to_owned(),
        at: at(0),
        instructions: BRIEF.to_owned(),
    });

    let played = play(vec![c, a, lead, b]);
    let all = vec!["u0", "m1", "u2", "m3", "u4", "u5", "m6", "u7", "m8"];
    assert_eq!(told(&played)[0], ("c", vec!["a", "b"], all));
    assert_eq!(played.len(), 2);
    let one = &played[0];
    assert_eq!(
        (&one.actor.began_at, &one.actor.active_at),
        (&at(0), &at(8))
    );
    let rests: Vec<&str> = one.endings.iter().map(|ending| &ending.at[..]).collect();
    assert_eq!(rests, [1, 3, 6, 8].map(at));
    // It still works for the one that began it, who knows only the old id.
    let parent = one.actor.parent.as_ref().unwrap();
    assert_eq!((&parent.actor[..], parent.how), ("lead", How::Instructions));
    let whom = played[1].acts.iter().map(|act| match &act.what {
        What::Started { whom, .. } | What::Told { whom } => whom.as_deref(),
        _ => None,
    });
    assert_eq!(whom.collect::<Vec<_>>(), [Some("c"), Some("c")]);
}

#[test]
fn a_fork_stays_a_conversation_of_its_own() {
    let a = || {
        let shared = [asked(0), answered(1), asked(2), answered(3)];
        record("a", [&shared[..], &[asked(6), answered(7)]].concat())
    };
    let fork = record("f", vec![asked(2), answered(3), asked(4), answered(5)]);
    let mine = vec!["u0", "m1", "u2", "m3", "u6", "m7"];
    let played = play(vec![fork.clone(), a()]);
    assert_eq!(
        told(&played),
        [("a", vec![], mine.clone()), ("f", vec![], vec!["u4", "m5"])]
    );
    let own = &played[1];
    assert_eq!((&own.copied_until, &own.actor.began_at), (&at(3), &at(4)));
    assert_eq!(own.endings.len(), 1);
    let copied = |played: &Played| {
        let parent = played.actor.parent.clone().unwrap();
        (parent.actor, parent.how)
    };
    assert_eq!(copied(own), ("a".to_owned(), How::Copy));
    assert_eq!(played[0].actor.parent, None);

    // It went on in another record. A copy of all of it is no other case.
    let more = record("g", vec![answered(5), asked(8), answered(9)]);
    let played = play(vec![more, a(), fork]);
    assert_eq!(copied(&played[1]), ("a".to_owned(), How::Copy));
    let theirs = vec!["u4", "m5", "u8", "m9"];
    assert_eq!(
        told(&played),
        [("a", vec![], mine), ("g", vec!["f"], theirs)]
    );
    let long = record("f", vec![asked(0), answered(1), asked(8), answered(9)]);
    let short = record("a", vec![asked(0), answered(1), asked(2), answered(3)]);
    assert_eq!(
        told(&play(vec![long, short])),
        [
            ("a", vec![], vec!["u0", "m1", "u2", "m3"]),
            ("f", vec![], vec!["u8", "m9"])
        ]
    );
}

#[test]
fn a_fork_begins_with_what_is_asked_there() {
    let a = |more: &[Act]| {
        let shared = [asked(0), answered(1)];
        record("a", [&shared[..], more].concat())
    };
    // Nothing happened in it yet: it takes the place of the old one, unless
    // that one goes on.
    let copy = |more: &[Act]| record("f", [&[answered(1)][..], more].concat());
    let names = |records: Vec<Record>| -> Vec<String> {
        let played = play(records);
        played.iter().map(|one| one.actor.id.clone()).collect()
    };
    assert_eq!(names(vec![a(&[]), copy(&[])]), ["f"]);
    let goes_on = [asked(2), answered(3)];
    assert_eq!(names(vec![a(&goes_on), copy(&[])]), ["a"]);
    assert_eq!(names(vec![a(&[]), copy(&[asked(4)])]), ["f"]);
    assert_eq!(names(vec![a(&goes_on), copy(&[asked(4)])]), ["a", "f"]);
}

#[test]
fn helpers_of_the_old_record_belong_to_the_new_one() {
    let sent = |id: &str, whom: &str| done(id, 1, started(Some(whom), true));
    let a = record(
        "a",
        vec![asked(0), answered(1), sent("c1", "h1"), sent("c2", "h2")],
    );
    let b = record(
        "b",
        vec![answered(1), sent("c2", "h2"), asked(5), answered(6)],
    );
    let work = |id: &str| {
        done(
            id,
            2,
            What::Answered {
                model: String::new(),
            },
        )
    };
    // The second one was copied, and somebody wrote to the copy.
    let first = helper("a:h1", "a", vec![work("x1")]);
    let old = helper("a:h2", "a", vec![work("x2")]);
    let more = Act {
        from: at(7),
        ..work("x3")
    };
    let new = helper("b:h2", "b", vec![work("x2"), more]);
    let played = play(vec![new, a.clone(), first, b, old.clone()]);
    // Those of the same minute are in the order of their ids.
    let all = vec!["u0", "c1", "c2", "m1", "u5", "m6"];
    assert_eq!(
        told(&played),
        [
            ("a:h1", vec![], vec!["x1"]),
            ("b", vec!["a"], all),
            ("b:h2", vec!["a:h2"], vec!["x2", "x3"]),
        ]
    );
    for one in [&played[0], &played[2]] {
        let parent = one.actor.parent.as_ref().unwrap();
        assert_eq!((&parent.actor[..], parent.how), ("b", How::Helper));
    }

    // A fork has copies of them, too. They stay with the one that sent them.
    let own = a.log.acts.iter().map(|act| Act::clone(act));
    let a = record("a", own.chain([asked(8), answered(9)]).collect());
    let fork = record(
        "b",
        vec![answered(1), sent("c2", "h2"), asked(5), answered(6)],
    );
    let same = helper("b:h2", "b", vec![work("x2")]);
    let names = |records| -> Vec<String> {
        let played = play(records);
        played.iter().map(|one| one.actor.id.clone()).collect()
    };
    assert_eq!(names(vec![a, fork, same, old]), ["a", "a:h2", "b"]);
}

#[test]
fn joining_leaves_what_was_read_as_it_was() {
    let runs = act("r1", &at(1), What::ran("Test", "cargo test", true));
    let sent = done("c1", 1, started(Some("h1"), true));
    let a = record("a", vec![asked(0), runs, sent, answered(1)]);
    let b = record("b", vec![answered(1), asked(5), answered(6)]);
    let fork = record("f", vec![asked(0), answered(1), asked(8), answered(9)]);
    let helper = helper("a:h1", "a", vec![answered(2)]);
    let read = vec![fork, helper, b, a];
    let before = apart(&read);
    let first = play(read.clone());
    assert_eq!(read, before);
    // Asked again, and as if nobody shared anything.
    assert_eq!(play(read), first);
    assert_eq!(play(before), first);
}

#[test]
fn a_chain_with_a_missing_middle_is_only_joined_where_it_is_sure() {
    let a = || record("a", vec![asked(0), answered(1), asked(2), answered(3)]);
    // `b` is gone. The next one holds nothing but its messages.
    let c = record("c", vec![answered(6), asked(7), answered(8)]);
    assert_eq!(
        told(&play(vec![a(), c])),
        [
            ("a", vec![], vec!["u0", "m1", "u2", "m3"]),
            ("c", vec![], vec!["m6", "u7", "m8"])
        ]
    );
    // It was short, so there is a part of `a` as well.
    let c = record("c", vec![answered(3), asked(5), answered(6), asked(7)]);
    let all = vec!["u0", "m1", "u2", "m3", "u5", "m6", "u7"];
    assert_eq!(told(&play(vec![a(), c])), [("c", vec!["a"], all)]);
}

#[test]
fn the_new_record_knows_how_something_ended() {
    let runs = |id: &str| act(id, &at(1), What::ran("Test", "cargo test", true));
    let a = record("a", vec![asked(0), answered(1), runs("r1"), runs("r2")]);
    let ended = Act {
        to: Some(at(6)),
        end: End::Failed,
        ..runs("r2")
    };
    let b = record("b", vec![answered(1), ended, asked(5), answered(7)]);
    let played = play(vec![a, b]);
    let of = |id: &str| {
        let act = played[0].acts.iter().find(|act| act.id == id).unwrap();
        (act.end, act.to.clone())
    };
    assert_eq!(of("r2"), (End::Failed, Some(at(6))));
    // Nobody would hear of its end.
    assert_eq!(of("r1"), (End::Unclear, None));
}

#[test]
fn only_a_shared_answer_is_a_sure_sign() {
    // The same words at the same time, and an act that has no id of its own.
    let a = record("a", vec![asked(0), answered(1)]);
    let b = record("b", vec![asked(0), answered(2)]);
    assert_eq!(play(vec![a.clone(), b]).len(), 2);
    let nameless = |id: &str| {
        let model = String::new();
        record(id, vec![done(&at(1), 1, What::Answered { model })])
    };
    assert_eq!(play(vec![nameless("a"), nameless("b")]).len(), 2);
    // Codex goes on in the same file.
    let codex = |id: &str| Record {
        agent: Agent::Codex,
        id: id.to_owned(),
        ..a.clone()
    };
    assert_eq!(joined_up(vec![codex("a"), codex("b")]).len(), 2);
}

#[test]
fn a_copy_that_the_user_put_back_did_nothing_a_second_time() {
    let a = record("a", vec![asked(0), answered(1)]);
    let b = record("b", vec![asked(0), answered(1), asked(2), answered(3)]);
    let mut talks = [talk(&a), talk(&b)];
    talks[0].kin.part_of = Some("b".to_owned());
    let files = Files::of(&talks);
    let one = whole(vec![a, b], &files);
    assert_eq!(told(&scene(&one, &[], 0))[0].1, ["a"]);
    assert_eq!((one.len(), files.talk_of("a")), (1, "b"));
    // The other one is not in the list.
    let files = Files::of(&talks[..1]);
    assert_eq!(files.talk_of("a"), "a");
}
