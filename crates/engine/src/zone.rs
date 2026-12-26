//! Finds the clock of the user by the name of their time zone (ADR-0075).

use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use owo_git_domain::zone::Zone;

use crate::error::{EngineError, Result};

/// The longest name there is has 32 letters.
const MOST_LETTERS: usize = 64;

/// `name` is such as `Europe/Berlin`. Without one, or if this computer does not
/// know it, the clock is `minutes` ahead of UTC the whole year, as it is now.
pub fn zone(name: Option<&str>, minutes: i64) -> Result<Zone> {
    if !(-24 * 60..=24 * 60).contains(&minutes) {
        return Err(EngineError::new("bad_request", "offset"));
    }
    let named = name.and_then(find);
    Ok(named.unwrap_or_else(|| Zone::fixed(minutes)))
}

fn find(name: &str) -> Option<Zone> {
    if name.len() > MOST_LETTERS {
        return None;
    }
    let zone = TimeZone::get(name)
        .inspect_err(|error| tracing::debug!(%error, "time zone not known"))
        .ok()?;
    let first = Timestamp::UNIX_EPOCH;
    // The rules go on for ever, and nothing was used in the future.
    let last = Timestamp::now().checked_add(48.hours()).ok()?;
    let changes = zone.following(first);
    let changes = changes.take_while(|change| change.timestamp() <= last);
    let changes = changes.map(|change| {
        let ahead = i64::from(change.offset().seconds());
        (change.timestamp().as_second(), ahead)
    });
    let ahead = i64::from(zone.to_offset(first).seconds());
    Some(Zone::new(ahead, changes))
}

#[cfg(test)]
mod tests {
    use owo_git_domain::time::seconds;

    use super::*;

    #[test]
    fn a_name_knows_summer_and_winter() {
        // Half past midnight in Berlin on the first of the month.
        let summer = seconds("2026-06-30T22:30:00Z").unwrap();
        let winter = seconds("2025-12-31T23:30:00Z").unwrap();
        for minutes in [60, 120] {
            let berlin = zone(Some("Europe/Berlin"), minutes).unwrap();
            assert_eq!(berlin.day(summer), "2026-07-01");
            assert_eq!(berlin.day(winter), "2026-01-01");
        }
        // South of the equator, it is the other way round.
        let sydney = zone(Some("Australia/Sydney"), 0).unwrap();
        let day = |text: &str| sydney.day(seconds(text).unwrap());
        assert_eq!(day("2026-07-01T13:30:00Z"), "2026-07-01");
        assert_eq!(day("2026-01-01T13:30:00Z"), "2026-01-02");
    }

    #[test]
    fn without_a_known_name_the_distance_counts() {
        let long = "x".repeat(5000);
        for name in [
            None,
            Some(""),
            Some("Nowhere/Land"),
            Some("../../etc/passwd"),
            Some(&*long),
        ] {
            assert_eq!(zone(name, 60).unwrap(), Zone::fixed(60), "{name:?}");
        }
        for wrong in [9999, -1441, i64::MIN] {
            assert_eq!(
                zone(Some("Europe/Berlin"), wrong).unwrap_err().code,
                "bad_request"
            );
        }
    }
}
