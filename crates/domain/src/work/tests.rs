use super::*;

pub fn act(id: &str, from: &str, what: What) -> Act {
    Act {
        id: id.to_owned(),
        actor: "a".into(),
        from: from.to_owned(),
        to: None,
        what,
        end: End::Running,
        spent: None,
    }
}

pub fn started(whom: Option<&str>, helper: bool) -> What {
    What::Started {
        title: "Sort".to_owned(),
        whom: whom.map(str::to_owned),
        helper,
    }
}

fn ran(id: &str, background: bool) -> Act {
    let what = What::ran("Run the tests", "cargo test", background);
    act(id, "2026-12-25T10:00:00Z", what)
}

#[test]
fn one_act_in_several_records_counts_once() {
    let begun = ran("1", false);
    let ended = Act {
        to: Some("2026-12-25T10:05:00Z".to_owned()),
        end: End::Failed,
        ..begun.clone()
    };
    let (begun, ended) = (Arc::new(begun), Arc::new(ended));
    for records in [
        vec![begun.clone(), ended.clone(), begun.clone()],
        vec![ended.clone(), begun.clone()],
    ] {
        assert_eq!(
            settle(records, Presence::Busy, false),
            std::slice::from_ref(&ended)
        );
    }
    // Whoever else holds them sees what was there before.
    assert_eq!((begun.end, &begun.to), (End::Running, &None));
    // The second one says nothing new, so the first one is not copied.
    let both = settle(vec![ended.clone(), begun], Presence::Busy, false);
    assert!(Arc::ptr_eq(&both[0], &ended));
}

#[test]
fn a_second_record_adds_only_what_it_knows() {
    let spent = |output| {
        Some(Spent {
            output,
            ..Spent::default()
        })
    };
    let early = Act {
        from: "2026-12-25T09:59:00Z".to_owned(),
        to: Some("2026-12-25T10:01:00Z".to_owned()),
        end: End::Unclear,
        spent: spent(5),
        ..ran("1", false)
    };
    let late = Act {
        to: Some("2026-12-25T10:02:00Z".to_owned()),
        end: End::Done,
        spent: spent(3),
        ..ran("1", false)
    };
    let whole = Act {
        end: End::Done,
        to: late.to.clone(),
        ..early.clone()
    };
    assert_eq!(late.joined(&early), Some(whole.clone()));
    assert_eq!(whole.joined(&late), None);
    // An end that is known stays, whatever the other one says.
    let unclear = Act {
        end: End::Unclear,
        ..whole
    };
    assert_eq!(early.joined(&late), Some(unclear));
}

#[test]
fn nothing_runs_on_in_a_conversation_that_is_over() {
    let ends = |presence| {
        let acts = [ran("1", false), ran("2", true)].map(Arc::new);
        let acts = settle(acts.to_vec(), presence, false);
        acts.iter().map(|act| act.end).collect::<Vec<_>>()
    };
    assert_eq!(ends(Presence::Busy), [End::Running, End::Running]);
    // It waits for the user, so only what stands apart can still run.
    assert_eq!(ends(Presence::Idle), [End::Unclear, End::Running]);
    assert_eq!(ends(Presence::Quiet), [End::Unclear, End::Unclear]);
}

#[test]
fn nothing_outlives_its_limit_or_the_program_that_ran_it() {
    let began = seconds("2026-12-25T10:00:00Z").unwrap();
    let lost = |since: Option<i64>, limit: Option<i64>, now: i64| {
        let mut acts = [Arc::new(ran("1", true))];
        let limits = limit.map(|limit| ("1".to_owned(), limit));
        end_lost(
            &mut acts,
            since.map(|at| began + at),
            &limits.into_iter().collect(),
            began + now,
        );
        let [act] = acts;
        (act.end, act.to.clone())
    };
    let at = |text: &str| Some(format!("2026-12-25T10:{text}Z"));
    assert_eq!(lost(None, None, 90_000), (End::Running, None));
    // A watch for half an hour.
    assert_eq!(lost(None, Some(1800), 1800), (End::Running, None));
    assert_eq!(lost(None, Some(1800), 1801), (End::Done, at("30:00")));
    // The agent was started again after ten minutes, or before all that.
    assert_eq!(lost(Some(600), None, 700), (End::Unclear, at("10:00")));
    assert_eq!(lost(Some(-600), None, 700), (End::Running, None));
    let both = lost(Some(600), Some(1800), 9000);
    assert_eq!(both, (End::Unclear, at("10:00")));
    let both = lost(Some(2400), Some(1800), 9000);
    assert_eq!(both, (End::Done, at("30:00")));
}
