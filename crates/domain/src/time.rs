//! Writes points in time as RFC 3339 in UTC, and reads them. The clock itself is read outside.

/// Formats seconds since 1970, such as `2026-12-24T09:30:00Z`.
pub fn rfc3339(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let (year, month, day) = date(days);
    let (hour, minute, second) = (rest / 3600, rest % 3600 / 60, rest % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// The same with milliseconds, for what is put in order by its time.
pub fn rfc3339_exact(milliseconds: i64) -> String {
    let text = rfc3339(milliseconds.div_euclid(1000));
    let rest = milliseconds.rem_euclid(1000);
    format!("{}.{rest:03}Z", text.trim_end_matches('Z'))
}

/// Reads the seconds Git prints. Anything else becomes 1970, which is visible
/// as wrong instead of stopping the whole list.
pub fn rfc3339_from_git(seconds: &str) -> String {
    rfc3339(seconds.trim().parse().unwrap_or(0))
}

/// The first second of a day such as `2026-12-24`, in UTC. `None` if there is
/// no such day.
pub fn day_start(text: &str) -> Option<i64> {
    let start = seconds(&format!("{text}T00:00:00Z"))?;
    (text.len() == 10 && start >= 0).then_some(start)
}

/// Seconds since 1970 of a text such as `2026-12-24T09:30:00.5+01:00`.
/// Fractions of a second are left out.
pub fn seconds(text: &str) -> Option<i64> {
    let number = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let marks = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
    if !marks
        .iter()
        .all(|(at, mark)| text.as_bytes().get(*at) == Some(mark))
    {
        return None;
    }
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    let zone = text
        .get(19..)?
        .trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let offset = match zone.split_at_checked(1)? {
        ("Z", "") => 0,
        (sign @ ("+" | "-"), distance) => {
            let (hours, minutes) = distance.split_once(':')?;
            let minutes = hours.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?;
            if sign == "-" { -minutes } else { minutes }
        }
        _ => return None,
    };
    // The reverse of `date`, with years that start in March.
    let shifted = year - i64::from(month <= 2);
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = shifted * 365 + shifted.div_euclid(4) - shifted.div_euclid(100)
        + shifted.div_euclid(400)
        + day_of_year
        - 719_468;
    let at = days * 86_400 + hour * 3600 + minute * 60 + second - offset * 60;
    // A day such as February 30 would come out as another one.
    (date(days) == (year, month, day)).then_some(at)
}

/// Milliseconds since 1970, for comparing a record with a hook.
pub fn milliseconds(text: &str) -> Option<i64> {
    let at = seconds(text)?;
    let mut fraction = 0;
    if let Some(digits) = text.get(19..)?.strip_prefix('.') {
        for (digit, place) in digits
            .bytes()
            .take_while(u8::is_ascii_digit)
            .zip([100, 10, 1])
        {
            fraction += i64::from(digit - b'0') * place;
        }
    }
    Some(at * 1000 + fraction)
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
            assert_eq!(super::seconds(text), Some(seconds));
        }
        assert_eq!(rfc3339_from_git("x"), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339_exact(951_782_399_042), "2000-02-28T23:59:59.042Z");
        assert_eq!(rfc3339_exact(-1), "1969-12-31T23:59:59.999Z");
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

    #[test]
    fn reads_zones_and_refuses_what_is_no_time() {
        assert_eq!(seconds("2026-12-24T10:30:00.25+01:00"), Some(1_798_104_600));
        assert_eq!(seconds("2026-12-24T04:30:00-05:00"), Some(1_798_104_600));
        for wrong in [
            "",
            "2026-12-24",
            "2026-02-30T00:00:00Z",
            "2026-12-24T09:30:00",
            "zwölf",
        ] {
            assert_eq!(seconds(wrong), None, "{wrong}");
        }
    }
}
