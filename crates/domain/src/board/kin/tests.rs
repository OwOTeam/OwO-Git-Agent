use std::collections::BTreeSet;

use super::super::find::{Context, find};
use super::super::trash::{Cause, Course, Spared, Trashed, sort_out};
use super::super::{Finding, Origin};
use super::*;

/// `u4` is a request in minute 4, `m5` its answer, and `m5!` one that changed a
/// file. The same word in two files is a copy.
pub(in crate::board) fn talk(id: &str, title: &str, steps: &str) -> Talk {
    let at = |step: &str| format!("2026-12-25T10:{:0>2}:00Z", step[1..].trim_end_matches('!'));
    let mut requests: Vec<Ask> = Vec::new();
    let mut trail = Vec::new();
    for step in steps.split_whitespace() {
        let is_answer = step.starts_with('m');
        let id = step.trim_end_matches('!').to_owned();
        if !is_answer {
            requests.push(Ask {
                at: at(step),
                text: format!("Ask for {id}"),
                ..Ask::default()
            });
        } else if let Some(last) = requests.last_mut() {
            last.reply = format!("Answer {id}");
        }
        trail.push(Mark {
            id,
            at: at(step),
            until: at(step),
            kind: if is_answer {
                Kind::Answered { done: true }
            } else {
                Kind::Asked
            },
            changes: step.ends_with('!'),
        });
    }
    let answers = trail.iter().filter(|mark| mark.kind != Kind::Asked);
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
    let a = talk("a", "Export", "u0 m1 u2 m3! u4 m5 u6 m7");
    let b = talk("b", "Export", "u0 m1 u2 m3! u20 m21");
    let (kept, trash) = sorted(&[a.clone(), b.clone()], &Spared::default());
    assert_eq!(told(&kept)[0].0, ["b"]);
    assert_eq!(causes(&trash), [("a", Cause::Resent, Some("b"))]);

    // Again, and again. All of them lead to the last one.
    let c = talk("c", "Export", "u0 m1 u2 m3! u20 m21 u30 m31");
    let c = [c, talk("d", "Export", "u0 m1 u2 m3! u40 m41")];
    let all = [&[a.clone(), b.clone()][..], &c].concat();
    let (kept, trash) = sorted(&all, &Spared::default());
    assert_eq!(told(&kept)[0].0, ["d"]);
    let led: Vec<_> = trash.iter().map(|item| item.newer.as_deref()).collect();
    assert!(trash.len() == 3 && led.iter().filter(|id| **id == Some("d")).count() >= 2);

    // The user put it back, works with its card, or was there a moment ago.
    let ids = || BTreeSet::from(["a".to_owned()]);
    for spared in [
        Spared {
            put_back: ids(),
            ..Spared::default()
        },
        Spared {
            changed: ids(),
            ..Spared::default()
        },
        Spared {
            talks: ids(),
            ..Spared::default()
        },
    ] {
        assert_eq!(sorted(&[a.clone(), b.clone()], &spared).0.len(), 2);
    }
    let recent = Spared {
        active_since: "2026-12-25T10:05:00Z".to_owned(),
        ..Spared::default()
    };
    assert_eq!(sort_out(vec![a, b], &recent).0.len(), 2);
}

#[test]
fn a_fork_stays_and_says_so() {
    let b = talk("b", "Export", "u0 m1 u2 m3 u20 m21");
    let stays = |old: &str| {
        let (kept, trash) = sorted(&[talk("a", "Export", old), b.clone()], &Spared::default());
        assert!(trash.is_empty(), "{old}");
        let fork = kept[0].kin.fork.clone().unwrap();
        assert_eq!((&fork.talk[..], fork.instead), ("b", false), "{old}");
        // The same name, and still two cards. The first one keeps its id.
        let found = cards(&kept);
        assert_eq!(found.len(), 2);
        let ids: BTreeSet<&String> = found.iter().map(|finding| &finding.id).collect();
        assert!(ids.len() == 2 && ids.contains(&cards(&[talk("a", "", "u0 m1")])[0].id));
    };
    // It changed a file after they parted.
    stays("u0 m1 u2 m3 u4 m5!");
    // Only words, but both were used at the same time.
    stays("u0 m1 u2 m3 u4 m5 u22 m23");
    stays("u0 m1 u2 m3 u4 m5 u22");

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
    assert_eq!(told(&kept)[0].0, ["b", "b2"]);
    assert_eq!(causes(&trash), [("a2", Cause::Resent, Some("b2"))]);
    let files: Vec<&str> = trash[0].files.iter().map(|file| &file.talk[..]).collect();
    assert_eq!(files, ["a", "a2"]);
}

#[test]
fn a_copy_that_was_put_back_is_there_for_itself() {
    let a = talk("a", "Export", "u0 m1");
    let b = talk("b", "Export to a file", "u0 m1 u2 m3");
    let put_back = BTreeSet::from(["a".to_owned()]);
    let spared = Spared {
        put_back,
        ..Spared::default()
    };
    let (kept, trash) = sorted(&[a, b], &spared);
    assert!(kept.len() == 2 && trash.is_empty());
    let ids: Vec<String> = cards(&kept).into_iter().map(|card| card.id).collect();
    assert_ne!(ids[0], ids[1]);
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
