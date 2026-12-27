//! What a mark in the title adds to the records, and what it does not.

use super::*;

#[test]
fn a_title_that_says_it_goes_on_only_adds_to_the_records() {
    let rests = |acts: Vec<Act>, how| {
        let mut scene = Scene::new(Presence::Idle, acts, vec![ended(60, how)]);
        scene.mark = Mark::GoesOn;
        scene.last()
    };
    let words = |question: Option<&str>| {
        let question = question.map(str::to_owned);
        Closing::Said { question }
    };
    let unfinished = (State::Halted, Doing::Unfinished);
    assert_eq!(rests(vec![asked(0)], words(None)), unfinished);
    assert_eq!(rests(vec![planned(0, 3, None)], words(None)), unfinished);
    // Whatever the records know better comes first.
    let text = "A4 or A5?".to_owned();
    assert_eq!(
        rests(vec![asked(0)], words(Some(&text))),
        (State::YourTurn, Doing::Asked { text })
    );
    assert_eq!(
        rests(vec![planned(0, 1, None)], words(None)),
        (State::Halted, Doing::Left { steps: 2 })
    );
    assert_eq!(
        rests(vec![asked(0)], Closing::Stopped),
        (State::Halted, Doing::Stopped)
    );
    let limit = Closing::Broke(Cause::Limit);
    assert_eq!(rests(vec![asked(0)], limit), broke(Why::Limit, ""));

    // It is at work again, and the turn before stays as it was.
    let acts = vec![asked(0), asked(600), edited(610)];
    let mut again = Scene::new(Presence::Busy, acts, vec![said(60)]).at(620);
    again.mark = Mark::GoesOn;
    let wanted = [
        (0, State::Working),
        (60, State::Done),
        (600, State::Working),
        (610, State::Working),
    ];
    assert_eq!(states(&again.spells()), wanted);
}

#[test]
fn whoever_goes_on_later_still_waits_for_those_it_sent() {
    let mut rests = Scene::new(Presence::Idle, vec![asked(0)], vec![said(100)]);
    rests.mark = Mark::GoesOn;
    let mut work = rests.spells()[0].clone();
    (work.from, work.to) = (at(50), Some(at(400)));
    let watched = watch(rests.spells(), &[&[work]]);
    let wanted = [
        (0, State::Working),
        (100, State::Working),
        (400, State::Halted),
    ];
    assert_eq!(states(&watched), wanted);
    assert_eq!(watched[2].doing, Doing::Unfinished);
}
