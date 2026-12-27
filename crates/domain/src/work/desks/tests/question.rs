//! Last words that ask something: for whom, until when, and before what.

use super::*;

const HOUR: i64 = 3600;

fn asks() -> Closing {
    let question = Some("A4 or A5?".to_owned());
    Closing::Said { question }
}

fn wanted(state: State) -> (State, Doing) {
    let text = "A4 or A5?".to_owned();
    (state, Doing::Asked { text })
}

fn scene(presence: Presence) -> Scene {
    Scene::new(presence, vec![asked(0)], vec![ended(60, asks())])
}

#[test]
fn a_question_waits_for_the_user_as_long_as_somebody_can_go_on() {
    for (presence, now, state) in [
        (Presence::Idle, HOUR, State::YourTurn),
        (Presence::Idle, 24 * HOUR, State::YourTurn),
        (Presence::Idle, 25 * HOUR, State::Halted),
        (Presence::Quiet, HOUR, State::Halted),
    ] {
        let scene = scene(presence).at(now);
        assert_eq!(scene.last(), wanted(state), "{presence:?} {now}");
        let needs = needs("a", false, Some(true), &scene.spells(), &[], at(now));
        let waits = state == State::YourTurn;
        assert_eq!(needs.len(), usize::from(waits), "{presence:?} {now}");
        if let Some(need) = needs.first() {
            let text = "A4 or A5?".to_owned();
            assert_eq!((need.from, need.to), (at(60), None));
            assert_eq!(need.wish, Wish::Question { text });
        }
    }
    // Codex does not write down that it was closed.
    let mut codex = scene(Presence::Quiet);
    codex.played.actor.agent = Agent::Codex;
    assert_eq!(codex.last(), wanted(State::YourTurn));
    // Its title says that nothing is left to do.
    let mut done = scene(Presence::Idle);
    done.mark = Mark::Done;
    assert_eq!(done.last(), (State::Done, Doing::Finished));
}

#[test]
fn a_question_counts_before_what_still_runs() {
    // One ends in between, and the picture stays the same.
    let acts = vec![
        asked(0),
        ran("a", 10, None, End::Running, true),
        ran("b", 20, Some(90), End::Failed, true),
    ];
    let scene = Scene::new(Presence::Idle, acts, vec![ended(60, asks())]);
    let spells = scene.spells();
    assert_eq!(states(&spells).last(), Some(&(60, State::YourTurn)));
    assert_eq!(scene.last(), wanted(State::YourTurn));
    // The same for those that it has sent out.
    let mut work = spells[0].clone();
    (work.from, work.to) = (at(50), None);
    let watched = watch(spells, &[&[work]]);
    assert_eq!(watched.last().unwrap().state, State::YourTurn);
}

#[test]
fn an_answer_ends_it_and_the_past_keeps_it() {
    let acts = vec![asked(0), asked(600), edited(610)];
    let scene = Scene::new(Presence::Busy, acts, vec![ended(60, asks())]).at(620);
    let spells = scene.spells();
    let came = [(0, State::Working), (60, State::YourTurn)];
    assert_eq!(states(&spells)[..2], came);
    let needs = needs("a", false, Some(true), &spells, &[], at(620));
    assert_eq!((needs.len(), needs[0].to), (1, Some(at(600))));
}

#[test]
fn a_helper_asks_the_one_that_sent_it() {
    let mut scene = scene(Presence::Recent);
    scene.is_helper = true;
    assert_eq!(scene.last(), wanted(State::Halted));
    let acts = vec![asked(0), ran("a", 10, None, End::Running, true)];
    let mut busy = Scene::new(Presence::Recent, acts, vec![ended(60, asks())]);
    busy.is_helper = true;
    assert_eq!(busy.last().0, State::Working);
}
