//! The clock of the user. In many places it is changed twice a year, so what
//! happened on a day has to be told by the clock of that day, and not by the
//! one of today (ADR-0075). Where the changes are known from is decided outside.

use crate::time::rfc3339;

const DAY: i64 = 86_400;

/// How far a clock is ahead of UTC, at any moment. Without anything known, it is
/// the one of UTC itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Zone {
    /// From which moment on it has been so many seconds ahead, in order of time.
    /// The first one also counts for everything before.
    changes: Vec<(i64, i64)>,
}

impl Zone {
    /// The same all the time. Behind UTC, it is less than nothing.
    pub fn fixed(minutes: i64) -> Self {
        Zone::new(minutes * 60, [])
    }

    /// `first` is how many seconds it was ahead at first, and `changes` since
    /// when it has been otherwise.
    pub fn new(first: i64, changes: impl IntoIterator<Item = (i64, i64)>) -> Self {
        let mut all = vec![(i64::MIN, first)];
        all.extend(changes);
        all.sort_by_key(|(from, _)| *from);
        Zone { changes: all }
    }

    /// Seconds.
    fn ahead(&self, at: i64) -> i64 {
        let later = self.changes.partition_point(|(from, _)| *from <= at);
        let now = later.checked_sub(1).and_then(|now| self.changes.get(now));
        now.map_or(0, |(_, ahead)| *ahead)
    }

    /// The day of a moment, such as `2026-12-24`.
    pub fn day(&self, at: i64) -> String {
        rfc3339(self.midnight(at))[..10].to_owned()
    }

    /// The same as the moment at which that day begins in London, in winter. Such
    /// days are 24 hours apart, so they can be counted.
    pub fn midnight(&self, at: i64) -> i64 {
        (at + self.ahead(at)).div_euclid(DAY) * DAY
    }

    /// When a day begins for the user, by what `midnight` says of it. That can be
    /// at one o'clock: some places change their clock at midnight.
    pub fn begins(&self, midnight: i64) -> i64 {
        let ends = self.changes.iter().skip(1).map(|(from, _)| *from);
        let ends = ends.chain([i64::MAX]);
        let mut spans = self.changes.iter().zip(ends);
        let begins = spans.find_map(|((from, ahead), end)| {
            let begins = (midnight - ahead).max(*from);
            (begins < end).then_some(begins)
        });
        begins.unwrap_or(midnight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::{day_start, seconds};

    const HOUR: i64 = 3600;

    fn at(text: &str) -> i64 {
        seconds(text).unwrap()
    }

    /// Two hours ahead in summer, and one in winter.
    fn berlin() -> Zone {
        let changes = [
            ("2026-03-29T01:00:00Z", 2 * HOUR),
            ("2026-10-25T01:00:00Z", HOUR),
        ];
        Zone::new(HOUR, changes.map(|(from, ahead)| (at(from), ahead)))
    }

    #[test]
    fn every_moment_has_the_day_of_its_own_clock() {
        let zone = berlin();
        for (moment, day) in [
            // Half past midnight, in summer and in winter.
            ("2026-06-30T22:30:00Z", "2026-07-01"),
            ("2026-06-30T21:59:59Z", "2026-06-30"),
            ("2026-12-23T23:30:00Z", "2026-12-24"),
            ("2026-12-23T22:30:00Z", "2026-12-23"),
            ("1999-12-31T23:00:00Z", "2000-01-01"),
        ] {
            assert_eq!(zone.day(at(moment)), day, "{moment}");
        }
        assert_eq!(
            Zone::default().day(at("2026-06-30T23:30:00Z")),
            "2026-06-30"
        );
        assert_eq!(
            Zone::fixed(-300).day(at("2026-07-01T04:59:00Z")),
            "2026-06-30"
        );
    }

    #[test]
    fn a_day_can_be_longer_or_shorter() {
        let zone = berlin();
        let hours = |day: &str| {
            let midnight = day_start(day).unwrap();
            (zone.begins(midnight + DAY) - zone.begins(midnight)) / HOUR
        };
        assert_eq!(hours("2026-03-29"), 23);
        assert_eq!(hours("2026-07-01"), 24);
        assert_eq!(hours("2026-10-25"), 25);
        assert_eq!(
            zone.begins(day_start("2026-07-01").unwrap()),
            at("2026-06-30T22:00:00Z")
        );
    }

    #[test]
    fn days_neither_overlap_nor_leave_a_gap() {
        // At midnight, the clock goes on at one o'clock, or once more at eleven
        // in the evening. Both happened in Brazil.
        let odd = [
            ("2018-02-18T02:00:00Z", -3 * HOUR),
            ("2018-11-04T03:00:00Z", -2 * HOUR),
        ];
        let brazil = Zone::new(-2 * HOUR, odd.map(|(from, ahead)| (at(from), ahead)));
        for (zone, year) in [(berlin(), "2026"), (brazil, "2018")] {
            let first = day_start(&format!("{year}-01-02")).unwrap();
            for midnight in (0..360).map(|day| first + day * DAY) {
                let begins = zone.begins(midnight);
                let day = &rfc3339(midnight)[..10];
                assert_eq!(zone.day(begins), day);
                assert_eq!(zone.midnight(begins), midnight);
                assert_ne!(zone.day(begins - 1), day);
            }
        }
    }
}
