use super::*;

/// 2026-12-24, a Thursday, at midnight UTC.
const THURSDAY: i64 = 1_798_070_400;

fn one() -> Record {
    Record {
        at: THURSDAY,
        project: "a".to_owned(),
        key: main_key(),
        provider: "custom".to_owned(),
        model: "one".to_owned(),
        local: false,
        feature: Feature::Chat,
        tokens: Some(Tokens {
            input: 10,
            cached: 5,
            cache_write: 0,
            output: 2,
        }),
        cost: Some(7),
        paid: None,
        time: None,
        writing: None,
        failed: None,
        reached: true,
    }
}

#[test]
fn adds_up_by_day_model_project_and_feature() {
    let record = |at, project: &str, model: &str, cost| Record {
        at,
        project: project.to_owned(),
        model: model.to_owned(),
        cost,
        ..one()
    };
    let records = [
        record(THURSDAY - 10, "a", "one", Some(7)),
        record(THURSDAY + 10, "a", "two", None),
        record(THURSDAY + 20, "b", "three", None),
    ];
    let later = |_: &str, model: &str| {
        (model == "two").then_some(Price {
            input: 1,
            output: 100,
            ..Price::FREE
        })
    };
    let utc = report(records.clone(), &Zone::default(), later);
    assert_eq!(
        (utc.total.requests, utc.total.input, utc.total.cached),
        (3, 45, 15)
    );
    assert_eq!((utc.total.cost, utc.total.unpriced), (7 + 210, 1));
    assert_eq!(utc.days.len(), 2);
    assert_eq!(utc.projects["a"].requests, 2);
    assert_eq!(utc.features[&Feature::Chat].requests, 3);
    // For somebody one hour east, all of it was on the same day.
    let berlin = report(records, &Zone::fixed(60), later);
    assert_eq!(berlin.days.keys().collect::<Vec<_>>(), ["2026-12-24"]);
}

#[test]
fn a_failure_counts_only_where_the_model_was_reached() {
    let failed = |code: &str, reached, cost| Record {
        failed: Some(code.to_owned()),
        reached,
        tokens: None,
        cost,
        ..one()
    };
    let records = [
        one(),
        failed("ai_unreachable", false, Some(0)),
        failed("ai_unreachable", false, Some(0)),
        // It had begun, so nobody knows what it cost.
        failed("ai_interrupted", true, None),
    ];
    let report = report(records, &Zone::default(), |_, _| None);
    let total = report.total;
    assert_eq!((total.requests, total.cost, total.unpriced), (2, 7, 1));
    let failures: Vec<_> = report.failures.iter().collect();
    let which = |code: &str| ("custom".to_owned(), "one".to_owned(), code.to_owned());
    assert_eq!(
        failures,
        [
            (&which("ai_interrupted"), &1),
            (&which("ai_unreachable"), &2)
        ]
    );
}

#[test]
fn speed_is_what_was_written_while_writing() {
    let took = |time, writing, output| Record {
        local: true,
        time: Some(time),
        writing,
        tokens: Some(Tokens {
            output,
            ..Tokens::default()
        }),
        ..one()
    };
    let records = [
        took(9000, Some(2000), 80),
        took(3000, Some(1000), 43),
        // Nobody saw when it began to write, or it came in one piece.
        took(500, None, 999),
        took(500, Some(1), 999),
    ];
    let report = report(records, &Zone::default(), |_, _| None);
    let (_, pace) = report.models.values().next().unwrap();
    assert_eq!((pace.time, pace.speed()), (Some(13_000), Some(41.0)));
    assert_eq!(pace.timed, 4);
    assert_eq!(Pace::default().time, None);
    assert_eq!(Pace::default().speed(), None);
}

#[test]
fn the_ways_to_pay_are_kept_apart() {
    let paid = |paid, cost| Record {
        feature: Feature::Task,
        paid,
        cost,
        ..one()
    };
    let records = [
        paid(Some(Paid::Plan), Some(0)),
        paid(Some(Paid::Key), Some(7)),
        paid(None, None),
    ];
    let report = report(records, &Zone::default(), |_, _| None);
    assert_eq!((report.total.cost, report.total.unpriced), (7, 1));
    let ways: Vec<_> = report.models.keys().map(|which| which.paid).collect();
    assert_eq!(ways, [None, Some(Paid::Plan), Some(Paid::Key)]);
}
