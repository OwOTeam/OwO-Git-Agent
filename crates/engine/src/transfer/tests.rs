use super::*;

fn receiving(bytes: u64) -> Progress {
    Progress {
        work: Work::Receiving,
        done: 1,
        total: Some(2),
        bytes: Some(bytes),
        speed: None,
    }
}

fn peer(number: usize) -> Peer {
    Peer {
        name: format!("remote-{number}"),
        github: false,
        number,
        count: 2,
    }
}

#[test]
fn counts_what_came_from_all_remotes() {
    let transfer = Transfer::new(Kind::Fetch);
    assert_eq!(transfer.state().bytes(), None);
    transfer.meets(peer(1));
    transfer.hear(receiving(100));
    transfer.hear(receiving(300));
    transfer.meets(peer(2));
    transfer.at(Step::Connecting);
    let state = transfer.state();
    assert_eq!((state.bytes(), state.progress), (Some(300), None));
    transfer.hear(receiving(50));
    assert_eq!(transfer.state().bytes(), Some(350));
}

/// What the user reads is about one remote, and not about all of them.
#[test]
fn an_end_counts_for_the_remote_where_it_came() {
    let lost = Err(EngineError::code("git_network"));
    let end = |transfer: &Transfer, result: &Result<()>| {
        transfer.finish(result);
        let end = transfer.state().end.unwrap();
        (end.bytes, end.updated)
    };
    let begun = || {
        let transfer = Transfer::new(Kind::Fetch);
        transfer.meets(peer(1));
        transfer.hear(receiving(300));
        transfer
    };
    // The second one could not even be reached.
    let transfer = begun();
    transfer.is_updated();
    transfer.meets(peer(2));
    transfer.has_failed();
    assert_eq!(end(&transfer, &lost), (None, 1));
    // The first one broke, and the second one went well.
    let transfer = begun();
    transfer.has_failed();
    transfer.meets(peer(2));
    transfer.hear(receiving(50));
    transfer.is_updated();
    assert_eq!(end(&transfer, &lost), (Some(300), 1));
    // Stopped at the second one.
    let transfer = begun();
    transfer.is_updated();
    transfer.meets(peer(2));
    transfer.hear(receiving(50));
    assert_eq!(end(&transfer, &Err(stopped())), (Some(50), 1));
    let transfer = begun();
    transfer.is_updated();
    assert_eq!(end(&transfer, &Ok(())), (None, 1));
}

/// It cannot be told from outside when the hook begins.
#[test]
fn a_hook_is_not_taken_for_a_silent_server() {
    let transfer = Transfer::new(Kind::Push);
    transfer.connects();
    assert_eq!(transfer.state().step, Step::Connecting);
    transfer.at(Step::Hook);
    transfer.connects();
    assert_eq!(transfer.state().step, Step::Hook);
}

#[test]
fn either_stops_or_settles() {
    let transfer = Transfer::new(Kind::Pull);
    assert!(transfer.can_stop());
    assert!(transfer.settle(Step::Files).is_ok());
    assert!(!transfer.can_stop() && !transfer.stop() && transfer.go_on().is_ok());

    let transfer = Transfer::new(Kind::Pull);
    assert!(transfer.stop() && transfer.stop());
    assert_eq!(transfer.settle(Step::Files), Err(stopped()));
}

#[test]
fn submodule_updates_keep_their_position_and_cannot_be_stopped() {
    let transfer = Transfer::new(Kind::Submodule);
    assert!(!transfer.stop());
    transfer.updating(Item {
        number: 1,
        count: 5,
    });
    transfer.hear(receiving(300));
    transfer.is_updated();
    let second = Item {
        number: 2,
        count: 5,
    };
    transfer.updating(second);
    let state = transfer.state();
    assert_eq!(state.item, Some(second));
    assert_eq!(state.step, Step::Files);
    assert_eq!(state.progress, None);
    assert_eq!(state.bytes(), Some(300));
    transfer.hear(receiving(100));
    assert_eq!(transfer.state().bytes(), Some(400));
    assert!(!transfer.can_stop());
    assert!(!transfer.stop());
    transfer.finish(&Err(EngineError::code("git_network")));
    assert_eq!(transfer.state().end.unwrap().updated, 1);
}

#[test]
fn a_second_tag_batch_starts_without_delivery_information_from_the_first() {
    let transfer = Transfer::new(Kind::Tag);
    transfer.meets(peer(1));
    transfer.all_sent();
    assert_eq!(transfer.state().step, Step::Server);
    assert_eq!(transfer.handed(), Handed::All);
    transfer.meets(peer(2));
    assert_eq!(transfer.handed(), Handed::Nothing);
}

#[test]
fn says_how_it_ended() {
    let failed = |code| Err(EngineError::code(code));
    for (result, arrived, outcome) in [
        (Ok(()), false, Outcome::Done),
        (Ok(()), true, Outcome::Arrived),
        (failed("transfer_stopped"), false, Outcome::Stopped),
        (failed("push_unconfirmed"), false, Outcome::Unknown),
        (failed("git_network"), false, Outcome::Failed),
    ] {
        let transfer = Transfer::new(Kind::Push);
        if arrived {
            transfer.has_arrived();
        }
        transfer.finish(&result);
        assert_eq!(transfer.state().end.unwrap().outcome, outcome);
        assert!(!transfer.stop());
    }
}
