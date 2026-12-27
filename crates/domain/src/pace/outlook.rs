//! What follows from the readings.

use serde::Serialize;

use super::{Mood, Reading, Track};

// Parts of a period, so that the same rules fit five hours and a week.
/// The speed is that of the last 43 minutes, or of the last day.
const RECENT: i64 = 7;
/// At the beginning, nothing can be said for 15 minutes, or for 8 hours.
const BEGINNING: i64 = 20;
/// The readings have to be this far apart: 5 minutes, or 3 hours.
const APART: i64 = 60;
/// An alarm begins when this much of the period would be without: 10 minutes,
/// or 6 hours. It ends when nothing would be.
const WITHOUT: f64 = 30.0;

// Percent.
const TIGHT_FROM: f64 = 93.0;
const TIGHT_UNTIL: f64 = 88.0;
const PRESSING: u8 = 90;
const FULL: f64 = 100.0;

/// Seconds. An alarm presses when so little time is left.
const SOON: i64 = 10 * 60;
/// Seconds after which a reading no longer says how things stand.
const STALE: i64 = 30 * 60;

/// Why nobody can say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// The period has just begun.
    New,
    /// Too few readings.
    Few,
    /// The last reading is too old.
    Stale,
    /// The provider does not say when it comes back.
    NoReset,
}

/// Percent used at the reset. More than 100 is not capped, so that a line can
/// be drawn to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Share {
    pub low: u16,
    pub about: u16,
    pub high: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outlook {
    pub mood: Mood,
    pub why: Option<Why>,
    /// An alarm that cannot wait.
    pub pressing: bool,
    /// Seconds since 1970, as all times here.
    pub starts_at: Option<i64>,
    pub resets_at: Option<i64>,
    /// Whether the period began with nothing used.
    pub from_zero: bool,
    pub readings: Vec<Reading>,
    pub at_reset: Option<Share>,
    pub runs_out_at: Option<i64>,
    /// Percent of the speed that is too much to last until the reset.
    pub cut: Option<u8>,
}

/// Percent per second.
struct Speed {
    low: f64,
    recent: f64,
    high: f64,
}

struct Ahead {
    share: Share,
    runs_out_at: Option<i64>,
    mood: Mood,
    cut: Option<u8>,
}

impl Outlook {
    /// How it turns out, in plain words for an agent.
    pub fn lasts(&self) -> &'static str {
        match self.mood {
            Mood::Enough => "enough",
            Mood::Tight => "tight",
            Mood::Short => "runs_out_early",
            Mood::Empty => "used_up",
            Mood::Unclear => "unclear",
        }
    }
}

impl Track {
    pub fn outlook(&self, now: i64) -> Outlook {
        let starts_at = self.period().map(|(start, _)| start);
        let unclear = |why, readings: &[Reading]| Outlook {
            mood: Mood::Unclear,
            why: Some(why),
            pressing: false,
            starts_at,
            resets_at: self.resets_at,
            from_zero: !self.broken,
            readings: readings.to_vec(),
            at_reset: None,
            runs_out_at: None,
            cut: None,
        };
        let Some((at, used)) = self.readings.last().copied() else {
            return unclear(Why::Few, &[]);
        };
        if self.resets_at.is_some_and(|reset| reset <= now) {
            // What was read belongs to the period before.
            return Outlook {
                starts_at: None,
                resets_at: None,
                ..unclear(Why::New, &[])
            };
        }
        if used >= 100 {
            return Outlook {
                mood: Mood::Empty,
                why: None,
                pressing: true,
                ..unclear(Why::Few, &self.readings)
            };
        }
        if now - at > STALE {
            return unclear(Why::Stale, &self.readings);
        }
        match self.ahead() {
            Err(why) => unclear(why, &self.readings),
            Ok(ahead) => {
                let soon = ahead.runs_out_at.is_some_and(|end| end - at <= SOON);
                Outlook {
                    mood: ahead.mood,
                    why: None,
                    pressing: ahead.mood == Mood::Short && (soon || used >= PRESSING),
                    at_reset: Some(ahead.share),
                    runs_out_at: ahead.runs_out_at,
                    cut: ahead.cut,
                    ..unclear(Why::Few, &self.readings)
                }
            }
        }
    }

    pub(super) fn judge(&self) -> Mood {
        match self.readings.last() {
            Some((_, 100..)) => Mood::Empty,
            _ => self.ahead().map_or(Mood::Unclear, |ahead| ahead.mood),
        }
    }

    /// From when until when it counts, if the provider says so.
    fn period(&self) -> Option<(i64, i64)> {
        let length = self
            .minutes
            .filter(|minutes| *minutes > 0)?
            .checked_mul(60)?;
        let end = self.resets_at?;
        Some((end.checked_sub(length)?, end))
    }

    fn ahead(&self) -> Result<Ahead, Why> {
        let (start, end) = self.period().ok_or(Why::NoReset)?;
        let first = self.readings.first().copied().ok_or(Why::Few)?;
        let (at, used) = self.readings.last().copied().ok_or(Why::Few)?;
        // The two do not fit together, so one of them is wrong.
        if at < start || at >= end {
            return Err(Why::NoReset);
        }
        let length = end - start;
        let base = if self.broken { first } else { (start, 0) };
        if at - base.0 < length / BEGINNING {
            return Err(Why::New);
        }
        if at - first.0 < length / APART {
            return Err(Why::Few);
        }
        let speed = self.speed(base, length);
        let left = seconds(end - at);
        let used = f64::from(used);
        let then = |speed: f64| used + speed * left;
        let about = then(speed.recent);
        let runs_out = seconds(at) + (FULL - used) / speed.recent;
        let runs_out_at = (about > FULL).then_some(runs_out);
        let without = runs_out_at.map_or(0.0, |out| seconds(end) - out);
        let was = self.mood;
        let mood = if without >= seconds(length) / WITHOUT || (without > 0.0 && was == Mood::Short)
        {
            Mood::Short
        } else if about >= TIGHT_FROM || (about >= TIGHT_UNTIL && was >= Mood::Tight) {
            Mood::Tight
        } else {
            Mood::Enough
        };
        let is_short = mood == Mood::Short;
        let too_much = 1.0 - (FULL - used) / (about - used);
        Ok(Ahead {
            share: Share {
                low: percent(then(speed.low)),
                about: percent(about),
                high: percent(then(speed.high)),
            },
            runs_out_at: runs_out_at.filter(|_| is_short).map(whole),
            mood,
            cut: is_short.then(|| in_fives(too_much)),
        })
    }

    fn speed(&self, base: Reading, length: i64) -> Speed {
        let last = self.readings.last().copied().unwrap_or(base);
        let from = (last.0 - length / RECENT).max(base.0);
        let between =
            |start: f64, since: i64| (f64::from(last.1) - start) / seconds((last.0 - since).max(1));
        let recent = between(self.used_at(from, base), from);
        let usual = between(f64::from(base.1), base.0);
        // Both ends are whole numbers, so together they can be wrong by one.
        let unsure = 1.0 / seconds((last.0 - from).max(1));
        Speed {
            low: (recent - unsure).max(0.0).min(usual),
            recent,
            high: (recent + unsure).max(usual),
        }
    }

    /// On the line through the readings.
    fn used_at(&self, moment: i64, base: Reading) -> f64 {
        let mut before = base;
        for &(at, used) in &self.readings {
            if at > moment {
                let part = seconds(moment - before.0) / seconds((at - before.0).max(1));
                return f64::from(before.1) + part * (f64::from(used) - f64::from(before.1));
            }
            before = (at, used);
        }
        f64::from(before.1)
    }
}

/// Exact for every time there is.
#[allow(clippy::cast_precision_loss)]
fn seconds(value: i64) -> f64 {
    value as f64
}

#[allow(clippy::cast_possible_truncation)]
fn whole(value: f64) -> i64 {
    value as i64
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn percent(value: f64) -> u16 {
    value.round().clamp(0.0, 999.0) as u16
}

/// As precise as such an estimate can be, and never too little.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn in_fives(part: f64) -> u8 {
    ((part * 20.0).ceil() * 5.0).clamp(5.0, 100.0) as u8
}
