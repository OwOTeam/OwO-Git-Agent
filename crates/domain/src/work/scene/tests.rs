use super::super::names::Letter;
use super::super::presence::Open;
use super::super::record::{Log, apart};
use super::super::tests::act;
use super::*;
use crate::board::Agent;

const BRIEF: &str = "Sort the list of customers by their last order, and write the tests first.";
const NEWS: &str = "The list is sorted now. Two of the tests still fail, and I look at them.";

fn record(id: &str, active_at: &str, acts: Vec<Act>) -> Record {
    Record {
        agent: Agent::Claude,
        id: id.to_owned(),
        title: id.to_owned(),
        folder: "/p".to_owned(),
        helps: None,
        open: Some(Open::Busy),
        since: None,
        answers: BTreeSet::new(),
        log: Arc::new(Log {
            began_at: "2026-12-25T10:00:00Z".to_owned(),
            active_at: active_at.to_owned(),
            acts: acts.into_iter().map(Arc::new).collect(),
            ..Log::default()
        }),
        before: Vec::new(),
        copied_until: String::new(),
    }
}

fn log(record: &mut Record) -> &mut Log {
    Arc::make_mut(&mut record.log)
}

fn started(id: &str, whom: Option<&str>) -> Act {
    let what = super::super::tests::started(whom, false);
    act(id, "2026-12-25T10:00:01Z", what)
}

fn told(id: &str, to: &str) -> Act {
    let whom = Some(to.to_owned());
    act(id, "2026-12-25T10:00:02Z", What::Told { whom })
}

fn of<'a>(scene: &'a [Played], id: &str) -> &'a Played {
    scene.iter().find(|one| one.actor.id == id).unwrap()
}

fn target(act: &Arc<Act>) -> Option<&str> {
    act.what.whom()
}

#[test]
fn a_started_conversation_is_tied_to_its_parent() {
    let mut lead = record(
        "lead",
        "3",
        vec![started("c1", None), told("c2", "local_b")],
    );
    log(&mut lead).dispatches.push(Dispatch {
        id: "c1".to_owned(),
        actor: "lead".to_owned(),
        at: "2026-12-25T09:59:00Z".to_owned(),
        instructions: BRIEF.to_owned(),
    });
    log(&mut lead)
        .started
        .insert("c1".to_owned(), "local_b".to_owned());
    let letter = |actor: &str, other: &str| Letter {
        actor: actor.to_owned(),
        other: other.to_owned(),
        text: NEWS.to_owned(),
    };
    let by = Some("local_b".to_owned());
    let asked = act("c4", "2026-12-25T10:00:03Z", What::Asked { by });
    log(&mut lead).acts.push(Arc::new(asked));
    log(&mut lead).received.push(letter("lead", "local_b"));
    let mut child = record(
        "child",
        "4",
        vec![told("c3", "local_a"), told("c5", "nobody")],
    );
    log(&mut child).opening = format!("From another session:\n{BRIEF}");
    log(&mut child).sent.push(letter("child", "local_a"));

    let scene = scene(&[lead, child], &[], 0);
    // Whoever was active last comes first.
    assert_eq!(scene[0].actor.id, "child");
    let parent = scene[0].actor.parent.as_ref().unwrap();
    assert_eq!((&parent.actor[..], parent.how), ("lead", How::Instructions));
    let lead: Vec<_> = of(&scene, "lead").acts.iter().map(target).collect();
    assert_eq!(lead, [Some("child"); 3]);
    let child: Vec<_> = scene[0].acts.iter().map(target).collect();
    assert_eq!(child, [Some("lead"), None]);
}

#[test]
fn a_proposal_started_nothing() {
    let mut lead = record("lead", "3", vec![started("c1", None), started("c2", None)]);
    for id in ["c1", "c2"] {
        log(&mut lead).dispatches.push(Dispatch {
            id: id.to_owned(),
            actor: "lead".to_owned(),
            at: "1".to_owned(),
            instructions: BRIEF.to_owned(),
        });
    }
    // The second one began, but its record is not here.
    log(&mut lead)
        .started
        .insert("c2".to_owned(), "local_x".to_owned());
    let scene = scene(&[lead], &[], 0);
    let acts = &scene[0].acts;
    assert!(matches!(acts[0].what, What::Other { .. }));
    assert!(matches!(acts[1].what, What::Started { .. }));
}

#[test]
fn a_helper_runs_as_long_as_its_call() {
    let ended = Act {
        end: End::Done,
        ..started("c2", Some("h2"))
    };
    // The id of the third one is not known before it is done.
    let acts = vec![started("c1", Some("h1")), ended, started("c3", None)];
    let mut talk = record("talk", "3", acts);
    log(&mut talk).helpers.push(Dispatch {
        id: "c3".to_owned(),
        actor: "talk".to_owned(),
        at: "2026-12-25T09:59:00Z".to_owned(),
        instructions: BRIEF.to_owned(),
    });
    let helper = |id: &str| Record {
        helps: Some("talk".to_owned()),
        open: None,
        ..record(id, "2", Vec::new())
    };
    let mut third = helper("talk:h3");
    log(&mut third).opening = BRIEF.to_owned();
    let scene = scene(&[helper("talk:h1"), helper("talk:h2"), third, talk], &[], 0);
    assert_eq!(of(&scene, "talk:h3").actor.presence, Presence::Busy);
    let (first, second) = (of(&scene, "talk:h1"), of(&scene, "talk:h2"));
    assert_eq!(first.actor.presence, Presence::Busy);
    assert_eq!(second.actor.presence, Presence::Quiet);
    assert_eq!(
        (first.end, second.end),
        (Some(End::Running), Some(End::Done))
    );
    assert_eq!(of(&scene, "talk").end, None);
    let parent = first.actor.parent.as_ref().unwrap();
    assert_eq!((&parent.actor[..], parent.how), ("talk", How::Helper));
    assert_eq!(target(&of(&scene, "talk").acts[0]), Some("talk:h1"));
}

#[test]
fn a_helper_that_was_called_again_ends_with_its_program() {
    let at = |minute: u8| format!("2026-12-25T10:{minute:02}:00Z");
    let mut call = started("c1", Some("h1"));
    (call.end, call.to) = (End::Done, Some(at(5)));
    let watch = What::ran("Wait", "sleep 900", true);
    let watch = act("w", &at(8), watch);
    // Somebody wrote to it, so it worked on after its call.
    let edit = act("e", &at(9), What::Asked { by: None });
    let mut helper = record("talk:h1", &at(9), vec![edit, watch]);
    (helper.helps, helper.open) = (Some("talk".to_owned()), None);
    let now = seconds(&at(20)).unwrap();
    let state = |since: Option<String>| {
        let mut talk = record("talk", &at(19), vec![call.clone()]);
        talk.since = since.and_then(|since| seconds(&since));
        let scene = scene(&[helper.clone(), talk], &[], now);
        let helper = of(&scene, "talk:h1");
        let watch = helper.acts.iter().find(|act| act.id == "w").unwrap();
        (helper.actor.presence, watch.end)
    };
    assert_eq!(state(None), (Presence::Recent, End::Running));
    assert_eq!(state(Some(at(1))), (Presence::Recent, End::Running));
    assert_eq!(state(Some(at(15))), (Presence::Quiet, End::Unclear));
}

#[test]
fn a_copy_shows_only_what_is_its_own() {
    let edit = |id: &str, second: u8| {
        let path = "/p/src/a.rs".to_owned();
        let at = format!("2026-12-25T10:00:0{second}Z");
        act(id, &at, What::Edited { folder: None, path })
    };
    let asked = act("q", "2026-12-25T10:00:01Z", What::Asked { by: None });
    let mut first = record("first", "1", vec![edit("a", 1), edit("b", 2)]);
    let mut second = record(
        "second",
        "2",
        vec![asked, edit("a", 1), edit("b", 2), edit("c", 3)],
    );
    first.answers = ["a", "b"].map(str::to_owned).into();
    second.answers = ["a", "b", "c"].map(str::to_owned).into();
    let scene = scene(&[first, second], &[PathBuf::from("/p")], 0);
    let ids = |id| {
        let acts = of(&scene, id).acts.iter();
        acts.map(|act| &act.id[..]).collect::<Vec<_>>()
    };
    assert_eq!((ids("first"), ids("second")), (vec!["a", "b"], vec!["c"]));
    let own = &of(&scene, "second").acts[0];
    assert_eq!(&own.actor[..], "second");
    let place = What::Edited {
        folder: Some("/p".to_owned()),
        path: "src/a.rs".to_owned(),
    };
    assert_eq!(own.what, place);
}

#[test]
fn only_what_says_something_else_here_is_copied() {
    let at = "2026-12-25T10:00:02Z";
    let model = "opus".to_owned();
    let path = "/p/src/a.rs".to_owned();
    let acts = vec![
        act("m", at, What::Answered { model }),
        act("q", at, What::Asked { by: None }),
        act("e", at, What::Edited { folder: None, path }),
        told("t", "other"),
        told("n", "nobody"),
    ];
    let records = [record("a", "2", acts), record("other", "1", Vec::new())];
    let roots = [PathBuf::from("/p")];
    let before = apart(&records);
    let first = scene(&records, &roots, 0);
    // Whoever asks next finds what was read, and gets the same answer.
    assert_eq!(records, before[..]);
    assert_eq!(scene(&records, &roots, 0), first);
    assert_eq!(scene(&before, &roots, 0), first);

    let is_shared = |id: &str| {
        let is_it = |act: &&Arc<Act>| act.id == id;
        let read = records[0].log.acts.iter().find(is_it).unwrap();
        let shown = of(&first, "a").acts.iter().find(is_it).unwrap();
        Arc::ptr_eq(read, shown)
    };
    assert_eq!(["m", "q", "t"].map(is_shared), [true; 3]);
    assert_eq!(["e", "n"].map(is_shared), [false; 2]);
}
