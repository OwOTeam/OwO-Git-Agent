//! Writes points in time as RFC 3339 in UTC. The clock itself is read outside.

/// Formats seconds since 1970, such as `2026-12-24T09:30:00Z`.
pub fn rfc3339(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let (year, month, day) = date(days);
    let (hour, minute, second) = (rest / 3600, rest % 3600 / 60, rest % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Reads the seconds Git prints. Anything else becomes 1970, which is visible
/// as wrong instead of stopping the whole list.
pub fn rfc3339_from_git(seconds: &str) -> String {
    rfc3339(seconds.trim().parse().unwrap_or(0))
}

/// The first second of a day such as `2026-12-24`, in UTC. `None` if there is
/// no such day.
pub fn day_start(text: &str) -> Option<i64> {
    let mut parts = text.splitn(3, '-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    // The opposite of `date` below.
    let shifted = if month <= 2 { year - 1 } else { year };
    let (era, year_of_era) = (shifted.div_euclid(400), shifted.rem_euclid(400));
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let start = (era * 146_097 + day_of_era - 719_468) * 86_400;
    // February 30 would be a day in March.
    (rfc3339(start)[..10] == *text).then_some(start)
}

/// Year, month and day of a day counted from 1970-01-01, by the usual
/// calculation with years that start in March and eras of 400 years.
fn date(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_moments() {
        // Checked with `date --utc --date=@N`.
        for (seconds, text) in [
            (0, "1970-01-01T00:00:00Z"),
            (951_782_399, "2000-02-28T23:59:59Z"),
            (951_782_400, "2000-02-29T00:00:00Z"),
            (1_798_104_600, "2026-12-24T09:30:00Z"),
            (4_107_542_400, "2100-03-01T00:00:00Z"),
            (-1, "1969-12-31T23:59:59Z"),
        ] {
            assert_eq!(rfc3339(seconds), text);
        }
        assert_eq!(rfc3339_from_git("x"), "1970-01-01T00:00:00Z");
    }

    #[test]
    fn reads_days_and_refuses_what_is_none() {
        for day in (0..40_000).step_by(17) {
            let start = day * 86_400;
            assert_eq!(day_start(&rfc3339(start)[..10]), Some(start));
        }
        for wrong in [
            "",
            "2026",
            "2026-02-30",
            "2026-13-01",
            "2026-1-1",
            "26-12-24",
            "2026-12-24T",
        ] {
            assert_eq!(day_start(wrong), None, "{wrong}");
        }
    }
}
