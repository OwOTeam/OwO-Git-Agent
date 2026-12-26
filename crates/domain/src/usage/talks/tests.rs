use super::*;

/// 2026-12-24, a Thursday, at midnight UTC.
const THURSDAY: i64 = 1_798_070_400;
const OPUS: &str = "claude-opus-5-6";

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

fn answer(id: &str, at: i64, output: u64) -> Answer {
    let spent = Spent {
        output,
        ..Spent::default()
    };
    Answer::new(id, at, &spent)
}

fn portion(held: Held, answers: &[Answer]) -> Portion {
    Portion {
        at: answers[0].1,
        held,
        answers: answers.to_vec(),
    }
}

fn told(answers: &Answers, agent: Agent, tasks: &[&str], offset: i64) -> TalkReport {
    let tasks = tasks.iter().map(|task| (*task).to_owned()).collect();
    let wanted = Wanted {
        agent,
        from: THURSDAY - 7 * 86_400,
        to: THURSDAY + 7 * 86_400,
        zone: &Zone::fixed(offset),
        tasks: &tasks,
    };
    let mut report = TalkReport::default();
    answers.tell(&wanted, |held| held.folder.clone(), &mut report);
    report
}

#[test]
fn an_answer_in_several_records_counts_once() {
    let original = portion(held("a"), &[answer("m1", THURSDAY, 100)]);
    let copy = Held {
        began: THURSDAY + 5,
        folder: "/elsewhere".to_owned(),
        ..held("b")
    };
    let rows = [answer("m1", THURSDAY, 100), answer("m2", THURSDAY + 9, 10)];
    let copy = portion(copy, &rows);
    // Whichever is read first, it belongs to the one that began first.
    for order in [[&original, &copy], [&copy, &original]] {
        let mut answers = Answers::default();
        for portion in order {
            assert!(answers.add(portion.clone()).is_some());
        }
        let report = told(&answers, Agent::Claude, &[], 0);
        assert_eq!((report.total.requests, report.total.output), (2, 110));
        assert_eq!(report.projects["/p"].output, 100);
        assert_eq!(report.projects["/elsewhere"].output, 10);
    }
}

#[test]
fn only_news_has_to_be_written_down() {
    let mut answers = Answers::default();
    let first = portion(held("a"), &[answer("m1", THURSDAY, 5)]);
    assert_eq!(answers.add(first.clone()), Some(first.clone()));
    assert_eq!(answers.add(first), None);
    // The answer was still being written, and another one follows.
    let rows = [
        answer("m1", THURSDAY + 2, 80),
        answer("m2", THURSDAY + 3, 1),
    ];
    let more = portion(held("a"), &rows);
    assert_eq!(answers.add(more.clone()), Some(more));
    // Of the first line again, nothing is left.
    assert_eq!(
        answers.add(portion(held("a"), &[answer("m1", THURSDAY, 5)])),
        None
    );
    let report = told(&answers, Agent::Claude, &[], 0);
    assert_eq!((report.total.requests, report.total.output), (2, 81));
    assert_eq!(answers.len(), 2);
}

#[test]
fn what_the_ledger_has_is_left_out() {
    let mut answers = Answers::default();
    let mut add = |held, id: &str, output| {
        answers.add(portion(held, &[answer(id, THURSDAY, output)]));
    };
    let ours = Held {
        program: Program::Script,
        ..held("task")
    };
    add(ours, "m1", 1);
    // The user went on with it in a terminal, and no turn of the task has that.
    add(held("task"), "m2", 2);
    // An old record does not say with what it was held.
    let old = Held {
        program: Program::Unknown,
        ..held("task")
    };
    add(old, "m5", 16);
    // A copy of the task, made by hand, holds an answer of the task.
    add(held("copy"), "m1", 1);
    add(held("copy"), "m3", 4);
    add(held("other"), "m4", 8);
    let output = |tasks: &[&str]| told(&answers, Agent::Claude, tasks, 0).total.output;
    assert_eq!((output(&["task"]), output(&[])), (14, 31));
    // Codex adds it to the next turn of the task.
    let codex = told(&answers, Agent::Codex, &["task"], 0);
    assert_eq!(codex.total.output, 12);
}

#[test]
fn codex_counts_a_task_with_everything_that_belongs_to_it() {
    let helper = |talk: &str, of: &str| Held {
        helps: Some(of.to_owned()),
        ..held(talk)
    };
    let mut answers = Answers::default();
    let all = [
        (held("task"), 1),
        (helper("one", "task"), 2),
        (helper("two", "one"), 4),
        (held("other"), 8),
        (helper("three", "other"), 16),
        // Damaged records, in a circle.
        (helper("x", "y"), 32),
        (helper("y", "x"), 64),
    ];
    for (held, output) in all {
        let id = held.talk.clone();
        answers.add(portion(held, &[answer(&id, THURSDAY, output)]));
    }
    let report = told(&answers, Agent::Codex, &["task"], 0);
    assert_eq!(report.total.output, 8 + 16 + 32 + 64);
}

#[test]
fn days_begin_at_midnight_of_the_user() {
    let mut answers = Answers::default();
    let rows = [
        // 23:30 and 00:30 in London.
        answer("m1", THURSDAY - 1800, 1),
        answer("m2", THURSDAY + 1800, 2),
    ];
    answers.add(portion(held("a"), &rows));
    let days = |offset| -> Vec<(String, u64)> {
        let days = told(&answers, Agent::Claude, &[], offset).days;
        days.into_iter()
            .map(|(day, sum)| (day, sum.output))
            .collect()
    };
    let day = |day: &str, output| (day.to_owned(), output);
    assert_eq!(days(0), [day("2026-12-23", 1), day("2026-12-24", 2)]);
    // Berlin, and New York.
    assert_eq!(days(60), [day("2026-12-24", 3)]);
    assert_eq!(days(-300), [day("2026-12-23", 3)]);
}

#[test]
fn a_price_that_is_not_known_is_not_nothing() {
    let mut answers = Answers::default();
    let models = [
        ("m1", OPUS, false),
        ("m2", "claude-new", false),
        ("m3", OPUS, true),
    ];
    for (id, model, unpriced) in models {
        let held = Held {
            model: model.to_owned(),
            unpriced,
            ..held("a")
        };
        answers.add(portion(held, &[answer(id, THURSDAY, 1000)]));
    }
    let total = told(&answers, Agent::Claude, &[], 0).total;
    assert_eq!((total.requests, total.unpriced), (3, 2));
    assert_eq!(total.cost, 20_000_000);
}

#[test]
fn an_hour_in_the_cache_costs_more() {
    let cost = |spent: &Spent| {
        let mut answers = Answers::default();
        answers.add(portion(held("a"), &[Answer::new("m1", THURSDAY, spent)]));
        told(&answers, Agent::Claude, &[], 0).total
    };
    let short = cost(&Spent {
        cache_short: 1000,
        ..Spent::default()
    });
    let long = cost(&Spent {
        cache_long: 1000,
        ..Spent::default()
    });
    assert_eq!((short.input, long.input), (1000, 1000));
    assert_eq!((short.cost, long.cost), (5_000_000, 8_000_000));
}

#[test]
fn knows_the_programs_by_their_names() {
    let claude = [
        ("cli", Program::Terminal),
        ("claude-desktop", Program::Desktop),
        ("claude-vscode", Program::Editor),
        ("sdk-cli", Program::Script),
        ("something-new", Program::Unknown),
        ("", Program::Unknown),
    ];
    for (name, program) in claude {
        assert_eq!(Program::of_claude(name), program, "{name}");
    }
    let codex = [
        (("cli", "codex_cli_rs"), Program::Terminal),
        (("exec", "codex_exec"), Program::Script),
        (("vscode", "codex_vscode"), Program::Editor),
        (("vscode", "Codex Desktop"), Program::Desktop),
        (("vscode", "somebody"), Program::Unknown),
        (("", ""), Program::Unknown),
    ];
    for ((source, originator), program) in codex {
        assert_eq!(Program::of_codex(source, originator), program, "{source}");
    }
}

#[test]
fn a_project_that_was_known_stays() {
    let project = |project: Option<&str>| Held {
        project: project.map(str::to_owned),
        ..held("a")
    };
    let told = |answers: &Answers| {
        let wanted = Wanted {
            agent: Agent::Claude,
            from: 0,
            to: i64::MAX,
            zone: &Zone::default(),
            tasks: &BTreeSet::new(),
        };
        let mut report = TalkReport::default();
        let owner = |held: &Held| held.project.clone().unwrap_or_default();
        answers.tell(&wanted, owner, &mut report);
        report.projects.into_keys().collect::<Vec<_>>()
    };
    let rows = [answer("m1", THURSDAY, 1)];
    let (known, unknown) = (
        portion(project(Some("shop")), &rows),
        portion(project(None), &rows),
    );
    let mut answers = Answers::default();
    assert!(answers.add(known.clone()).is_some());
    // The work tree is gone, and the record is read again.
    assert_eq!(answers.add(unknown.clone()), None);
    assert_eq!(told(&answers), ["shop"]);
    // The project came into the list later.
    let mut answers = Answers::default();
    answers.add(unknown);
    assert_eq!(answers.add(known.clone()), Some(known));
    assert_eq!(told(&answers), ["shop"]);
}
