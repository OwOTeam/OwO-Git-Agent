//! One test for each line of the table in the design (5.93).

use super::*;

#[test]
fn a_question_without_an_answer_is_for_the_user() {
    let text = "A or B?".to_owned();
    let question = || What::Questioned { text: text.clone() };
    let open = |presence| {
        let asks = act("t", 60, None, End::Running, question());
        Scene::new(presence, vec![asked(0), asks], vec![])
    };
    let asks = (State::YourTurn, Doing::Asks { text: text.clone() });
    // It may say that it is busy or that it rests. The answer is missing.
    assert_eq!(open(Presence::Idle).last(), asks);
    assert_eq!(open(Presence::Busy).last(), asks);

    // Without the conversation, nobody can answer any more.
    let lost = act("t", 60, None, End::Unclear, question());
    let lost = Scene::new(Presence::Quiet, vec![asked(0), lost], vec![]);
    assert_eq!(lost.last(), (State::Unclear, Doing::CutOff));

    let answered = act("t", 60, Some(300), End::Done, question());
    let acts = vec![asked(0), answered, edited(310)];
    let answered = Scene::new(Presence::Busy, acts, vec![said(400)]).spells();
    let wanted = [
        (0, State::Working),
        (60, State::YourTurn),
        (300, State::Working),
        // It thinks first, and then it changes a file.
        (310, State::Working),
        (400, State::Done),
    ];
    assert_eq!(states(&answered), wanted);
}

#[test]
fn a_task_that_wants_a_permission_is_for_the_user() {
    let acts = vec![asked(0), edited(10)];
    let mut scene = Scene::new(Presence::Recent, acts, vec![]);
    scene.permission = true;
    assert_eq!(scene.last(), (State::YourTurn, Doing::WantsPermission));
}

#[test]
fn an_agent_that_says_it_waits_for_a_permission_is_for_the_user() {
    let wants = (State::YourTurn, Doing::WantsPermission);
    let mut edit = edited(10);
    (edit.to, edit.end) = (None, End::Running);
    // Long ago as well, and however silent it is.
    let last = |acts, endings, now| Scene::new(Presence::Asks, acts, endings).at(now).last();
    assert_eq!(last(vec![asked(0), edit], vec![], 9000), wants);
    // A helper asks, after the conversation has said its words.
    let runs = ran("t", 60, None, End::Running, true);
    assert_eq!(last(vec![asked(0), runs], vec![said(90)], 200), wants);
}

#[test]
fn a_command_waits_in_the_line_before_it_runs() {
    let scene = |background, stay| {
        let command = ran("t", 100, None, End::Running, background);
        let endings = if background { vec![said(101)] } else { vec![] };
        let mut scene = Scene::new(Presence::Idle, vec![asked(0), command], endings);
        scene.stays.insert("t".to_owned(), stay);
        scene
    };
    let from = at(100);
    let is_full = false;
    let waiting = Stay {
        from,
        to: None,
        is_full,
    };
    let had_turn = Stay {
        to: Some(at(400)),
        ..waiting
    };
    let queues = Doing::Queues {
        note: "Test it".to_owned(),
        category: Category::Test,
    };
    for background in [false, true] {
        assert_eq!(
            scene(background, waiting).last(),
            (State::InLine, queues.clone())
        );
        let later = scene(background, had_turn).spells();
        assert!(
            states(&later).ends_with(&[(400, State::Working)]),
            "{later:?}"
        );
        assert_eq!(later[later.len() - 2].state, State::InLine);
    }
    assert_eq!(scene(true, had_turn).last(), (State::Working, waits()));
}

#[test]
fn it_works_as_long_as_something_happens_or_runs() {
    let path = "a.rs".to_owned();
    let edits = (State::Working, Doing::Edits { path });
    let scene = Scene::new(Presence::Busy, vec![asked(0), edited(100)], vec![]);
    assert_eq!(scene.at(200).last(), edits);
    // A command can take as long as it wants.
    let runs = ran("t", 100, None, End::Running, false);
    let scene = Scene::new(Presence::Busy, vec![asked(0), runs], vec![]);
    let (note, category) = ("Test it".to_owned(), Category::Test);
    assert_eq!(
        scene.last(),
        (State::Working, Doing::Runs { note, category })
    );
}

#[test]
fn silence_in_the_middle_of_a_step_is_said() {
    let scene = |presence, now| {
        let acts = vec![asked(0), edited(100)];
        Scene::new(presence, acts, vec![]).at(now)
    };
    let silent = Doing::Silent { since: at(100) };
    assert_eq!(
        scene(Presence::Recent, 290).last(),
        (State::Working, silent.clone())
    );
    // Nobody can say any more that it goes on, except the agent itself.
    assert_eq!(
        scene(Presence::Recent, 900).last(),
        (State::Unclear, silent.clone())
    );
    assert_eq!(
        scene(Presence::Busy, 900).last(),
        (State::Working, silent.clone())
    );
    // A change that has no result yet was perhaps not allowed yet. A command
    // simply takes long.
    let open = |act| Scene::new(Presence::Busy, vec![asked(0), act], vec![]).at(400);
    let mut edit = edited(100);
    (edit.to, edit.end) = (None, End::Running);
    assert_eq!(open(edit).last(), (State::Working, silent));
    let (state, doing) = open(ran("r", 100, None, End::Running, false)).last();
    assert_eq!(state, State::Working);
    assert!(matches!(doing, Doing::Runs { .. }), "{doing:?}");
    // The same silence, seen later.
    let acts = vec![asked(0), edited(100), edited(1000)];
    let later = Scene::new(Presence::Busy, acts, vec![]).at(1010).spells();
    let wanted = [
        (0, State::Working),
        (100, State::Working),
        (280, State::Working),
        (700, State::Unclear),
        (1000, State::Working),
    ];
    assert_eq!(states(&later), wanted);
}

#[test]
fn a_closed_conversation_was_cut_off() {
    let scene = Scene::new(Presence::Quiet, vec![asked(0), edited(100)], vec![]);
    let spells = scene.spells();
    assert_eq!(
        states(&spells),
        [(0, State::Working), (100, State::Unclear)]
    );
    assert_eq!(spells[1].doing, Doing::CutOff);
    assert_eq!(turned("a", None, &spells)[0].kind, Kind::CutOff);
}

#[test]
fn after_its_words_it_waits_for_what_runs() {
    let run = |end, to| {
        let acts = vec![asked(0), ran("t", 50, to, end, true)];
        Scene::new(Presence::Idle, acts, vec![said(60)])
    };
    assert_eq!(run(End::Running, None).last(), (State::Working, waits()));
    let over = run(End::Done, Some(500)).spells();
    assert_eq!(over.last().unwrap().state, State::Done);
    assert_eq!(over.last().unwrap().from, at(500));
    // A page that is served runs for ever, and nobody waits for it.
    let serves = What::ran("Show it", "npm run dev", true);
    let serves = act("s", 50, None, End::Running, serves);
    let scene = Scene::new(Presence::Idle, vec![asked(0), serves], vec![said(60)]);
    assert_eq!(scene.last(), (State::Done, Doing::Finished));
}

#[test]
fn a_failure_counts_if_nobody_did_anything_about_it() {
    let scene = |acts| Scene::new(Presence::Idle, acts, vec![said(300)]);
    let failed = |to| ran("t", 50, Some(to), End::Failed, true);
    // It came after the last words.
    assert_eq!(
        scene(vec![asked(0), failed(500)]).last(),
        broke(Why::Unknown, "Test it")
    );
    // The agent has seen it and has said its words. The list says whether it is done.
    assert_eq!(scene(vec![asked(0), failed(100)]).last().0, State::Done);
    let open = vec![planned(0, 1, Some("Test")), failed(100)];
    assert_eq!(scene(open).last(), broke(Why::Unknown, "Test it"));
    let again = ran("u", 120, Some(200), End::Done, true);
    let open = vec![planned(0, 1, Some("Test")), failed(100), again];
    assert_eq!(
        scene(open).last(),
        (State::Halted, Doing::Left { steps: 2 })
    );
    let mut full = scene(vec![asked(0), failed(500)]);
    full.played.full.insert("t".to_owned());
    assert_eq!(full.last(), broke(Why::Space, "Test it"));
}

#[test]
fn an_error_instead_of_an_answer_is_a_failure() {
    for (cause, why) in [
        (Cause::Limit, Why::Limit),
        (Cause::Login, Why::Login),
        (Cause::Failed, Why::Service),
    ] {
        let endings = vec![ended(10, Closing::Broke(cause))];
        let scene = Scene::new(Presence::Idle, vec![asked(0)], endings);
        assert_eq!(scene.last(), broke(why, ""));
        let spells = scene.spells();
        let need = |chief| needs("a", chief, Some(true), &spells, &[], at(3600)).len();
        assert_eq!(need(false), 1);
        // The one it works for looks after everything but this.
        assert_eq!(need(true), usize::from(why != Why::Service));
        assert!(needs("a", false, Some(false), &spells, &[], at(3600)).is_empty());
    }
}

#[test]
fn done_is_only_what_leaves_nothing_open() {
    let rests = |acts: Vec<Act>, how| {
        let endings = vec![ended(60, how)];
        Scene::new(Presence::Idle, acts, endings).last()
    };
    let said = || Closing::Said { question: None };
    let text = "A4 or A5?".to_owned();
    let asks = Closing::Said {
        question: Some(text.clone()),
    };
    let done = (State::Done, Doing::Finished);
    assert_eq!(rests(vec![asked(0)], said()), done);
    assert_eq!(
        rests(vec![asked(0)], asks),
        (State::YourTurn, Doing::Asked { text })
    );
    assert_eq!(rests(vec![planned(0, 3, None)], said()), done);
    // The last step is often left open.
    assert_eq!(rests(vec![planned(0, 2, Some("Test"))], said()), done);
    let left = (State::Halted, Doing::Left { steps: 2 });
    assert_eq!(rests(vec![planned(0, 1, Some("Test"))], said()), left);
    assert_eq!(
        rests(vec![asked(0)], Closing::Stopped),
        (State::Halted, Doing::Stopped)
    );

    let mut marked = Scene::new(Presence::Quiet, vec![planned(0, 1, None)], vec![]);
    marked.played.endings = vec![ended(60, said())];
    marked.mark = Mark::Done;
    assert_eq!(marked.last(), done);
}

#[test]
fn the_last_step_ends_with_the_answer() {
    let last = |done, how: Closing| {
        let acts = vec![planned(0, done, Some("Test")), edited(30)];
        let spells = Scene::new(Presence::Idle, acts, vec![ended(60, how)]).spells();
        assert_eq!(spells[0].steps, Some((done, 3)));
        let last = spells.last().unwrap();
        (last.steps, last.step.is_some())
    };
    let said = |question: Option<&str>| {
        let question = question.map(str::to_owned);
        Closing::Said { question }
    };
    assert_eq!(last(2, said(None)), (Some((3, 3)), false));
    assert_eq!(last(2, said(Some("Go on?"))), (Some((3, 3)), false));
    assert_eq!(last(1, said(None)), (Some((1, 3)), true));
    // Nobody has said that it is done.
    assert_eq!(last(2, Closing::Stopped), (Some((2, 3)), true));
    assert_eq!(last(2, Closing::Broke(Cause::Limit)), (Some((2, 3)), true));
}

#[test]
fn an_answer_in_several_lines_ends_once() {
    let text = "Go on?".to_owned();
    let question = Some(text.clone());
    let endings = vec![
        said(60),
        ended(62, Closing::Said { question }),
        ended(63, Closing::Stopped),
    ];
    let scene = Scene::new(Presence::Idle, vec![asked(0)], endings);
    assert_eq!(scene.last(), (State::YourTurn, Doing::Asked { text }));
    assert_eq!(
        states(&scene.spells()),
        [(0, State::Working), (62, State::YourTurn)]
    );
}

#[test]
fn a_new_request_forgets_a_list_that_is_done() {
    let acts = vec![planned(0, 3, None), asked(600), edited(610)];
    let scene = Scene::new(Presence::Busy, acts, vec![said(60)]).at(620);
    let spells = scene.spells();
    assert_eq!(spells[0].steps, Some((3, 3)));
    assert_eq!(spells.last().unwrap().steps, None);
}

#[test]
fn a_command_that_waits_for_a_permission_is_for_the_user() {
    let wants = (State::YourTurn, Doing::WantsPermission);
    let runs = ran("t", 60, None, End::Running, false);
    let mut scene = Scene::new(Presence::Recent, vec![asked(0), runs], vec![]);
    scene.permission = true;
    assert_eq!(scene.last(), wants);
    // Something else goes on in the background meanwhile.
    let runs = ran("t", 60, None, End::Running, true);
    let mut scene = Scene::new(Presence::Recent, vec![asked(0), runs, edited(90)], vec![]);
    scene.permission = true;
    assert_eq!(scene.last(), wants);
}

#[test]
fn what_passes_later_has_not_failed_wherever_it_runs() {
    let scene = |command: &str| {
        let mut later = ran("2", 200, Some(300), End::Done, false);
        later.what = What::ran("Again", command, false);
        let failed = ran("1", 60, Some(100), End::Failed, true);
        let acts = vec![asked(0), planned(10, 1, None), failed, later];
        Scene::new(Presence::Idle, acts, vec![said(400)])
    };
    let left = (State::Halted, Doing::Left { steps: 2 });
    assert_eq!(scene("owo-git-agent queue -- cargo test").last(), left);
    assert_eq!(scene("ls").last(), broke(Why::Unknown, "Test it"));
}

#[test]
fn a_helper_that_was_called_again_is_not_done() {
    let started = What::Started {
        title: String::new(),
        whom: Some("h".to_owned()),
        helper: true,
    };
    let acts = vec![asked(0), edited(60), asked(1800), edited(3500)];
    let mut scene = Scene::new(Presence::Recent, acts, vec![said(100)]);
    scene.call = Some(act("c", 0, Some(110), End::Failed, started));
    assert_eq!(scene.last().0, State::Working);
    scene.played.endings.push(said(3550));
    assert_eq!(scene.last(), (State::Done, Doing::Finished));
}
