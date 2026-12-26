//! What goes on beside an actor, each with its own result, and how long the
//! same command usually takes. Commands in the line are here in any case.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Serialize;

use super::stays::Stay;
use crate::time::seconds;
use crate::work::category::Category;
use crate::work::{Act, End, What};

/// A command that passed fewer times says nothing about the next time.
const LEAST: usize = 2;
/// Before somebody is told that it takes unusually long, more has to be known.
const LEAST_FOR_ALARM: usize = 3;
/// It may take so many times the longest, and so many seconds more.
const MANY_TIMES: i64 = 2;
const MUCH_LONGER: i64 = 600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    pub id: String,
    /// What the agent says about it. Empty if it says nothing.
    pub name: String,
    /// `None` for a helper.
    pub category: Option<Category>,
    pub from: i64,
    pub to: Option<i64>,
    pub end: End,
    /// `false` for a command that the agent waits for itself. It is only in
    /// here because it was in the line.
    pub beside: bool,
    /// It waited in the line of this program, from and until.
    pub line: Option<(i64, Option<i64>)>,
    /// Seconds it usually takes once it runs.
    pub usual: Option<i64>,
    /// The helper that does it, if there is one.
    pub helper: Option<String>,
    /// From here on it takes much longer than ever before.
    #[serde(skip)]
    pub is_long_from: Option<i64>,
}

/// How long the commands took that passed, by what they are.
#[derive(Debug, Default)]
pub struct Habits<'a>(BTreeMap<&'a str, Vec<i64>>);

impl<'a> Habits<'a> {
    pub fn new(acts: impl Iterator<Item = &'a Act>, stays: &BTreeMap<String, Stay>) -> Self {
        let mut known: BTreeMap<&str, Vec<i64>> = BTreeMap::new();
        for act in acts.filter(|act| act.end == End::Done) {
            let (Some(command), Some(from)) = (command_of(&act.what), seconds(&act.from)) else {
                continue;
            };
            let Some(to) = act.to.as_deref().and_then(seconds) else {
                continue;
            };
            let from = begin(from, stays.get(&act.id)).unwrap_or(from);
            known.entry(command).or_default().push((to - from).max(0));
        }
        for times in known.values_mut() {
            times.sort_unstable();
        }
        Habits(known)
    }

    /// The one in the middle.
    fn usual(&self, what: &What) -> Option<i64> {
        let times = self.0.get(command_of(what)?)?;
        (times.len() >= LEAST).then(|| times[(times.len() - 1) / 2])
    }

    fn alarm(&self, what: &What) -> Option<i64> {
        let times = self.0.get(command_of(what)?)?;
        let longest = times.last().filter(|_| times.len() >= LEAST_FOR_ALARM)?;
        Some((longest * MANY_TIMES).max(longest + MUCH_LONGER))
    }
}

/// A command that is meant to run for ever has no usual time, and neither has
/// one that waits for others.
fn command_of(what: &What) -> Option<&str> {
    match what {
        What::Ran {
            command, category, ..
        } if !command.is_empty() && !matches!(category, Category::Service | Category::Wait) => {
            Some(command)
        }
        _ => None,
    }
}

/// When it had its turn. `None` if it still waits.
fn begin(from: i64, stay: Option<&Stay>) -> Option<i64> {
    match stay {
        None => Some(from),
        Some(stay) => stay.to,
    }
}

/// In the order in which they began.
pub fn items(acts: &[Arc<Act>], stays: &BTreeMap<String, Stay>, habits: &Habits) -> Vec<Item> {
    let item = |act: &Arc<Act>| {
        let stay = stays.get(&act.id);
        let beside = act.what.is_beside();
        if !beside && stay.is_none() {
            return None;
        }
        let (name, category, helper) = match &act.what {
            What::Ran { note, category, .. } => (note.clone(), Some(*category), None),
            What::Started { title, whom, .. } => (title.clone(), None, whom.clone()),
            _ => return None,
        };
        let from = seconds(&act.from)?;
        let began = begin(from, stay);
        let alarm = habits.alarm(&act.what).filter(|_| beside).zip(began);
        Some(Item {
            id: act.id.clone(),
            name,
            category,
            from,
            to: act.to.as_deref().and_then(seconds),
            end: act.end,
            beside,
            line: stay.map(|stay| (stay.from, stay.to)),
            usual: habits.usual(&act.what),
            helper,
            is_long_from: alarm.map(|(alarm, began)| began + alarm),
        })
    };
    acts.iter().filter_map(item).collect()
}

/// It runs as long as somebody lets it, so nobody waits for its end.
pub(super) fn is_service(what: &What) -> bool {
    let category = match what {
        What::Ran { category, .. } => Some(category),
        _ => None,
    };
    category == Some(&Category::Service)
}
