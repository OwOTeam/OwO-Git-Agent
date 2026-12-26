use std::collections::BTreeSet;

use super::super::find::{Context, find};
use super::super::trash::{Cause, Course, Spared, Trashed, sort_out};
use super::super::{Finding, Origin};
use super::*;

/// `u4` is a request in minute 4, `m5` its answer, `m5!` one that changed a file,
/// and `e5` an error in place of an answer. The same word in two files is a copy.
pub(in crate::board) fn talk(id: &str, title: &str, steps: &str) -> Talk {
    let at = |step: &str| format!("2026-12-25T10:{:0>2}:00Z", step[1..].trim_end_matches('!'));
    let mut requests: Vec<Ask> = Vec::new();
    let mut trail = Vec::new();
    for step in steps.split_whitespace() {
        let is_answer = !step.starts_with('u');
        let id = step.trim_end_matches('!').to_owned();
        if !is_answer {
            requests.push(Ask {
                at: at(step),
                text: format!("Ask for {id}"),
                ..Ask::default()
            });
        } else if let Some(last) = requests.last_mut() {
            last.reply = match step.starts_with('m') {
                true => format!("Answer {id}"),
                false => String::new(),
            };
        }
        trail.push(Mark {
            id,
            at: at(step),
            until: at(step),
            kind: if is_answer {
                Kind::Answered {
                    done: step.starts_with('m'),
                }
            } else {
                Kind::Asked
            },
            changes: step.ends_with('!'),
        });
    }
    let done = Kind::Answered { done: true };
    let answers = trail.iter().filter(|mark| mark.kind == done);
    Talk {
        agent: Agent::Claude,
        id: id.to_owned(),
        title: title.to_owned(),
        model: String::new(),
        requests,
        offers: Vec::new(),
        updated_at: steps.split_whitespace().last().map(at).unwrap(),
        course: Course {
            answers: answers.map(|mark| mark.id.clone()).collect(),
            trail: Arc::new(trail),
            ..Course::default()
        },
        kin: Kin::default(),
    }
}

/// Its files, and the minutes in which something was asked.
fn told(talks: &[Talk]) -> Vec<(Vec<&str>, Vec<&str>)> {
    let told = talks.iter().map(|talk| {
        let files = talk.files().map(String::as_str).collect();
        let asked = talk.requests.iter().map(|ask| &ask.at[14..16]);
        (files, asked.collect())
    });
    told.collect()
}

fn sorted(talks: &[Talk], spared: &Spared) -> (Vec<Talk>, Vec<Trashed>) {
    let active_since = "2026-12-26".to_owned();
    let spared = Spared {
        active_since,
        ..spared.clone()
    };
    sort_out(talks.to_vec(), &spared)
}

fn causes(trash: &[Trashed]) -> Vec<(&str, Cause, Option<&str>)> {
    let causes = trash.iter();
    causes
        .map(|item| (&item.talk[..], item.cause, item.newer.as_deref()))
        .collect()
}

fn cards(talks: &[Talk]) -> Vec<Finding> {
    let context = Context::default();
    let mut open = find(talks, &context).open;
    open.retain(|finding| finding.origin == Origin::Talk);
    open
}

const OLD: &str = "u0 m1 u2 m3! u4 m5";

#[test]
fn a_conversation_with_several_files_is_one() {
    // Summed up in the same file, there is nothing to put together.
    let one = talk("a", "Export", OLD);
    assert_eq!(whole(vec![one.clone()]), std::slice::from_ref(&one));

    // The last wish in the old file got no answer there.
    let a = talk("a", "Export", "u0 m1 u2 m3! u4 m5 u6");
    let b = talk("b", "Export", "u4 m5 u7 m8");
    let c = talk("c", "Export", "m8 u9 m10");
    let d = talk("d", "Export, again", "m8 u9 m10 u11 m12");
    let once = whole(vec![b.clone(), a.clone()]);
    let asked = vec!["00", "02", "04", "06", "07"];
    assert_eq!(told(&once), [(vec!["a", "b"], asked)]);
    let all = whole(vec![d.clone(), b.clone(), a.clone()]);
    let asked = vec!["00", "02", "04", "06", "07", "09", "11"];
    assert_eq!(told(&all), [(vec!["a", "b", "d"], asked)]);
    assert_eq!(all[0].title, "Export, again");
    assert_eq!(all[0].requests[4].reply, "Answer m8");
    assert_eq!(all[0].kin.fork, None);

    // Three times, and `c` is completely in `d`.
    let (kept, trash) = sorted(&[d, c, b, a], &Spared::default());
    assert_eq!(told(&kept)[0].0, ["a", "b", "d"]);
    assert_eq!(causes(&trash), [("c", Cause::Copy, Some("d"))]);
    // The card stays the one of the first file.
    assert_eq!(cards(&kept)[0].id, cards(&[one])[0].id);
    assert_eq!(cards(&kept)[0].title, "Export, again");
    assert_eq!(cards(&kept)[0].sources.len(), 1);
}

#[test]
fn a_summary_is_no_request_in_the_middle() {
    let a = talk("a", "", OLD);
    let mut b = talk("b", "", "u4 m5 u7 m8");
    let summary = |at: &str, reply: &str| Ask {
        at: at.to_owned(),
        text: "This goes on from before".to_owned(),
        summary: true,
        reply: reply.to_owned(),
        ..Ask::default()
    };
    b.requests.insert(0, summary("2026-12-25T10:06:00Z", ""));
    let both = whole(vec![a.clone(), b]);
    assert_eq!(told(&both)[0].1, ["00", "02", "04", "07"]);
    assert_eq!(both[0].requests[2].reply, "Answer m5");

    // The agent worked on by itself.
    let mut b = talk("b", "", "m5 m7");
    let more = "Now it is written";
    b.requests = vec![summary("2026-12-25T10:06:00Z", more)];
    let both = whole(vec![a, b]);
    assert_eq!(told(&both)[0].1, ["00", "02", "04"]);
    assert_eq!(both[0].requests[2].reply, more);
}

#[test]
fn a_message_that_was_sent_again_takes_the_place_of_the_old_one() {
    // Nobody answered it before the user said it in other words.
    let a = talk("a", "Export", "u0 m1 u2 m3! u4");
    let b = talk("b", "Export", "u0 m1 u2 m3! u20 m21");
    let (kept, trash) = sorted(&[a.clone(), b.clone()], &Spared::default());
    assert_eq!(told(&kept)[0].0, ["b"]);
    assert_eq!(causes(&trash), [("a", Cause::Resent, Some("b"))]);

    // The user put it back, or was there a moment ago.
    let back = Spared {
        put_back: BTreeMap::from([("a".to_owned(), None)]),
        ..Spared::default()
    };
    assert_eq!(sorted(&[a.clone(), b.clone()], &back).0.len(), 2);
    let ids = || BTreeSet::from(["a".to_owned()]);
    // A task or a card of the user needs it. Then both are one, with its words.
    for spared in [
        Spared {
            changed: ids(),
            ..Spared::default()
        },
        Spared {
            talks: ids(),
            ..Spared::default()
        },
    ] {
        let (kept, trash) = sorted(&[a.clone(), b.clone()], &spared);
        let asked = vec!["00", "02", "04", "20"];
        assert_eq!(told(&kept), [(vec!["a", "b"], asked)]);
        assert!(trash.is_empty());
    }
}

#[test]
fn an_answer_that_is_nowhere_else_keeps_a_conversation_on_the_board() {
    // Again and again, and each time with an answer of its own.
    let a = talk("a", "Export", "u0 m1 u2 m3! u4 m5 u6 m7");
    let b = talk("b", "Export", "u0 m1 u2 m3! u20 m21");
    let c = talk("c", "Export", "u0 m1 u2 m3! u20 m21 u30 m31");
    let d = talk("d", "Export", "u0 m1 u2 m3! u40 m41");
    let all = [a, b, c, d];
    let (kept, trash) = sorted(&all, &Spared::default());
    // Only the one that is completely in another one goes, and says in which:
    // the last one lacks an answer of it.
    assert_eq!(causes(&trash), [("b", Cause::Copy, Some("c"))]);
    let forks = kept.iter().map(|talk| {
        let fork = talk.kin.fork.as_ref();
        (&talk.id[..], fork.map(|fork| &fork.talk[..]))
    });
    let mut forks: Vec<_> = forks.collect();
    forks.sort_unstable();
    assert_eq!(forks, [("a", Some("d")), ("c", Some("d")), ("d", None)]);
    assert_eq!(cards(&kept).len(), 3);
}

#[test]
fn whoever_said_it_three_times_is_led_to_the_last_one() {
    let a = talk("a", "Export", "u0 m1 u4");
    let b = talk("b", "Export", "u0 m1 u10 m11 u12");
    let c = talk("c", "Export", "m11 u20 m21 u22");
    let d = talk("d", "Export", "u0 m1 u10 m11 u30 m31 m32");
    let e = talk("e", "Export", "m32 u40 m41");
    let all = [a, b, c, d, e];
    let (kept, trash) = sorted(&all, &Spared::default());
    // It is called by the newest of its files, which has not all of it alone.
    let ids: Vec<&str> = kept.iter().map(|talk| &talk.id[..]).collect();
    assert_eq!(ids, ["c", "e"]);
    let mut led = causes(&trash);
    led.sort_unstable_by_key(|(id, _, _)| *id);
    let resent = |id| (id, Cause::Resent, Some("e"));
    assert_eq!(led, [resent("a"), resent("b")]);
}

#[test]
fn a_fork_stays_and_says_so() {
    let b = talk("b", "Export", "u0 m1 u2 m3 u20 m21");
    let stays = |old: &str| {
        let (kept, trash) = sorted(&[talk("a", "Export", old), b.clone()], &Spared::default());
        assert!(trash.is_empty(), "{old}");
        let fork = kept[0].kin.fork.clone().unwrap();
        assert_eq!((&fork.talk[..], fork.instead), ("b", None), "{old}");
        // The same name, and still two cards. The first one keeps its id.
        let found = cards(&kept);
        assert_eq!(found.len(), 2);
        let ids: BTreeSet<&String> = found.iter().map(|finding| &finding.id).collect();
        assert!(ids.len() == 2 && ids.contains(&cards(&[talk("a", "", "u0 m1")])[0].id));
    };
    // It changed a file after they parted.
    stays("u0 m1 u2 m3 u4 m5!");
    // Only words, but nobody can read them anywhere else.
    stays("u0 m1 u2 m3 u4 m5");
    // Both were used at the same time.
    stays("u0 m1 u2 m3 u4 m5 u22 m23");
    let late = talk("a", "Export", "u0 m1 u2 m3 u22");
    let (kept, trash) = sorted(&[late, b.clone()], &Spared::default());
    assert_eq!((kept.len(), trash.len()), (2, 0));

    // Nobody knows when it was.
    let mut a = talk("a", "Export", "u0 m1 u2 m3 u4 m5");
    let trail = Arc::make_mut(&mut a.course.trail);
    trail[4].at = String::new();
    let (kept, trash) = sorted(&[a, b], &Spared::default());
    assert_eq!((kept.len(), trash.len()), (2, 0));
}

#[test]
fn a_fork_can_have_several_files_as_well() {
    let a = talk("a", "Export", "u0 m1 u2 m3 u4 m5");
    let a2 = talk("a2", "Export", "u4 m5 u6 m7");
    let b = talk("b", "Export", "u0 m1 u20 m21");
    let b2 = talk("b2", "Export", "m21 u30 m31");
    let (kept, trash) = sorted(&[b2, a2, a, b], &Spared::default());
    assert!(trash.is_empty());
    let files: Vec<_> = told(&kept).into_iter().map(|(files, _)| files).collect();
    assert_eq!(files, [["b", "b2"], ["a", "a2"]]);
    let forks: Vec<_> = kept
        .iter()
        .filter_map(|talk| talk.kin.fork.as_ref())
        .collect();
    assert_eq!((forks.len(), &forks[0].talk[..]), (1, "b2"));

    // Summed up into a second file, and then a message in there was said again.
    // The third file has only the last messages, and not the beginning.
    let old = [
        talk("old", "Import", "u0 m1 u2 m3!"),
        talk("old2", "Import", "u2 m3! u4 m5 u6 m7"),
    ];
    let new = talk("new", "Import", "u4 m5 u20 m21");
    let (kept, trash) = sorted(&[&old[..], &[new]].concat(), &Spared::default());
    assert_eq!((kept.len(), trash.len()), (2, 0));
    assert!(
        kept.iter()
            .any(|talk| told(std::slice::from_ref(talk))[0].0 == ["old", "old2"])
    );
}

#[test]
fn a_copy_that_was_put_back_is_there_for_itself() {
    let a = talk("a", "Export", "u0 m1");
    let b = talk("b", "Export to a file", "u0 m1 u2 m3");
    let spared = |back: Option<&str>| Spared {
        put_back: BTreeMap::from([("a".to_owned(), back.map(str::to_owned))]),
        ..Spared::default()
    };
    // Version 1.0.0 did not note when.
    for back in [None, Some("2026-12-25T10:05:00Z")] {
        let (kept, trash) = sorted(&[a.clone(), b.clone()], &spared(back));
        assert!(kept.len() == 2 && trash.is_empty());
        let ids: Vec<String> = cards(&kept).into_iter().map(|card| card.id).collect();
        assert_ne!(ids[0], ids[1]);
    }
    // It came later: somebody went on with the one that was put back.
    let (kept, trash) = sorted(&[a, b], &spared(Some("2026-12-25T10:01:30Z")));
    assert_eq!(told(&kept)[0].0, ["a", "b"]);
    assert_eq!((kept.len(), trash.len()), (1, 0));
}

#[test]
fn what_was_put_back_has_a_card_of_its_own_under_the_same_name_too() {
    let b = talk("b", "Export", "u0 m1 u10 m11");
    let b2 = talk("b2", "Export", "m11 u20 m21");
    let at = |minute: &str| Some(format!("2026-12-25T10:{minute}:00Z"));
    // One lacks nothing, and the other one has a question that nobody answered.
    for (old, fork) in [("u0 m1", None), ("u0 m1 u4", at("10"))] {
        let a = talk("a", "Export", old);
        let spared = Spared {
            put_back: BTreeMap::from([("a".to_owned(), at("30"))]),
            ..Spared::default()
        };
        let (kept, trash) = sorted(&[a, b.clone(), b2.clone()], &spared);
        assert_eq!((kept.len(), trash.len()), (2, 0), "{old}");
        let found = cards(&kept);
        let sources = found.iter().map(|card| (card.id.clone(), &card.sources));
        let sources: BTreeMap<String, _> = sources.collect();
        assert_eq!((sources.len(), found.len()), (2, 2), "{old}");
        assert!(sources.values().all(|sources| sources.len() == 1));
        // Only the second one says that the other one parted, by its last file.
        let mut board = crate::board::Board::default();
        board.join_talks(&found, &kept);
        let forks = board.beyond.forks.iter();
        let forks = forks.map(|(id, link)| (&id[..], (&link.talk[..], Some(link.at.clone()))));
        let forks: Vec<_> = forks.collect();
        let expected = fork.map(|at| ("a", ("b2", Some(at))));
        assert_eq!(forks, expected.into_iter().collect::<Vec<_>>());
    }
}

#[test]
fn an_error_in_place_of_an_answer_joins_nothing_by_itself() {
    // The limit was used up before the first answer, twice at the same time.
    let mut limits = [talk("a", "", "u0 e1"), talk("b", "", "u2 e1 u4 m5")];
    limits[0].course.trouble = Some(Cause::Limit);
    let (kept, trash) = sorted(&limits, &Spared::default());
    assert_eq!(told(&kept), [(vec!["b"], vec!["02", "04"])]);
    assert_eq!(causes(&trash), [("a", Cause::Limit, None)]);
    // With the request before it, it is a copy.
    let copy = [talk("a", "", "u0 e1"), talk("b", "", "u0 e1 u2 m3")];
    let (kept, trash) = sorted(&copy, &Spared::default());
    assert_eq!(told(&kept), [(vec!["a", "b"], vec!["00", "02"])]);
    assert!(trash.is_empty());
}

#[test]
fn a_moved_conversation_has_one_id_and_one_card() {
    let a = talk("a", "Export", "u0 m1");
    let more = talk("a", "Export", "u0 m1 u2 m3");
    let once = whole(vec![more, a]);
    assert_eq!(told(&once), [(vec!["a"], vec!["00", "02"])]);
    // Codex keeps one file, whatever another one has in common with it.
    let mut codex = [talk("x", "", "u0 m1"), talk("y", "", "u0 m1 u2 m3")];
    codex.iter_mut().for_each(|talk| talk.agent = Agent::Codex);
    assert_eq!(whole(codex.to_vec()).len(), 2);
}
