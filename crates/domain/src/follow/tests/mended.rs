//! What is put right later: an end that no message told, and a clock.

use std::sync::Arc;

use super::*;
use crate::time::rfc3339;
use crate::work::{Act, End, What};

fn act(id: &str, from: i64, to: Option<i64>) -> Arc<Act> {
    let at = |seconds: i64| rfc3339(T / 1000 + seconds);
    Arc::new(Act {
        id: id.to_owned(),
        actor: "a".into(),
        from: at(from),
        to: to.map(at),
        what: What::ran("", "cargo test", false),
        end: to.map_or(End::Running, |_| End::Failed),
        spent: None,
    })
}

#[test]
fn the_records_end_a_step_that_no_message_ends() {
    let wants = || Happened::Wants { deed: runs() };
    let mut live = live(&[
        (0, Happened::Asked),
        (1000, began("1", runs())),
        (1500, wants()),
        (9000, began("2", Deed::Reads)),
        (9500, ended("2")),
    ]);
    // It was refused, and Codex goes on without a word about it.
    live.settle(&who(None), &[act("1", 1, None)]);
    assert_eq!(now(&live, 20_000).0, Now::Asks { deed: runs() });
    let acts = [act("1", 1, Some(8)), act("2", 9, Some(9))];
    live.settle(&who(None), &acts);
    assert_eq!(now(&live, 20_000), (Now::Thinks, 9000));
    // Nobody knows for which step this one was, but others came later.
    let edits = || Deed::Uses {
        tool: "x".to_owned(),
    };
    live.take("shop", step(30_000, Happened::Wants { deed: edits() }));
    live.settle(&who(None), &[act("3", 31, None)]);
    assert_eq!(now(&live, 40_000).0, Now::Asks { deed: edits() });
    live.settle(&who(None), &[act("4", 35, None)]);
    assert_eq!(now(&live, 40_000).0, Now::Thinks);
}

#[test]
fn a_clock_that_was_set_back_hides_nothing_new() {
    const HOUR: i64 = 3_600_000;
    let mut live = live(&[(0, Happened::Asked), (1000, began("1", runs()))]);
    // Nobody can say what it does before something is heard of it again.
    assert!(live.seen("shop", T - HOUR).is_empty());
    live.take("shop", step(-HOUR, Happened::Asked));
    assert_eq!(now(&live, 1000 - HOUR), (Now::Thinks, -HOUR));
    live.take("shop", step(2000 - HOUR, began("2", Deed::Reads)));
    let reads = Now::Does { deed: Deed::Reads };
    assert_eq!(now(&live, 3000 - HOUR), (reads, 2000 - HOUR));
}
