//! What a project may have used before the first record of it. Agents delete old
//! conversations, so the beginning of a project is often missing. That is never
//! nothing: it is estimated from the days on which the user committed something,
//! or it is unknown (ADR-0073).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

/// The first preview of Claude Code. Commits from before were made without it.
const AGENTS_SINCE: &str = "2025-02-24";
/// With fewer days to compare with, one long day would decide everything.
const LEAST_COMPARED: usize = 5;
/// Nothing is said about a time that is so many times longer.
const MOST_TIMES: usize = 3;

/// Days with commits of the user before the first record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Earlier {
    /// The day of the first record, such as `2026-12-01`.
    pub before: String,
    pub days: usize,
    /// `None` if there is too little to compare with.
    pub guess: Option<Guess>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Guess {
    /// Beside what was found of that time.
    pub tokens: u64,
    /// So many for each day with commits since the first record.
    pub average: u64,
    /// How many of these days there are.
    pub compared: usize,
}

/// `committed` are the days on which the user committed something, `used` all
/// tokens of each day, and `first` the day of the first record. All days are
/// written like `2026-12-24`. Returns nothing if no such day comes before.
pub fn earlier(
    committed: &BTreeSet<String>,
    used: &BTreeMap<String, u64>,
    first: &str,
    today: &str,
) -> Option<Earlier> {
    let is_before = |day: &str| AGENTS_SINCE <= day && day < first;
    // Today is not over yet.
    let is_compared = |day: &str| first <= day && day < today;
    let days = committed.iter().filter(|day| is_before(day)).count();
    if days == 0 {
        return None;
    }
    let compared = committed.iter().filter(|day| is_compared(day)).count();
    let sum = |wanted: &dyn Fn(&str) -> bool| -> u64 {
        let days = used.iter().filter(|(day, _)| wanted(day));
        days.map(|(_, tokens)| tokens).sum()
    };
    let guess = || {
        if compared < LEAST_COMPARED || days > compared * MOST_TIMES {
            return None;
        }
        let average = sum(&is_compared) / compared as u64;
        // The ledger can know something of that time.
        let tokens = (average * days as u64).saturating_sub(sum(&is_before));
        (tokens > 0).then_some(Guess {
            tokens,
            average,
            compared,
        })
    };
    Some(Earlier {
        before: first.to_owned(),
        days,
        guess: guess(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn days(month: &str, days: std::ops::RangeInclusive<u32>) -> BTreeSet<String> {
        days.map(|day| format!("{month}-{day:02}")).collect()
    }

    #[test]
    fn the_beginning_is_as_busy_as_what_came_later() {
        let mut committed = days("2026-11", 1..=4);
        committed.extend(days("2026-12", 1..=9));
        // Not every day with an answer has a commit. Today is not over yet.
        let used = [
            ("2026-12-01", 500),
            ("2026-12-06", 220),
            ("2026-12-09", 7000),
        ];
        let mut used: BTreeMap<String, u64> =
            used.map(|(day, tokens)| (day.to_owned(), tokens)).into();
        let told = |used: &BTreeMap<String, u64>| {
            earlier(&committed, used, "2026-12-01", "2026-12-09").unwrap()
        };
        let guess = Guess {
            tokens: 360,
            average: 90,
            compared: 8,
        };
        assert_eq!(
            told(&used),
            Earlier {
                before: "2026-12-01".to_owned(),
                days: 4,
                guess: Some(guess),
            }
        );
        // The ledger knows a part of it. That is in the total already.
        used.insert("2026-11-03".to_owned(), 60);
        assert_eq!(told(&used).guess.unwrap().tokens, 300);
        used.insert("2026-11-03".to_owned(), 6000);
        assert_eq!(told(&used).guess, None);
    }

    #[test]
    fn too_little_to_compare_with_is_unknown_and_not_nothing() {
        let used = BTreeMap::from([("2026-12-02".to_owned(), 1000)]);
        let told = |before: u32, after: u32| {
            let mut committed = days("2026-10", 1..=before);
            committed.extend(days("2026-12", 1..=after));
            let told = earlier(&committed, &used, "2026-12-01", "2026-12-26");
            told.map(|told| (told.days, told.guess.is_some()))
        };
        assert_eq!(told(3, 4), Some((3, false)));
        assert_eq!(told(3, 5), Some((3, true)));
        assert_eq!(told(15, 5), Some((15, true)));
        assert_eq!(told(16, 5), Some((16, false)));
        assert_eq!(told(0, 5), None);
    }

    #[test]
    fn nobody_used_an_agent_before_there_were_some() {
        let mut committed = days("2024-05", 1..=20);
        committed.extend(days("2026-12", 1..=9));
        let told = earlier(&committed, &BTreeMap::new(), "2026-12-01", "2026-12-26");
        assert_eq!(told, None);
    }
}
