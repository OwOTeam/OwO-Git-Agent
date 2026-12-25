use super::{Mood, Outlook, Track, Why};
use crate::plan::Window;

const HOUR: i64 = 3600;
const RESET: i64 = 1_000_000 * HOUR;
const START: i64 = RESET - 5 * HOUR;

fn window(used: u8) -> Window {
    Window {
        minutes: Some(300),
        scope: None,
        used,
        resets_at: Some(RESET),
    }
}

/// Reads at these minutes of five hours.
fn track(readings: &[(i64, u8)]) -> Track {
    let mut track = Track::default();
    for (minute, used) in readings {
        track.read(&window(*used), START + minute * 60);
    }
    track
}

fn outlook(readings: &[(i64, u8)]) -> Outlook {
    let last = readings.last().map_or(0, |(minute, _)| minute * 60);
    track(readings).outlook(START + last)
}

/// The same speed all the time, read every ten minutes.
fn steady(per_hour: f64, until: i64) -> Vec<(i64, u8)> {
    let used = |minute: i64| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let used = (f64::from(i32::try_from(minute).unwrap_or(0)) / 60.0 * per_hour) as u8;
        used.min(100)
    };
    (10..=until)
        .step_by(10)
        .map(|minute| (minute, used(minute)))
        .collect()
}

#[test]
fn says_how_much_is_used_at_the_reset() {
    let found = outlook(&steady(15.0, 120));
    let share = found.at_reset.unwrap();
    assert_eq!((found.mood, found.why), (Mood::Enough, None));
    assert!((72..=78).contains(&share.about), "{share:?}");
    assert!(share.low <= share.about && share.about <= share.high);
    assert_eq!((found.runs_out_at, found.cut), (None, None));
}

#[test]
fn an_alarm_says_when_and_how_much_is_too_much() {
    // 60 percent after two hours, and 90 more to come.
    let found = outlook(&steady(30.0, 120));
    assert_eq!((found.mood, found.pressing), (Mood::Short, false));
    let out = found.runs_out_at.unwrap();
    assert!(
        (out - (START + 200 * 60)).abs() < 5 * 60,
        "{}",
        (out - START) / 60
    );
    assert_eq!(found.cut, Some(60));
}

#[test]
fn a_faster_time_counts_more_than_the_average_and_makes_it_less_sure() {
    // 17 an hour on average, but twice as much in the last half hour.
    let calm = outlook(&steady(17.0, 180)).at_reset.unwrap();
    let mut readings = steady(14.0, 140);
    readings.extend([(150, 38), (160, 44), (170, 49), (180, 53)]);
    let found = outlook(&readings);
    let share = found.at_reset.unwrap();
    assert_eq!(found.mood, Mood::Short);
    assert!(share.about > 110 && share.low < 90, "{share:?}");
    assert!(share.high - share.low > calm.high - calm.low);
}

#[test]
fn a_rest_makes_the_line_flat() {
    let mut readings = steady(30.0, 100);
    readings.extend([(110, 50), (150, 50)]);
    let found = outlook(&readings);
    assert_eq!(found.mood, Mood::Enough);
    let share = found.at_reset.unwrap();
    assert_eq!((share.low, share.about), (50, 50));
    // It can go on as before.
    assert!(share.high > 90, "{share:?}");
}

#[test]
fn is_silent_as_long_as_it_cannot_know() {
    let why = |readings: &[(i64, u8)]| {
        let found = outlook(readings);
        assert_eq!((found.mood, found.at_reset), (Mood::Unclear, None));
        found.why
    };
    assert_eq!(why(&[(2, 1), (10, 30)]), Some(Why::New));
    assert_eq!(why(&[(180, 66)]), Some(Why::Few));
    assert_eq!(why(&[(180, 66), (184, 68)]), Some(Why::Few));
    assert_ne!(outlook(&[(180, 66), (185, 68)]).mood, Mood::Unclear);

    let nowhere = |resets_at, minutes| {
        let mut track = Track::default();
        for at in [START, START + HOUR] {
            let window = Window {
                minutes,
                resets_at,
                ..window(40)
            };
            track.read(&window, at);
        }
        track.outlook(START + HOUR).why
    };
    assert_eq!(nowhere(None, Some(300)), Some(Why::NoReset));
    assert_eq!(nowhere(Some(RESET), None), Some(Why::NoReset));
    // A reset in a hundred years does not fit five hours.
    assert_eq!(nowhere(Some(RESET * 2), Some(300)), Some(Why::NoReset));
    assert_eq!(Track::default().outlook(START).why, Some(Why::Few));
}

#[test]
fn an_old_reading_is_neither_an_alarm_nor_a_promise() {
    let track = track(&steady(30.0, 120));
    let read = START + 120 * 60;
    assert_eq!(track.outlook(read + 30 * 60).mood, Mood::Short);
    let late = track.outlook(read + 31 * 60);
    assert_eq!((late.mood, late.why), (Mood::Unclear, Some(Why::Stale)));
    assert!(!late.readings.is_empty());
}

#[test]
fn begins_and_ends_at_different_points() {
    // Each of them read often enough that only the last one decides.
    let moods = |ends: &[u8]| {
        let mut track = Track::default();
        let mut seen = Vec::new();
        for (step, about) in ends.iter().enumerate() {
            track.readings.clear();
            // Half of the time is over, with half of it used.
            let at = START + 150 * 60 + i64::try_from(step).unwrap() * 60;
            let left = f64::from(u32::try_from((RESET - at) / 60).unwrap());
            let speed = (f64::from(*about) - 50.0) / left;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let before = (50.0 - speed * 42.86).round() as u8;
            track.resets_at = Some(RESET);
            track.minutes = Some(300);
            track.readings.push((at - 2572, before));
            track.read(&window(50), at);
            seen.push(track.mood);
        }
        seen
    };
    use Mood::{Enough, Short, Tight};
    assert_eq!(
        moods(&[80, 90, 96, 90, 85]),
        [Enough, Enough, Tight, Tight, Enough]
    );
    assert_eq!(
        moods(&[96, 102, 110, 102, 99, 102]),
        [Tight, Tight, Short, Short, Tight, Tight]
    );
}

#[test]
fn presses_when_little_is_left() {
    assert!(!outlook(&steady(35.0, 150)).pressing);
    assert!(outlook(&steady(35.0, 160)).pressing);
    // Less than ten minutes, although a fifth is left.
    let mut quick = steady(10.0, 100);
    quick.extend([(105, 40), (110, 60), (115, 80)]);
    assert!(!outlook(&quick).pressing);
    quick.push((120, 89));
    assert!(outlook(&quick).pressing);
}

#[test]
fn used_up_stays_so_until_the_reset() {
    let mut track = track(&steady(50.0, 120));
    assert_eq!(track.mood, Mood::Empty);
    // Nobody has to ask again for that.
    let found = track.outlook(RESET - 1);
    assert_eq!((found.mood, found.resets_at), (Mood::Empty, Some(RESET)));
    let after = track.outlook(RESET);
    assert_eq!((after.mood, after.why), (Mood::Unclear, Some(Why::New)));
    assert!(after.readings.is_empty());

    let next = Window {
        resets_at: Some(RESET + 5 * HOUR),
        ..window(1)
    };
    assert!(track.read(&next, RESET + 60));
    assert_eq!((track.readings.len(), track.mood), (1, Mood::Unclear));
}

#[test]
fn what_is_given_back_early_begins_anew() {
    let mut readings = steady(30.0, 120);
    readings.push((130, 4));
    let mut track = track(&readings);
    assert!(track.broken && track.readings.len() == 1);
    assert_eq!(track.outlook(START + 130 * 60).why, Some(Why::New));
    for (minute, used) in [(140, 6), (150, 8), (160, 10)] {
        track.read(&window(used), START + minute * 60);
    }
    // Twelve an hour, counted from what was left and not from the start.
    let found = track.outlook(START + 160 * 60);
    assert!(!found.from_zero);
    assert!(
        (34..=42).contains(&found.at_reset.unwrap().about),
        "{:?}",
        found.at_reset
    );
}

#[test]
fn keeps_few_readings() {
    let mut track = track(&[(10, 5), (20, 5), (30, 5), (40, 5), (50, 6), (60, 5)]);
    let kept: Vec<_> = track
        .readings
        .iter()
        .map(|(at, used)| ((at - START) / 60, *used))
        .collect();
    // One percent less is only rounded differently.
    assert_eq!(kept, [(10, 5), (40, 5), (50, 6), (60, 6)]);
    assert!(!track.read(&window(6), START + 60 * 60 + 30));
    assert!(track.read(&window(7), START + 60 * 60 + 40));
    // The clock was set back.
    track.read(&window(7), START);
    assert_eq!(track.readings, [(START, 7)]);
}

#[test]
fn a_clock_that_is_set_right_forgets_nothing() {
    let mut track = track(&steady(30.0, 120));
    let before = track.readings.len();
    // Two answers can also arrive in the other order.
    assert!(track.read(&window(61), START + 120 * 60 - 1));
    assert_eq!(track.readings.len(), before + 1);
    assert_eq!(track.readings.last(), Some(&(START + 120 * 60, 61)));
    let found = track.outlook(START + 120 * 60);
    assert_eq!(found.mood, Mood::Short, "{found:?}");
    assert!(found.at_reset.unwrap().high < 200, "{:?}", found.at_reset);
    track.read(&window(62), START + 115 * 60);
    assert_eq!(track.readings.len(), before + 2);
    // That far back, nothing fits any more.
    track.read(&window(62), START + 114 * 60);
    assert_eq!(track.readings, [(START + 114 * 60, 62)]);
}

#[test]
fn a_week_is_judged_by_its_last_day() {
    let week = 7 * 24 * HOUR;
    let mut track = Track::default();
    let mut read = |hour: i64, used: u8| {
        let window = Window {
            minutes: Some(10_080),
            scope: Some("Opus".into()),
            used,
            resets_at: Some(START + week),
        };
        track.read(&window, START + hour * HOUR);
        track.outlook(START + hour * HOUR)
    };
    assert_eq!(read(6, 9).why, Some(Why::New));
    for day in 1..3 {
        read(day * 24, u8::try_from(day * 20).unwrap());
    }
    let found = read(72, 60);
    assert_eq!((found.mood, found.pressing), (Mood::Short, false));
    assert_eq!(found.runs_out_at, Some(START + 5 * 24 * HOUR));
    assert_eq!(found.cut, Some(50));
}
