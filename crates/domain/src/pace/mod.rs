//! How fast a subscription is used up, and whether it lasts until it comes
//! back. Everything is worked out from readings the program takes anyway.
//!
//! A forecast starts at the last reading and not at the present. So it stays
//! the same until there is another one, and nothing flickers.

mod outlook;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use outlook::{Outlook, Share, Why};

use crate::plan::Window;

/// Seconds that two answers about the same reset can differ.
const SAME_RESET: i64 = 5 * 60;
/// Percent. What falls by more was given back before its time.
const GIVEN_BACK: u8 = 2;
/// Seconds. Codex tells its limits many times while it works.
const OFTEN: i64 = 60;
/// Seconds. A clock that is set right, or two answers at the same time, go
/// back so far at most.
const STEP_BACK: i64 = 5 * 60;

/// How things stand, from calm to urgent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    /// Nobody can say. It is neither an alarm nor a promise.
    #[default]
    Unclear,
    Enough,
    /// Just enough.
    Tight,
    /// Used up before it comes back.
    Short,
    /// Used up.
    Empty,
}

/// One reading: seconds since 1970, and the percent that was used.
pub type Reading = (i64, u8);

/// The readings of one limit since it came back the last time.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub minutes: Option<i64>,
    pub scope: Option<String>,
    pub resets_at: Option<i64>,
    /// It was given back before its time. So the period did not begin with
    /// nothing used.
    pub broken: bool,
    /// Of equal ones in a row, only the first and the last.
    pub readings: Vec<Reading>,
    /// Kept, because it begins and ends at different points.
    pub mood: Mood,
}

impl Track {
    pub fn is_of(&self, window: &Window) -> bool {
        self.minutes == window.minutes && self.scope == window.scope
    }

    /// Whether anything has changed that is worth writing down.
    pub fn read(&mut self, window: &Window, now: i64) -> bool {
        let used = window.used.min(100);
        // A small step back is no new period: it counts as the same moment.
        let now = match self.readings.last() {
            Some((at, _)) if *at - now <= STEP_BACK => now.max(*at),
            _ => now,
        };
        if !self.goes_on(window, now) {
            *self = Track {
                minutes: window.minutes,
                scope: window.scope.clone(),
                resets_at: window.resets_at,
                ..Track::default()
            };
        }
        if self
            .readings
            .last()
            .is_some_and(|(_, before)| used + GIVEN_BACK < *before)
        {
            self.readings.clear();
            self.broken = true;
            self.mood = Mood::Unclear;
        }
        // It is a whole number, so it can seem to go down a little.
        let last = self.readings.last().copied();
        let used = last.map_or(used, |(_, before)| used.max(before));
        if last.is_some_and(|(at, before)| before == used && now - at < OFTEN) {
            return false;
        }
        let same = self
            .readings
            .iter()
            .rev()
            .take_while(|(_, before)| *before == used);
        if same.count() > 1 {
            self.readings.pop();
        }
        self.readings.push((now, used));
        self.mood = self.judge();
        true
    }

    /// Whether this is still the same period. A clock that was set back far
    /// begins a new one.
    fn goes_on(&self, window: &Window, now: i64) -> bool {
        let same = match (self.resets_at, window.resets_at) {
            (Some(old), Some(new)) => (old - new).abs() <= SAME_RESET,
            (old, new) => old == new,
        };
        same && self.is_of(window) && self.readings.last().is_none_or(|(at, _)| *at <= now)
    }
}
