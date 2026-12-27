//! The present from hooks, on top of the records, and the light of a project.

use super::super::lamp::{Light, Place, lamp};
use super::super::*;
use crate::board::Agent;
use crate::follow::{Deed, File, Now, Reason, Seen, Who};

fn who(helper: Option<&str>) -> Who {
    Who {
        agent: Agent::Claude,
        talk: "a".to_owned(),
        helper: helper.map(str::to_owned),
    }
}

fn seen(now: Now, since: i64, heard: i64) -> Seen {
    Seen {
        who: who(None),
        folder: "/p".to_owned(),
        now,
        since,
        heard,
        heard_ms: heard * 1000,
    }
}

fn spell(from: i64, to: Option<i64>, state: State, doing: Doing) -> Spell {
    Spell {
        from,
        to,
        state,
        doing,
        step: Some("Write it".to_owned()),
        steps: Some((1, 3)),
    }
}

fn runs(note: &str) -> Doing {
    let (note, category) = (note.to_owned(), Category::Test);
    Doing::Runs { note, category }
}

fn tests() -> Deed {
    Deed::Runs {
        category: Category::Test,
        operation: None,
    }
}

/// Works since 100, by the records, and their last sign was at 200.
fn known() -> Vec<Spell> {
    vec![
        spell(0, Some(100), State::Done, Doing::Finished),
        spell(100, None, State::Working, runs("Test it")),
    ]
}

fn beside(latest: i64) -> Known {
    Known {
        latest: latest * 1000,
        presence: Presence::Busy,
        task: OwnTask::None,
        mark: Mark::None,
        now: 300,
    }
}

fn followed(mut spells: Vec<Spell>, seen: &Seen, latest: i64) -> (Vec<Spell>, bool) {
    let is_live = follow(&mut spells, seen, &beside(latest));
    (spells, is_live)
}

#[test]
fn a_hook_changes_only_the_present() {
    let edits = Deed::Edits {
        files: vec![File {
            folder: Some("/p".to_owned()),
            path: "a.rs".to_owned(),
        }],
    };
    let (spells, is_live) = followed(known(), &seen(Now::Does { deed: edits }, 220, 220), 200);
    assert!(is_live);
    assert_eq!(spells[..1], known()[..1]);
    assert_eq!((spells[1].from, spells[1].to), (100, Some(220)));
    let path = "a.rs".to_owned();
    assert_eq!(
        spells[2],
        spell(220, None, State::Working, Doing::Edits { path })
    );
    // It began before the last sign of the records. What is over stays.
    let (spells, _) = followed(known(), &seen(Now::Thinks, 90, 220), 200);
    assert_eq!(spells.len(), 2);
    assert_eq!(spells[0], known()[0]);
    assert_eq!((spells[1].from, &spells[1].doing), (100, &Doing::Thinks));
    // Nothing is known of it yet.
    let (spells, _) = followed(Vec::new(), &seen(Now::Thinks, 220, 220), 0);
    assert_eq!((spells.len(), spells[0].state), (1, State::Working));
}

#[test]
fn the_records_count_when_they_know_more() {
    // The same step, but with the words of the agent.
    let same = seen(Now::Does { deed: tests() }, 100, 220);
    assert_eq!(followed(known(), &same, 200), (known(), true));
    // They are further: the message about its end was lost.
    let old = seen(Now::Asks { deed: tests() }, 150, 150);
    assert_eq!(followed(known(), &old, 200), (known(), true));
    // It ended with a question, which no hook tells.
    let text = "Which one?".to_owned();
    let mut ended = known();
    ended[1] = spell(220, None, State::YourTurn, Doing::Asked { text });
    let rests = seen(Now::Rests { background: 0 }, 221, 221);
    assert_eq!(followed(ended.clone(), &rests, 220), (ended.clone(), true));
    // But a new turn has begun since.
    let (spells, _) = followed(ended, &seen(Now::Thinks, 230, 230), 220);
    assert_eq!(spells[2].doing, Doing::Thinks);
}

#[test]
fn a_message_that_is_missing_takes_nothing_from_the_past() {
    // A command failed at 110, and Codex did not say so. Ten steps came since.
    let mut past = vec![spell(100, Some(110), State::Working, runs("Fails"))];
    past.extend((11..21).map(|at| {
        let doing = if at % 2 == 0 {
            Doing::Reads
        } else {
            Doing::Thinks
        };
        spell(at * 10, Some(at * 10 + 10), State::Working, doing)
    }));
    let mut spells = past.clone();
    spells.push(spell(210, None, State::Working, Doing::Thinks));
    for now in [Now::Does { deed: tests() }, Now::Asks { deed: tests() }] {
        let (spells, is_live) = followed(spells.clone(), &seen(now, 100, 215), 212);
        assert!(is_live);
        assert_eq!(spells[..past.len()], past);
        assert_eq!((spells.len(), spells[past.len()].from), (12, 210));
    }
}

#[test]
fn a_hook_knows_more_than_that_nothing_was_heard() {
    let silent = |from| spell(from, None, State::Working, Doing::Silent { since: 100 });
    let edits = Doing::Edits {
        path: "a.rs".to_owned(),
    };
    let quiet = vec![
        spell(100, Some(280), State::Working, edits.clone()),
        silent(280),
    ];
    let file = File {
        folder: None,
        path: "a.rs".to_owned(),
    };
    let deed = Deed::Edits { files: vec![file] };
    // It has asked before the records call it silent.
    let asks = Now::Asks { deed: deed.clone() };
    let (spells, _) = followed(quiet.clone(), &seen(asks, 120, 120), 100);
    assert_eq!((spells.len(), spells[0].to), (2, Some(120)));
    assert_eq!((spells[1].from, spells[1].state), (120, State::YourTurn));
    // Or it is still at the same step.
    let does = Now::Does { deed };
    let (spells, _) = followed(quiet, &seen(does, 100, 100), 100);
    assert_eq!(spells, [spell(100, None, State::Working, edits)]);
}

#[test]
fn an_end_that_no_hook_tells_counts_at_once() {
    // The plan of Codex is used up a second after its last message.
    let (why, what) = (Why::Limit, String::new());
    let mut broke = known();
    broke[1].to = Some(221);
    broke.push(spell(221, None, State::Failed, Doing::Broke { why, what }));
    let last = seen(Now::Thinks, 220, 220);
    assert_eq!(followed(broke.clone(), &last, 221), (broke.clone(), true));
    // The user has gone on since.
    let (spells, _) = followed(broke, &seen(Now::Thinks, 223, 223), 221);
    assert_eq!(spells.last().unwrap().doing, Doing::Thinks);
}

#[test]
fn a_task_of_this_program_is_not_asked_about_in_a_terminal() {
    let mut waits = known();
    waits[1] = spell(100, None, State::YourTurn, Doing::WantsPermission);
    let of = |now: Now, task| {
        let mut spells = waits.clone();
        let known = Known {
            task,
            ..beside(200)
        };
        let is_live = follow(&mut spells, &seen(now, 220, 220), &known);
        (spells.last().unwrap().doing.clone(), is_live)
    };
    let (does, asks) = (
        || Now::Does { deed: tests() },
        || Now::Asks { deed: tests() },
    );
    let wants = (Doing::WantsPermission, false);
    assert_eq!(of(does(), OwnTask::Waits), wants);
    assert_eq!(of(asks(), OwnTask::Waits), wants);
    // It has its answer, or this program is about to hear of the question.
    assert_eq!(of(asks(), OwnTask::Works), wants);
    assert_eq!(of(does(), OwnTask::Works), (runs(""), true));
}

#[test]
fn each_state_of_a_hook_has_its_place_at_the_desks() {
    let last = |now: Now| {
        let (spells, _) = followed(known(), &seen(now, 220, 220), 200);
        let last = spells.last().unwrap();
        (last.state, last.doing.clone())
    };
    let about = Box::new(runs(""));
    assert_eq!(
        last(Now::Asks { deed: tests() }),
        (State::YourTurn, Doing::AskedYou { about })
    );
    assert_eq!(
        last(Now::Asks {
            deed: Deed::ShowsPlan
        }),
        (State::YourTurn, Doing::ShowsPlan)
    );
    assert_eq!(
        last(Now::Rests { background: 0 }),
        (State::Halted, Doing::Left { steps: 2 })
    );
    assert_eq!(last(Now::Rests { background: 2 }).0, State::Working);
    assert_eq!(last(Now::Stopped), (State::Halted, Doing::Stopped));
    let (why, what) = (Why::Limit, String::new());
    let broke = Now::Broke { why: Reason::Limit };
    assert_eq!(last(broke), (State::Failed, Doing::Broke { why, what }));
}

/// The hook is faster than the records, and must not say something else first.
#[test]
fn a_hook_knows_the_marks_as_well() {
    let rests = |mark, steps| {
        let mut spells = known();
        spells[1].steps = steps;
        let known = Known {
            mark,
            ..beside(200)
        };
        let now = Now::Rests { background: 0 };
        assert!(follow(&mut spells, &seen(now, 220, 220), &known));
        let last = spells.pop().unwrap();
        (last.state, last.doing)
    };
    assert_eq!(
        rests(Mark::Done, Some((1, 3))),
        (State::Done, Doing::Finished)
    );
    assert_eq!(
        rests(Mark::GoesOn, None),
        (State::Halted, Doing::Unfinished)
    );
    assert_eq!(
        rests(Mark::GoesOn, Some((1, 3))),
        (State::Halted, Doing::Left { steps: 2 })
    );
}

#[test]
fn whoever_is_gone_is_not_followed() {
    let works = |heard| seen(Now::Does { deed: Deed::Reads }, heard, heard);
    let at = |heard, presence| {
        let mut spells = known();
        let known = Known {
            presence,
            ..beside(200)
        };
        let is_live = follow(&mut spells, &works(heard), &known);
        (spells.len(), is_live)
    };
    // It was closed by force and could not say so.
    assert_eq!(at(280, Presence::Quiet), (2, false));
    // Its file is missing, but it has just said something.
    assert_eq!(at(295, Presence::Quiet), (3, true));
    assert_eq!(at(280, Presence::Recent), (3, true));
    assert_eq!(
        followed(known(), &seen(Now::Unclear, 220, 220), 200),
        (known(), false)
    );
}

#[test]
fn a_question_of_codex_waits_for_longer_than_an_hour() {
    let at = |agent, now: Now| {
        let mut spells = known();
        spells[1].to = Some(200);
        spells.push(spell(200, None, State::Unclear, Doing::CutOff));
        let mut seen = seen(now, 200, 200);
        seen.who.agent = agent;
        let known = Known {
            presence: Presence::Quiet,
            now: 200 + 2 * 3600,
            ..beside(200)
        };
        let is_live = follow(&mut spells, &seen, &known);
        let last = spells.pop().unwrap();
        (last.from, last.state, is_live)
    };
    let (asks, does) = (
        || Now::Asks { deed: tests() },
        || Now::Does { deed: tests() },
    );
    // Its records are quiet because it waits.
    assert_eq!(at(Agent::Codex, asks()), (200, State::YourTurn, true));
    // Nobody can say any more whether it still works.
    assert_eq!(at(Agent::Codex, does()), (200, State::Unclear, false));
    // Claude Code has taken away the file of the conversation.
    assert_eq!(at(Agent::Claude, asks()), (200, State::Unclear, false));
}

#[test]
fn a_helper_is_found_by_both_of_its_names() {
    let claude = |helper, id| who(helper).is_at(Agent::Claude, id);
    assert!(claude(None, "a") && !claude(None, "a:b") && !claude(None, "ab"));
    assert!(claude(Some("b"), "a:b") && claude(Some("agent-b"), "a:b"));
    assert!(!claude(Some("b"), "a") && !claude(Some("b"), "ab") && !claude(Some("b"), "c:b"));
    assert!(!who(None).is_at(Agent::Codex, "a"));
    let thread = Who {
        agent: Agent::Codex,
        ..who(Some("b"))
    };
    assert!(thread.is_at(Agent::Codex, "b"));
}

#[test]
fn a_project_has_the_light_of_whoever_needs_the_user_most() {
    let place = |id: &'static str, spells: &'static [Spell]| Place {
        agent: Agent::Codex,
        id,
        is_helper: false,
        spells,
        back_at: None,
    };
    let keep = |spells: Vec<Spell>| -> &'static [Spell] { Vec::leak(spells) };
    let quiet = keep(vec![spell(0, None, State::Done, Doing::Finished)]);
    let mut steps = known();
    steps.truncate(1);
    steps.push(spell(100, Some(200), State::Working, Doing::Thinks));
    steps.push(spell(200, Some(210), State::YourTurn, Doing::ShowsPlan));
    steps.push(spell(210, None, State::InLine, runs("")));
    let works = keep(steps);
    let asks = keep(vec![spell(250, None, State::YourTurn, Doing::ShowsPlan)]);
    let (why, what) = (Why::Limit, String::new());
    let broke = keep(vec![spell(
        50,
        None,
        State::Failed,
        Doing::Broke { why, what },
    )]);

    assert_eq!(lamp(&[], 300), None);
    assert_eq!(lamp(&[place("a", quiet)], 300), None);
    // The light does not begin anew with each step.
    let helper = Place {
        is_helper: true,
        ..place("helper", works)
    };
    let all = [helper, place("b", works), place("c", broke)];
    let found = lamp(&all, 300).unwrap();
    assert_eq!(
        (found.light, &found.id[..], found.since, found.others),
        (Light::Works, "b", 100, 1)
    );
    let found = lamp(&[all[1], place("d", asks)], 300).unwrap();
    assert_eq!(
        (found.light, found.since, found.others),
        (Light::Waits, 250, 0)
    );

    assert_eq!(found.also.len(), 1);
    assert_eq!(found.also[0].light, Light::Works);
    assert_eq!(found.also[0].id, "b");
    let limit = Place {
        back_at: Some(400),
        ..place("c", broke)
    };
    assert_eq!(lamp(&[limit], 399).unwrap().back_at, Some(400));
    assert_eq!(lamp(&[limit], 400), None);
    // Nobody knows when, so it goes out after a day.
    assert!(lamp(&[place("c", broke)], 50 + 86_399).is_some());
    assert_eq!(lamp(&[place("c", broke)], 50 + 86_400), None);
}

#[test]
fn the_list_ends_with_the_last_words_and_a_new_request_forgets_it() {
    let mut spells = known();
    spells[1].steps = Some((2, 3));
    let rests = seen(Now::Rests { background: 0 }, 250, 250);
    let (spells, _) = followed(spells, &rests, 200);
    let last = spells.last().unwrap();
    assert_eq!((last.steps, &last.step), (Some((3, 3)), &None));
    let (spells, _) = followed(spells, &seen(Now::Thinks, 280, 280), 200);
    let last = spells.last().unwrap();
    assert_eq!((last.state, last.steps), (State::Working, None));
}
