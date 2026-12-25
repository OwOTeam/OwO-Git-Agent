//! When a command waited in the line of this program. The line does not say
//! which conversation a command belongs to, only when it came and how long it
//! took. So a command of an agent has to fit in time, and only one may.

use std::collections::BTreeMap;

use crate::board::Agent;
use crate::queue::{self, Run, Ticket, Who};
use crate::time::seconds;
use crate::work::{Act, End, What};

/// The clock of the record and the one of the line may differ by so much. A
/// program also needs a moment to start.
const NEAR: i64 = 5;

/// From when it came until it had its turn, in seconds since 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stay {
    pub from: i64,
    /// `None` if it still waits.
    pub to: Option<i64>,
    /// The disk was full, so it is not the fault of the command.
    pub is_full: bool,
}

/// By the act. `acts` are the commands of everybody, with their agents.
pub fn stays<'a>(
    acts: impl Iterator<Item = (Agent, &'a Act)>,
    tickets: &[Ticket],
    runs: &[Run],
) -> BTreeMap<String, Stay> {
    let acts: Vec<(Agent, &Act)> = acts.filter(|(_, act)| is_queued(act)).collect();
    let mut found: BTreeMap<String, Vec<Stay>> = BTreeMap::new();
    let mut fit = |stay: Stay, fits: &dyn Fn(Agent, &Act) -> bool| {
        let mut fitting = acts.iter().filter(|(agent, act)| {
            let began = seconds(&act.from);
            began.is_some_and(|began| (stay.from - began).abs() <= NEAR) && fits(*agent, act)
        });
        if let (Some((_, act)), None) = (fitting.next(), fitting.next()) {
            found.entry(act.id.clone()).or_default().push(stay);
        }
    };
    for ticket in tickets {
        let stay = Stay {
            from: ticket.asked_at,
            to: ticket.started_at,
            is_full: false,
        };
        fit(stay, &|agent, act| {
            let own = match ticket.who {
                Who::Claude => agent == Agent::Claude,
                Who::Codex => agent == Agent::Codex,
                Who::Terminal | Who::Check => false,
            };
            own && act.end == End::Running
        });
    }
    for run in runs {
        let began = run.at + run.waited;
        let stay = Stay {
            from: run.at,
            to: Some(began),
            is_full: run.end == queue::End::NoSpace,
        };
        fit(stay, &|_, act| {
            let ended = act.to.as_deref().and_then(seconds);
            ended.is_some_and(|ended| (began + run.took - ended).abs() <= NEAR)
        });
    }
    // Two that fit the same command say nothing about either.
    let clear = found
        .into_iter()
        .filter_map(|(act, stays)| match stays[..] {
            [stay] => Some((act, stay)),
            _ => None,
        });
    clear.collect()
}

fn is_queued(act: &Act) -> bool {
    matches!(&act.what, What::Ran { command, .. } if command.contains("queue"))
}
