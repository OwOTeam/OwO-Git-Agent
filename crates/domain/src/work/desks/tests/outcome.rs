//! What a list says about somebody who is not at work, and when it waits for
//! the user. Each line of the table in the design (5.129) is in here.

use super::super::outcome::{Outcome, Reach, outcome};
use super::*;

const HOUR: i64 = 3600;

/// A conversation that is open, an hour after its last sign.
const OPEN: Reach = Reach {
    is_helper: false,
    is_open: Some(true),
    quiet: HOUR,
};

fn came(scene: &Scene, reach: Reach) -> Option<Outcome> {
    let spells = scene.spells();
    let found = outcome(&spells, reach);
    // Whatever the list says is what the desk says.
    if let Some(found) = &found {
        let last = spells.last().unwrap();
        assert_eq!((found.state, &found.doing), (last.state, &last.doing));
    }
    found
}

fn rests(acts: Vec<Act>, how: Closing) -> Scene {
    Scene::new(Presence::Idle, acts, vec![ended(60, how)])
}

fn words(question: Option<&str>) -> Closing {
    let question = question.map(str::to_owned);
    Closing::Said { question }
}

#[test]
fn each_way_to_rest_has_its_line() {
    let mut marked = rests(vec![asked(0)], words(None));
    marked.mark = Mark::GoesOn;
    let mut told = rests(vec![planned(0, 1, None)], words(Some("Go on?")));
    told.mark = Mark::Done;
    let text = "A4 or A5?".to_owned();
    let question = What::Questioned { text: text.clone() };
    let asks = act("t", 60, None, End::Running, question);
    let asks = Scene::new(Presence::Idle, vec![asked(0), asks], vec![]);
    let (why, what) = (Why::Limit, String::new());
    let table = [
        (rests(vec![asked(0)], words(None)), Doing::Finished, false),
        (told, Doing::Finished, false),
        (
            rests(vec![asked(0)], words(Some(&text))),
            Doing::Asked { text: text.clone() },
            true,
        ),
        (asks, Doing::Asks { text }, true),
        (
            rests(vec![planned(0, 1, None)], words(None)),
            Doing::Left { steps: 2 },
            true,
        ),
        (marked, Doing::Unfinished, true),
        (
            rests(vec![asked(0)], Closing::Stopped),
            Doing::Stopped,
            false,
        ),
        (
            rests(vec![asked(0)], Closing::Broke(Cause::Limit)),
            Doing::Broke { why, what },
            false,
        ),
        (
            Scene::new(Presence::Quiet, vec![asked(0), edited(10)], vec![]),
            Doing::CutOff,
            false,
        ),
    ];
    for (scene, doing, waits) in table {
        let found = came(&scene, OPEN).unwrap();
        assert_eq!((&found.doing, found.waits), (&doing, waits));
    }
}

#[test]
fn at_work_there_is_nothing_to_say_yet() {
    let edits = Scene::new(Presence::Busy, vec![asked(0), edited(10)], vec![]).at(20);
    assert_eq!(came(&edits, OPEN), None);
    let runs = ran("t", 10, None, End::Running, true);
    let waits = Scene::new(Presence::Idle, vec![asked(0), runs], vec![said(60)]);
    assert_eq!(came(&waits, OPEN), None);
}

#[test]
fn what_is_old_or_closed_waits_for_nobody() {
    let scene = rests(vec![asked(0)], words(Some("A4 or A5?")));
    let waits = |reach| came(&scene, reach).unwrap().waits;
    let quiet = |is_open, quiet| Reach {
        is_open,
        quiet,
        ..OPEN
    };
    assert!(waits(quiet(Some(true), 24 * HOUR)));
    assert!(!waits(quiet(Some(true), 24 * HOUR + 1)));
    assert!(!waits(quiet(Some(false), 60)));
    // Codex does not write down whether a conversation was closed.
    assert!(waits(quiet(None, 2 * HOUR)));
    // Whoever sent a helper reads what it asks.
    let helper = Reach {
        is_helper: true,
        ..OPEN
    };
    assert!(!waits(helper));
}

#[test]
fn a_permission_waits_for_however_long() {
    let mut scene = Scene::new(Presence::Recent, vec![asked(0), edited(10)], vec![]);
    scene.permission = true;
    let long_ago = Reach {
        quiet: 48 * HOUR,
        ..OPEN
    };
    let found = came(&scene, long_ago).unwrap();
    assert_eq!((found.doing, found.waits), (Doing::WantsPermission, true));
}

#[test]
fn a_record_without_a_time_is_not_guessed_at() {
    let found = outcome(&[], OPEN).unwrap();
    assert_eq!((found.state, found.waits), (State::Unclear, false));
}

#[test]
fn the_next_request_counts_even_in_the_same_second_as_the_previous_stop() {
    use crate::follow::{Now, Seen, Who};

    let scene = Scene::new(Presence::Busy, vec![asked(0), asked(10)], vec![said(5)]).at(10);
    let known = Known {
        latest: at(10) * 1000 + 500,
        presence: Presence::Busy,
        task: OwnTask::None,
        mark: Mark::None,
        now: at(10),
    };
    let hook = Seen {
        who: Who {
            agent: Agent::Claude,
            talk: "a".to_owned(),
            helper: None,
        },
        folder: "/p".to_owned(),
        now: Now::Rests { background: 0 },
        since: at(10),
        heard: at(10),
        heard_ms: at(10) * 1000 + 400,
    };
    let mut spells = scene.spells();
    follow(&mut spells, &hook, &known);
    assert_eq!(spells, scene.spells());
    assert_eq!(outcome(&spells, OPEN), None);

    let latest = Seen {
        heard_ms: hook.heard_ms + 200,
        ..hook
    };
    follow(&mut spells, &latest, &known);
    assert_eq!(spells.last().unwrap().doing, Doing::Finished);
}

#[test]
fn helper_questions_and_plans_stop_without_asking_the_user() {
    let text = "Which one?".to_owned();
    for doing in [Doing::Asks { text: text.clone() }, Doing::ShowsPlan] {
        let mut spell = Spell {
            from: at(0),
            to: None,
            state: State::YourTurn,
            doing,
            step: None,
            steps: None,
        };
        spell.answer_to_chief();
        assert_eq!(spell.state, State::Halted);
        let spells = [spell];
        let reach = Reach {
            is_helper: true,
            ..OPEN
        };
        assert!(!outcome(&spells, reach).unwrap().waits);
        assert!(needs("helper", true, Some(true), &spells, &[], at(10)).is_empty());
    }
}
