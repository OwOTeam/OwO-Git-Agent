//! Which state follows from the records. The table is in the design (5.93), and
//! the first line that fits counts.

use super::doing::doing;
use super::items::is_service;
use super::turns::{Turn, turns};
use super::{Doing, LOST, SILENT, Seat, Spell, State, Why};
use crate::board::trash::Cause;
use crate::time::seconds;
use crate::work::presence::Presence;
use crate::work::record::Closing;
use crate::work::{Act, End, What};

/// So many seconds an action has to last to be kept once it is over. The time
/// line could not show it anyway.
const SHORT: i64 = 60;

/// The task list at one moment.
type Plan = Option<(usize, usize, Option<String>)>;

/// Everything one actor did, without a gap from its first sign of life on.
pub fn spells(seat: &Seat) -> Vec<Spell> {
    let turns = turns(seat);
    let mut made = Making {
        seat,
        plan: None,
        spells: Vec::new(),
        signs: Signs::default(),
    };
    for (at, turn) in turns.iter().enumerate() {
        let next = turns.get(at + 1).map(|next| next.from);
        // A list that is done belongs to what was wanted before.
        if made.plan.as_ref().is_some_and(is_finished) {
            made.plan = None;
        }
        made.work(turn, next);
        if let Some((from, how)) = &turn.to {
            made.rest(turn, *from, how, next);
        }
    }
    thinned(made.spells)
}

struct Making<'a> {
    seat: &'a Seat<'a>,
    plan: Plan,
    spells: Vec<Spell>,
    signs: Signs,
}

/// What was heard of it last. The acts are followed in the order of time.
#[derive(Default)]
struct Signs {
    latest: i64,
    /// Something runs beside it and will end some time.
    beside: bool,
    /// It waits for a command or a helper, which can take long. Any other tool
    /// has its result at once, unless somebody has to allow it first.
    here: bool,
}

impl Signs {
    fn follow(&mut self, act: &Act, from: i64) {
        self.latest = self.latest.max(from);
        if is_service(&act.what) {
            return;
        }
        if act.end == End::Running {
            match &act.what {
                what if what.is_beside() => self.beside = true,
                What::Ran { .. } | What::Started { .. } => self.here = true,
                _ => {}
            }
        }
        let to = act.to.as_deref().and_then(seconds);
        self.latest = self.latest.max(to.unwrap_or(from));
    }

    /// `None` as long as something runs.
    fn last(&self) -> Option<i64> {
        (!self.beside && !self.here).then_some(self.latest)
    }
}

impl Making<'_> {
    /// Whether nothing goes on now before the user allows it.
    fn asks(&self) -> bool {
        self.seat.wants_permission || self.seat.presence == Presence::Asks
    }

    fn add(&mut self, from: i64, to: Option<i64>, state: State, doing: Doing) {
        // Nothing lasts for less than a second, except what goes on.
        if to.is_some_and(|to| to <= from) {
            return;
        }
        let (step, steps) = match &self.plan {
            Some((done, all, step)) => (step.clone(), Some((*done, *all))),
            None => (None, None),
        };
        self.spells.push(Spell {
            from,
            to,
            state,
            doing,
            step,
            steps,
        });
    }

    /// From its first act until it comes to rest.
    fn work(&mut self, turn: &Turn, next: Option<i64>) {
        let end = turn.to.as_ref().map(|(at, _)| *at).or(next);
        let mut now = Doing::Thinks;
        self.signs.here = false;
        for (at, act) in turn.acts.iter().enumerate() {
            let from = seconds(&act.from).unwrap_or(turn.from);
            let until = turn.acts.get(at + 1).and_then(|next| seconds(&next.from));
            let until = until.or(end);
            if let What::Planned { done, all, step } = &act.what {
                self.plan = Some((*done, *all, step.clone()));
            }
            now = doing(&act.what).unwrap_or(now);
            self.signs.follow(act, from);
            if let What::Questioned { text } = &act.what {
                let asks = match text.is_empty() {
                    true => Doing::ShowsPlan,
                    false => Doing::Asks { text: text.clone() },
                };
                if act.end == End::Running {
                    // Whatever else it does, it cannot end without an answer.
                    return self.add(from, end, State::YourTurn, asks);
                }
                if let Some(to) = act.to.as_deref().and_then(seconds) {
                    let to = until.map_or(to, |until| until.min(to));
                    self.add(from, Some(to), State::YourTurn, asks);
                    self.go_on(to, until, &now);
                    continue;
                }
            }
            match self.in_line(act, until) {
                Some((until, queues)) if until.is_none_or(|until| until > from) => {
                    self.add(from, until, State::InLine, queues);
                    if let Some(had_turn) = until {
                        self.go_on(had_turn, end_of(turn, at, end), &now);
                    }
                }
                _ => self.go_on(from, until, &now),
            }
        }
    }

    /// How long a command that it waits for was in the line.
    fn in_line(&self, act: &Act, until: Option<i64>) -> Option<(Option<i64>, Doing)> {
        let stay = self.seat.stays.get(&act.id)?;
        let What::Ran { note, category, .. } = &act.what else {
            return None;
        };
        if act.what.is_beside() {
            return None;
        }
        let queues = Doing::Queues {
            note: note.clone(),
            category: *category,
        };
        Some((stay.to.into_iter().chain(until).min(), queues))
    }

    /// Works on, until too much time has passed without a sign of life.
    fn go_on(&mut self, from: i64, until: Option<i64>, now: &Doing) {
        let seat = self.seat;
        let is_last = until.is_none();
        // First of all: a command has already begun when it waits for the user.
        if is_last && self.asks() {
            return self.add(from, None, State::YourTurn, Doing::WantsPermission);
        }
        let Some(since) = self.signs.last() else {
            return self.add(from, until, State::Working, now.clone());
        };
        if is_last && seat.presence == Presence::Quiet {
            self.add(from, Some(since), State::Working, now.clone());
            return self.add(from.max(since), None, State::Unclear, Doing::CutOff);
        }
        let over = until.unwrap_or(seat.now);
        let (silent, lost) = (since + SILENT, since + LOST);
        if over <= silent {
            return self.add(from, until, State::Working, now.clone());
        }
        self.add(from, Some(silent), State::Working, now.clone());
        let doing = Doing::Silent { since };
        // As long as it says of itself that it is busy, that is what counts.
        let is_busy = is_last && seat.presence == Presence::Busy;
        if over <= lost || is_busy {
            return self.add(silent.max(from), until, State::Working, doing);
        }
        self.add(silent.max(from), Some(lost), State::Working, doing.clone());
        self.add(lost.max(from), until, State::Unclear, doing);
    }

    /// From its last words until it goes on.
    fn rest(&mut self, turn: &Turn, from: i64, how: &Closing, next: Option<i64>) {
        let over = next.unwrap_or(self.seat.now);
        let beside: Vec<&Act> = beside(self.seat).collect();
        // Something ends, and from then on it is another picture.
        let ends = beside.iter().filter_map(|act| act.to.as_deref());
        let ends = ends.filter_map(seconds);
        let turns = self.seat.stays.values().filter_map(|stay| stay.to);
        let mut cuts: Vec<i64> = ends
            .chain(turns)
            .filter(|at| (from..over).contains(at))
            .collect();
        cuts.push(from);
        cuts.sort_unstable();
        cuts.dedup();
        for (at, start) in cuts.iter().enumerate() {
            let end = cuts.get(at + 1).copied().or(next);
            // One of its helpers can ask, after it has said its own words.
            if end.is_none() && self.seat.presence == Presence::Asks {
                self.add(*start, None, State::YourTurn, Doing::WantsPermission);
                continue;
            }
            let (state, doing) = match self.waits(&beside, *start) {
                Some(waits) => waits,
                None => self.verdict(turn, from, how, *start, end.is_none()),
            };
            self.add(*start, end, state, doing);
        }
    }

    /// What it waits for at this moment, if there is something.
    fn waits(&self, beside: &[&Act], at: i64) -> Option<(State, Doing)> {
        let goes_on = |act: &&&Act| {
            let to = act.to.as_deref().and_then(seconds);
            let begun = seconds(&act.from).is_some_and(|from| from <= at);
            begun && (act.end == End::Running || to.is_some_and(|to| to > at))
        };
        let going: Vec<&&Act> = beside.iter().filter(goes_on).collect();
        let last = going.last()?;
        let is_in_line = |act: &&&Act| {
            let stay = self.seat.stays.get(&act.id);
            stay.is_some_and(|stay| stay.to.is_none_or(|to| to > at))
        };
        let (note, category) = match &last.what {
            What::Ran { note, category, .. } => (note, Some(*category)),
            What::Started { title, .. } => (title, None),
            _ => return None,
        };
        let note = note.clone();
        if let Some(category) = category
            && going.iter().all(is_in_line)
        {
            return Some((State::InLine, Doing::Queues { note, category }));
        }
        let count = going.len();
        let doing = Doing::WaitsFor {
            note,
            category,
            count,
        };
        Some((State::Working, doing))
    }

    /// It rests, and nothing goes on beside it.
    fn verdict(
        &self,
        turn: &Turn,
        rests_from: i64,
        how: &Closing,
        at: i64,
        is_last: bool,
    ) -> (State, Doing) {
        let broke = |why: Why, what: &str| {
            let what = what.to_owned();
            (State::Failed, Doing::Broke { why, what })
        };
        let question = match how {
            Closing::Broke(Cause::Limit) => return broke(Why::Limit, ""),
            Closing::Broke(Cause::Login) => return broke(Why::Login, ""),
            Closing::Broke(_) => return broke(Why::Service, ""),
            Closing::Stopped => return (State::Halted, Doing::Stopped),
            Closing::Said { question } => question,
        };
        // What came of the call says nothing about what it was asked for later.
        let call = self.seat.call.filter(|call| {
            let to = call.to.as_deref().and_then(seconds);
            to.is_some_and(|to| to >= turn.from)
        });
        if call.is_some_and(|call| call.end == End::Failed) && is_last {
            return broke(Why::Unknown, "");
        }
        let is_marked = self.seat.is_marked_done && is_last;
        let left = self.plan.as_ref().map_or(0, left);
        if let Some(failed) = self.failed(turn, at).filter(|_| !is_marked) {
            let ended = failed.to.as_deref().and_then(seconds).unwrap_or(at);
            if left > 0 || ended >= rests_from {
                let stay = self.seat.stays.get(&failed.id);
                let is_full = stay.is_some_and(|stay| stay.is_full)
                    || self.seat.played.full.contains(&failed.id);
                let why = if is_full { Why::Space } else { Why::Unknown };
                return broke(why, name_of(&failed.what));
            }
        }
        match question {
            Some(text) if !is_marked => (State::Halted, Doing::Asked { text: text.clone() }),
            _ if left > 0 && !is_marked => (State::Halted, Doing::Left { steps: left }),
            _ => (State::Done, Doing::Finished),
        }
    }

    /// What ended last beside it since the turn began, if it failed and the same
    /// command did not pass later, beside it or not.
    fn failed(&self, turn: &Turn, at: i64) -> Option<&Act> {
        let end = |act: &Act| act.to.as_deref().and_then(seconds);
        let over = beside(self.seat).filter(|act| {
            let ended = end(act);
            ended.is_some_and(|ended| (turn.from..=at).contains(&ended))
        });
        let last = over.max_by_key(|act| end(act))?;
        let command = |act: &Act| match &act.what {
            What::Ran { command, .. } if !command.is_empty() => Some(command.clone()),
            _ => None,
        };
        let failed = command(last);
        let mut later = self.seat.played.acts.iter().filter(|act| {
            let passed = act.end == End::Done && end(act) <= Some(at);
            passed && end(act) >= end(last)
        });
        let is_repaired = failed.is_some() && later.any(|act| command(act) == failed);
        (last.end == End::Failed && !is_repaired).then_some(last)
    }
}

/// Everything that goes on beside it and will end.
fn beside<'a>(seat: &Seat<'a>) -> impl Iterator<Item = &'a Act> {
    let acts = seat.played.acts.iter();
    acts.filter(|act| act.what.is_beside() && !is_service(&act.what))
}

/// When the act after this one begins, or the turn ends.
fn end_of(turn: &Turn, at: usize, end: Option<i64>) -> Option<i64> {
    let next = turn.acts.get(at + 1);
    next.and_then(|next| seconds(&next.from)).or(end)
}

fn name_of(what: &What) -> &str {
    match what {
        What::Ran { note, .. } => note,
        What::Started { title, .. } => title,
        _ => "",
    }
}

/// Agents leave the last step open when they finish.
fn left((done, all, step): &(usize, usize, Option<String>)) -> usize {
    match all.saturating_sub(*done) {
        1 if step.is_some() => 0,
        left => left,
    }
}

fn is_finished(plan: &(usize, usize, Option<String>)) -> bool {
    left(plan) == 0
}

/// Joins what is the same, and leaves out what was over in a moment. What goes
/// on is always kept.
fn thinned(spells: Vec<Spell>) -> Vec<Spell> {
    let mut kept: Vec<Spell> = Vec::new();
    for spell in spells {
        let Some(last) = kept.last_mut() else {
            kept.push(spell);
            continue;
        };
        let same =
            last.state == spell.state && last.step == spell.step && last.steps == spell.steps;
        let length = |one: &Spell| one.to.map(|to| to - one.from);
        let is_short = |one: &Spell| length(one).is_some_and(|length| length < SHORT);
        if same && (last.doing == spell.doing || is_short(last) && is_short(&spell)) {
            last.to = spell.to;
        } else {
            kept.push(spell);
        }
    }
    kept
}
