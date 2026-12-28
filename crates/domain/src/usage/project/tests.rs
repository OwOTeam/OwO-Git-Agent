use std::collections::BTreeSet;

use super::*;
use crate::usage::MAIN_KEY;
use crate::usage::talks::{Answer, Answers, Held, Own, Portion, Program};
use crate::work::spent::Spent;

/// 2026-12-24, a Thursday, at midnight UTC.
const THURSDAY: i64 = 1_798_070_400;
const DAY: i64 = 86_400;
const OPUS: &str = "claude-opus-5-6";
const DOLLAR: u64 = 1_000_000_000;
const MILLION: u64 = 1_000_000;

fn held(talk: &str) -> Held {
    Held {
        began: THURSDAY,
        talk: talk.to_owned(),
        folder: "/p".to_owned(),
        program: Program::Terminal,
        model: OPUS.to_owned(),
        ..Held::default()
    }
}

/// New, read from the cache, written to it, and output.
fn answer(id: &str, at: i64, [input, cache_read, cache_long, output]: [u64; 4]) -> Answer {
    let spent = Spent {
        input,
        output,
        cache_read,
        cache_long,
        ..Spent::default()
    };
    Answer::new(id, at, &spent)
}

fn add(answers: &mut Answers, held: Held, rows: &[Answer]) {
    let _ = answers.add(Portion {
        at: rows[0].1,
        held,
        answers: rows.to_vec(),
    });
}

fn count(answers: &Answers, agent: Agent, tasks: &[&str], whole: &mut Whole) {
    let tasks: BTreeSet<String> = tasks.iter().map(|task| (*task).to_owned()).collect();
    // `new` goes on with `old`.
    let talk_of = |file: &str| if file == "old" { "new" } else { file }.to_owned();
    let own = Own {
        agent,
        tasks: &tasks,
        is_own: &|held| held.folder == "/p",
        talk_of: &talk_of,
    };
    answers.count_in(&own, whole);
}

fn record(provider: &str, model: &str, feature: Feature, tokens: Option<Tokens>) -> Record {
    Record {
        at: THURSDAY,
        project: "p".to_owned(),
        provider: provider.to_owned(),
        key: MAIN_KEY.to_owned(),
        model: model.to_owned(),
        local: false,
        feature,
        tokens,
        cost: None,
        paid: None,
        time: None,
        writing: None,
        failed: None,
        reached: true,
    }
}

fn tokens([input, cached, cache_write, output]: [u64; 4]) -> Tokens {
    Tokens {
        input,
        cached,
        cache_write,
        output,
    }
}

const NO_PRICE: fn(&str, &str) -> Option<Price> = |_, _| None;

/// However it is divided, it is the same together.
fn adds_up(whole: &Whole) {
    fn sum<'a>(parts: impl Iterator<Item = &'a Amount>) -> Amount {
        let mut all = Amount::default();
        for part in parts {
            all.requests += part.requests;
            all.tokens += part.tokens;
            all.untold += part.untold;
            all.would += part.would;
            all.unpriced += part.unpriced;
        }
        all
    }
    assert_eq!(sum(whole.months.values()), whole.total);
    assert_eq!(sum(whole.models.values()), whole.total);
    assert_eq!(sum(whole.spenders.values()), whole.total);
    let Tokens {
        input,
        cached,
        cache_write,
        output,
    } = whole.total.tokens;
    assert_eq!(whole.total.all(), input + cached + cache_write + output);
    assert_eq!(whole.days.values().sum::<u64>(), whole.total.all());
}

#[test]
fn both_counts_are_one_total_of_four_kinds() {
    let mut answers = Answers::default();
    let rows = [
        answer("m1", THURSDAY, [1, 100, 10, 5]),
        answer("m2", THURSDAY + 8 * DAY, [2, 200, 20, 6]),
    ];
    add(&mut answers, held("a"), &rows);
    // Read once more, and copied into another conversation.
    add(&mut answers, held("a"), &rows);
    let copy = Held {
        began: THURSDAY + 9 * DAY,
        ..held("b")
    };
    add(&mut answers, copy, &rows);
    // Of another project.
    let folder = "/other".to_owned();
    let other = Held {
        folder,
        ..held("c")
    };
    let rows = [answer("m3", THURSDAY, [1000, 1000, 1000, 1000])];
    add(&mut answers, other, &rows);

    let mut whole = Whole::new(Zone::default());
    count(&answers, Agent::Claude, &[], &mut whole);
    let used = Some(tokens([4, 400, 40, 7]));
    let task = record("claude-code", OPUS, Feature::Task, used);
    whole.add_record(&task, NO_PRICE);
    let asked = record("custom", "house-model", Feature::Chat, None);
    whole.add_record(&asked, NO_PRICE);
    let refused = Record {
        reached: false,
        ..asked
    };
    whole.add_record(&refused, NO_PRICE);

    assert_eq!(whole.total.tokens, tokens([7, 700, 70, 18]));
    // One request did not say what it used. That is not the same as nothing.
    assert_eq!((whole.total.requests, whole.total.untold), (4, 1));
    adds_up(&whole);
    let months = whole.months.iter();
    let months: Vec<_> = months.map(|(at, sum)| (&**at, sum.all())).collect();
    assert_eq!(months, [("2026-12", 567), ("2027-01", 228)]);
    let spenders = whole.spenders.iter();
    let spenders: Vec<_> = spenders.map(|(who, sum)| (*who, sum.requests)).collect();
    assert_eq!(spenders, [(Spender::Claude, 3), (Spender::Own, 1)]);
}

#[test]
fn a_task_is_counted_by_the_ledger_and_still_has_a_conversation() {
    let mut answers = Answers::default();
    let ours = Held {
        program: Program::Script,
        ..held("task")
    };
    add(&mut answers, ours, &[answer("m1", THURSDAY, [1; 4])]);
    let rows = [
        answer("m1", THURSDAY, [1; 4]),
        answer("m2", THURSDAY + 5, [2; 4]),
    ];
    let copy = Held {
        began: THURSDAY + 1,
        ..held("copy")
    };
    add(&mut answers, copy, &rows);
    let mut whole = Whole::new(Zone::default());
    count(&answers, Agent::Claude, &["task"], &mut whole);
    assert_eq!((whole.total.requests, whole.total.all()), (1, 8));
    let sum = |talk: &str| {
        let sum = &whole.talks[&(Agent::Claude, talk.to_owned())];
        (sum.amount.all(), sum.task)
    };
    // What both have was used once, in the one that it was copied from.
    assert_eq!((sum("task"), sum("copy")), ((4, true), (8, false)));

    // Somebody goes on with it in a terminal. The ledger never hears of that.
    let rows = [answer("m3", THURSDAY + 9, [3; 4])];
    add(&mut answers, held("task"), &rows);
    let mut whole = Whole::new(Zone::default());
    count(&answers, Agent::Claude, &["task"], &mut whole);
    assert_eq!((whole.total.requests, whole.total.all()), (2, 20));
    let sum = whole.talks[&(Agent::Claude, "task".to_owned())];
    assert_eq!((sum.amount.all(), sum.task), (16, true));
}

#[test]
fn a_conversation_has_its_helpers_and_all_of_its_files() {
    let mut answers = Answers::default();
    add(&mut answers, held("old"), &[answer("m1", THURSDAY, [1; 4])]);
    let rows = [answer("m2", THURSDAY + DAY, [1; 4])];
    add(&mut answers, held("new"), &rows);
    let helper = |talk: &str, of: &str| Held {
        helps: Some(of.to_owned()),
        ..held(talk)
    };
    let rows = [answer("m3", THURSDAY + 2 * DAY, [1; 4])];
    add(&mut answers, helper("helper", "new"), &rows);
    let rows = [answer("m4", THURSDAY - DAY, [1; 4])];
    add(&mut answers, helper("its-helper", "helper"), &rows);
    // Damaged: they lead to each other.
    add(
        &mut answers,
        helper("x", "y"),
        &[answer("m5", THURSDAY, [1; 4])],
    );
    add(
        &mut answers,
        helper("y", "x"),
        &[answer("m6", THURSDAY, [1; 4])],
    );

    let mut whole = Whole::new(Zone::default());
    count(&answers, Agent::Claude, &[], &mut whole);
    let talk = &whole.talks[&(Agent::Claude, "new".to_owned())];
    assert_eq!((talk.amount.requests, talk.last), (4, THURSDAY + 2 * DAY));
    assert_eq!(whole.total.requests, 6);
    assert_eq!(whole.recorded.as_deref(), Some("2026-12-23"));
}

#[test]
fn months_and_days_begin_at_midnight_of_the_user() {
    let mut answers = Answers::default();
    // Half an hour before the new year in London.
    let rows = [answer("m1", THURSDAY + 8 * DAY - 1800, [1; 4])];
    add(&mut answers, held("a"), &rows);
    let month = |offset| {
        let mut whole = Whole::new(Zone::fixed(offset));
        count(&answers, Agent::Claude, &[], &mut whole);
        (whole.months.keys().next().cloned(), whole.recorded)
    };
    let told = |month: &str, day: &str| (Some(month.to_owned()), Some(day.to_owned()));
    assert_eq!(month(0), told("2026-12", "2026-12-31"));
    assert_eq!(month(60), told("2027-01", "2027-01-01"));
}

#[test]
fn what_the_api_would_have_cost() {
    let used = Some(tokens([MILLION, 0, 0, 0]));
    let would = |record: Record| {
        let own = |_: &str, model: &str| {
            (model == "house-model").then_some(Price {
                input: 7,
                ..Price::FREE
            })
        };
        would_cost(&record, own)
    };
    // A subscription paid for it. The API would have cost something.
    let plan = Record {
        paid: Some(Paid::Plan),
        cost: Some(0),
        ..record("claude-code", OPUS, Feature::Task, used)
    };
    assert_eq!(would(plan.clone()), Some(4 * DOLLAR));
    // The turn is long, and nobody knows how long its requests were.
    let haiku = Record {
        model: "claude-haiku-5-5".to_owned(),
        ..plan.clone()
    };
    assert_eq!(would(haiku), Some(DOLLAR / 10));
    let key = Record {
        paid: Some(Paid::Key),
        cost: Some(5),
        ..plan.clone()
    };
    assert_eq!(would(key), Some(5));
    let chatgpt = Record {
        cost: Some(0),
        ..record(
            "chatgpt",
            "gpt-5.5",
            Feature::Chat,
            Some(tokens([1000, 0, 0, 0])),
        )
    };
    assert_eq!(would(chatgpt), Some(5_000_000));
    let local = Record {
        local: true,
        ..record("ollama", "qwen3:8b", Feature::Chat, None)
    };
    assert_eq!(would(local), Some(0));
    let entered = record("custom", "house-model", Feature::Chat, used);
    assert_eq!(would(entered), Some(7 * MILLION));

    // Unknown is not nothing.
    let unknown = [
        record("codex", "gpt-5.5", Feature::Task, used),
        record("claude-code", "claude-new", Feature::Task, used),
        record("claude-code", OPUS, Feature::Task, None),
        record("custom", "another-model", Feature::Chat, used),
    ];
    let mut whole = Whole::new(Zone::default());
    for record in &unknown {
        whole.add_record(record, NO_PRICE);
    }
    assert_eq!((whole.total.would, whole.total.unpriced), (0, 4));
}

#[test]
fn relay_charges_the_actual_provider_once_and_codex_runs_the_task() {
    let mut whole = Whole::new(Zone::default());
    let mut api = record(
        "deepseek",
        "same",
        Feature::Task,
        Some(tokens([12, 0, 0, 3])),
    );
    api.cost = Some(42);
    whole.add_record(&api, NO_PRICE);
    let mut local = record("ollama", "same", Feature::Task, None);
    local.local = true;
    whole.add_record(&local, NO_PRICE);
    assert_eq!(whole.total.requests, 2);
    assert_eq!(whole.spenders[&Spender::Codex], whole.total);
    assert!(!whole.spenders.contains_key(&Spender::Claude));
    let entry = |name: &str| whole.models[&(Spender::Codex, Some(name.into()), "same".into())];
    assert_eq!(
        (entry("deepseek").would, entry("deepseek").unpriced),
        (42, 0)
    );
    assert_eq!((entry("ollama").untold, entry("ollama").unpriced), (1, 1));
}
