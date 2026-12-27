//! What is counted of conversations outside of this program.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::talks::{place_of, user};
use common::used::{
    DAY, Fixture, OPUS, WORDS, allow, codex_speed, codex_talk, fixture, line, midnight, text,
    through,
};
use owo_git_domain::board::Agent;
use owo_git_domain::time::rfc3339;
use owo_git_domain::usage::talks::Program;
use owo_git_domain::zone::Zone;
use owo_git_engine::workspace::{Lately, Span, TalkUsageView};
use serde_json::json;

#[tokio::test]
async fn an_answer_in_several_records_counts_once() {
    let it = fixture().await;
    let at = midnight() + 3600;
    let first = [
        line("m1", at, 5),
        // The same answer goes on in a second line.
        line("m1", at + 2, 100),
        line("m2", at + 60, 20),
    ];
    it.claude("a", &first);
    // Continued: the copied lines keep the name of the first record.
    let mut copied = line("m2", at + 60, 20);
    copied["sessionId"] = json!("a");
    it.claude("b", &[copied, line("m3", at + 90, 3)]);
    // Forked: they get a new one.
    let last = through("claude-desktop", line("m4", at + 99, 4000));
    it.claude("c", &[line("m1", at, 100), last]);
    // A helper has a record of its own, and is copied as well.
    it.claude("a/subagents/agent-x", &[line("m5", at + 70, 50_000)]);
    it.claude("b/subagents/agent-x", &[line("m5", at + 70, 50_000)]);

    let view = it.week().await;
    assert_eq!((view.total.requests, view.total.output), (5, 54_123));
    assert_eq!((view.total.input, view.total.cached), (550, 500));
    assert_eq!(view.days.len(), 1);
    assert_eq!(view.days[0].day, rfc3339(at)[..10]);
    assert_eq!((view.models.len(), &*view.models[0].model), (1, OPUS));
    assert_eq!((view.projects.len(), &view.projects[0].id), (1, &it.id));
    assert_eq!(view.projects[0].name.as_deref(), Some("repo"));
    let programs: Vec<_> = view
        .programs
        .iter()
        .map(|item| (item.agent, item.program, item.sum.output))
        .collect();
    let expected = [
        (Agent::Claude, Program::Terminal, 50_123),
        (Agent::Claude, Program::Desktop, 4000),
    ];
    assert_eq!(programs, expected);
    keeps_no_words(&it, "claude");
}

/// Also not in what is written down when the program ends.
fn keeps_no_words(it: &Fixture, agent: &str) {
    it.workspace.stop_counting_talks();
    assert!(it.data().join(agent).join("read.json").exists());
    let kept = it.kept();
    assert!(!kept.contains(WORDS), "{kept}");
}

#[tokio::test]
async fn a_task_of_this_program_does_not_count_twice() {
    let it = fixture().await;
    let at = midnight();
    let task = it.task(&it.id, "task");
    it.task("a-project-that-was-removed", "older");
    let ours = |id: &str, output| through("sdk-cli", line(id, at, output));
    it.claude("task", &[ours("m1", 1)]);
    it.claude("task/subagents/agent-x", &[ours("m2", 2)]);
    it.claude("older", &[ours("m3", 4)]);
    // A script that the user wrote.
    it.claude("script", &[ours("m4", 8)]);
    assert_eq!(it.sums().await, (1, 8));

    // The user goes on in a terminal. No turn of the task counts that.
    it.claude("task", &[ours("m1", 1), line("m5", at + 9, 16)]);
    it.claude("task/subagents/agent-y", &[line("m7", at + 9, 64)]);
    // And then in a copy.
    it.claude("copy", &[line("m1", at, 1), line("m6", at + 10, 32)]);
    assert_eq!(it.sums().await, (4, 120));

    // The task is deleted. What it used stays in the ledger.
    std::fs::remove_file(task).unwrap();
    assert_eq!(it.again().sums().await, (4, 120));
}

#[tokio::test]
async fn reads_on_where_it_stopped() {
    let it = fixture().await;
    let at = midnight();
    let whole = text(&[line("m1", at, 1), line("m2", at + 1, 2)]);
    let half = line("m3", at + 2, 4).to_string();
    let (begun, rest) = half.split_at(half.len() / 2);
    let file = it.claude("a", &[]);
    std::fs::write(&file, format!("{whole}{begun}")).unwrap();
    assert_eq!(it.sums().await, (2, 3));
    std::fs::write(&file, format!("{whole}{begun}{rest}\n")).unwrap();
    assert_eq!(it.sums().await, (3, 7));

    // Another process goes on from there. If it began again, it would find an
    // answer more in the first line, which has the same length.
    it.workspace.stop_counting_talks();
    let changed = whole.replacen("m1", "mX", 2);
    assert_eq!(changed.len(), whole.len());
    let next = text(&[line("m4", at + 3, 8)]);
    std::fs::write(&file, format!("{changed}{half}\n{next}")).unwrap();
    let it = it.again();
    assert_eq!(it.sums().await, (4, 15));

    // Something else under the same name. What was used before stays used.
    std::fs::write(&file, text(&[line("m5", at + 4, 16)])).unwrap();
    assert_eq!(it.sums().await, (5, 31));
    // Claude Code deletes old records by itself.
    std::fs::remove_file(&file).unwrap();
    assert_eq!(it.sums().await, (5, 31));
}

#[tokio::test]
async fn nothing_is_written_down_twice() {
    let it = fixture().await;
    let lines = [line("m1", midnight(), 1), line("m2", midnight(), 2)];
    it.claude("a", &lines);
    assert_eq!(it.sums().await, (2, 3));
    let kept = it.kept();
    // The program ended before it wrote down how far it was.
    let it = it.again();
    assert_eq!(it.sums().await, (2, 3));
    assert_eq!(it.kept(), kept);
}

#[tokio::test]
async fn nothing_without_the_permission() {
    let it = fixture().await;
    it.claude("a", &[line("m1", midnight(), 1)]);
    it.codex("x", &codex_talk("x", None, &[(10, 2)]));
    it.workspace.save_settings(allow(None, None)).unwrap();
    let view = it.week().await;
    assert_eq!((view.agents.len(), view.total.requests), (0, 0));
    assert!(!it.data().exists());

    it.workspace
        .save_settings(allow(Some(true), Some(true)))
        .unwrap();
    assert_eq!(it.sums().await, (2, 3));
    // Settings without an answer: nothing is shown, and nothing is lost.
    it.workspace.save_settings(allow(None, Some(true))).unwrap();
    let view = it.week().await;
    assert_eq!((view.agents, view.total.output), (vec![Agent::Codex], 2));
    assert!(it.data().join("claude").exists());

    // No means no: the numbers go at once, those of the other one stay.
    it.workspace
        .save_settings(allow(Some(false), Some(true)))
        .unwrap();
    assert!(!it.data().join("claude").exists());
    assert_eq!(it.sums().await, (1, 2));
    it.workspace
        .save_settings(allow(Some(true), Some(true)))
        .unwrap();
    assert_eq!(it.sums().await, (2, 3));
}

#[tokio::test]
async fn days_begin_at_midnight_of_the_user() {
    let it = fixture().await;
    let midnight = midnight();
    let lines = [
        line("m1", midnight - 1800, 1),
        line("m2", midnight + 1800, 2),
    ];
    it.claude("a", &lines);
    let day = |at: i64| rfc3339(at)[..10].to_owned();
    let output = async |at: i64, offset| {
        let view = it.told(Span::Day(day(at)), Zone::fixed(offset)).await;
        assert_eq!((&view.from, &view.to), (&day(at), &day(at)));
        view.total.output
    };
    let (before, after) = (midnight - DAY, midnight);
    assert_eq!((output(before, 0).await, output(after, 0).await), (1, 2));
    // Berlin, and New York.
    assert_eq!((output(before, 60).await, output(after, 60).await), (0, 3));
    assert_eq!(
        (output(before, -300).await, output(after, -300).await),
        (3, 0)
    );
    for span in [
        Span::Days(0),
        Span::Days(401),
        Span::Day("yesterday".to_owned()),
    ] {
        assert!(
            it.workspace
                .talk_usage(span, Zone::default())
                .await
                .is_err()
        );
    }
}

#[tokio::test]
async fn the_ledger_never_hears_of_it() {
    let it = fixture().await;
    let mut unknown = line("m2", midnight(), 1000);
    unknown["message"]["model"] = json!("claude-new");
    let mut fast = line("m3", midnight(), 1000);
    fast["message"]["usage"]["speed"] = json!("fast");
    // Written by Claude Code itself, and not by a model.
    let mut failed = line("m4", midnight(), 1000);
    failed["message"]["model"] = json!("<synthetic>");
    it.claude("a", &[line("m1", midnight(), 1000), unknown, fast, failed]);
    let total = it.week().await.total;
    // Ten tokens sent, a hundred from the cache, a thousand back.
    assert_eq!(total.cost, 10 * 4000 + 100 * 200 + 1000 * 20_000);
    // Without a price in the list, it is not known and not nothing.
    assert_eq!((total.requests, total.unpriced), (3, 2));

    for agents in [false, true] {
        let ledger = it.workspace.usage(7, &Zone::default(), agents).unwrap();
        assert_eq!((ledger.total.requests, ledger.total.cost), (0, 0));
    }
    assert!(!it.home.path().join("usage").exists());
}

#[tokio::test]
async fn a_work_tree_that_is_gone_still_belongs_to_its_project() {
    let it = fixture().await;
    let tree = it.repo.path.with_file_name("tree");
    let path = tree.to_str().unwrap();
    it.repo.git(&["worktree", "add", "-q", "-b", "work", path]);
    it.claude_in(&tree, "a", &[line("m1", midnight(), 1)]);
    it.claude_in(Path::new("/nowhere"), "b", &[line("m2", midnight(), 2)]);
    let outputs = |view: TalkUsageView| -> Vec<(String, u64)> {
        let all = view.projects.into_iter();
        all.map(|item| (item.id, item.sum.output)).collect()
    };
    let expected = [(String::new(), 2), (it.id.clone(), 1)];
    assert_eq!(outputs(it.week().await), expected);
    it.repo.git(&["worktree", "remove", path]);
    let it = it.again();
    assert_eq!(outputs(it.week().await), expected);
}

#[tokio::test]
async fn codex_counts_as_well() {
    let it = fixture().await;
    it.codex("a", &codex_talk("a", None, &[(10, 1), (20, 2)]));
    // Forked after the first answer: it repeats what was before.
    let forked =
        json!({ "forked_from_id": "a", "originator": "Codex Desktop", "source": "vscode" });
    let mut copy = codex_talk("b", Some(forked), &[]);
    copy.truncate(1);
    copy.extend(codex_talk("a", None, &[(10, 1), (30, 4)]));
    it.codex("b", &copy);
    // The same numbers in a conversation that has nothing to do with it.
    it.codex("c", &codex_talk("c", None, &[(10, 1)]));
    // A task of this program, and a helper of it.
    it.task(&it.id, "task");
    it.codex("task", &codex_talk("task", None, &[(10, 64)]));
    let helper =
        json!({ "source": { "subagent": { "thread_spawn": { "parent_thread_id": "task" } } } });
    it.codex("helper", &codex_talk("helper", Some(helper), &[(10, 128)]));

    let view = it.week().await;
    assert_eq!((view.total.requests, view.total.output), (4, 8));
    assert_eq!(view.total.input, 70);
    let programs: Vec<_> = view
        .programs
        .iter()
        .map(|item| (item.program, item.sum.output))
        .collect();
    assert_eq!(programs, [(Program::Terminal, 4), (Program::Desktop, 4)]);
    keeps_no_words(&it, "codex");
}

#[tokio::test]
async fn codex_has_a_price_only_at_a_known_speed() {
    let it = fixture().await;
    // Nobody says at which speed: the model can have one of its own.
    let mut lines = codex_talk("a", None, &[(10, 1)]);
    // Of another conversation, which says nothing about this one.
    lines.insert(2, codex_speed("b", Some("default")));
    it.codex("a", &lines);
    let total = it.week().await.total;
    assert_eq!((total.requests, total.cost, total.unpriced), (1, 0, 1));

    let speeds = [(None, "a"), (Some("default"), "b"), (Some("priority"), "c")];
    for (speed, talk) in speeds {
        let mut lines = codex_talk(talk, None, &[(10, 1)]);
        lines.insert(2, codex_speed(talk, speed));
        it.codex(talk, &lines);
    }
    let total = it.week().await.total;
    assert_eq!((total.requests, total.unpriced), (3, 2));
    assert_eq!(total.cost, 10 * 5000 + 30_000);
}

/// The board shows the same conversations, and says the same of each.
#[tokio::test]
async fn the_board_knows_no_price_that_the_usage_does_not() {
    let it = fixture().await;
    let speeds = [("a", None), ("b", Some("default")), ("c", Some("priority"))];
    for (at, (talk, speed)) in (1..).zip(speeds) {
        let folder = json!({ "cwd": it.repo.path });
        let mut lines = codex_talk(talk, Some(folder.clone()), &[(10, at)]);
        lines[1]["payload"]["cwd"] = folder["cwd"].clone();
        // With the same words, one would be taken for a copy of the other.
        lines[2]["payload"]["content"][0]["text"] = json!(format!("Round list {talk}"));
        lines.insert(2, codex_speed(talk, speed));
        // Without a word in return, the board would put it into the trash.
        let done = json!({ "type": "task_complete", "last_agent_message": "Done." });
        lines.push(
            json!({ "timestamp": rfc3339(midnight()), "type": "event_msg", "payload": done }),
        );
        it.codex(talk, &lines);
    }
    let place = place_of(&it.repo.path);
    for (at, talk, speed) in [(4400, "d", "fast"), (4500, "e", "standard")] {
        let mut asked = user(at, json!(format!("Round list {talk}")));
        asked["cwd"] = json!(it.repo.path);
        let mut said = line(talk, midnight(), 1000);
        said["message"]["usage"]["speed"] = json!(speed);
        let file = place.join(format!("{talk}.jsonl"));
        it.write(file, &text(&[asked, said]));
    }

    let total = it.week().await.total;
    let work = it.workspace.work(&it.id, Lately::Week).await.unwrap();
    let mut costs: Vec<_> = work
        .actors
        .iter()
        .map(|view| (&*view.actor.id, view.totals.cost, view.totals.unpriced))
        .collect();
    costs.sort();
    let known = |cost| (Some(cost), 0);
    let (codex, claude) = (known(10 * 5000 + 2 * 30_000), known(20_060_000));
    let expected = [
        ("a", (None, 1)),
        ("b", codex),
        ("c", (None, 1)),
        ("d", (None, 1)),
        ("e", claude),
    ];
    let expected = expected.map(|(talk, (cost, unpriced))| (talk, cost, unpriced));
    assert_eq!(costs, expected);
    let sum: u64 = costs.iter().filter_map(|(_, cost, _)| *cost).sum();
    assert_eq!((total.requests, total.cost, total.unpriced), (5, sum, 3));
}

#[tokio::test]
async fn codex_can_report_without_an_answer() {
    let it = fixture().await;
    let mut lines = codex_talk("a", None, &[(100, 5)]);
    // Only how full the conversation is, such as after it was summed up.
    let full = json!({ "input_tokens": 0, "output_tokens": 0, "total_tokens": 900 });
    let info = json!({ "total_token_usage": full, "last_token_usage": full });
    let told = json!({ "type": "token_count", "info": info });
    lines.insert(
        2,
        json!({ "timestamp": rfc3339(midnight()), "type": "event_msg", "payload": told }),
    );
    // Written to the cache, which is a part of what was sent.
    let answers = lines.iter_mut();
    for line in
        answers.filter(|line| line["payload"]["info"]["last_token_usage"]["input_tokens"] == 100)
    {
        let last = &mut line["payload"]["info"]["last_token_usage"];
        last["cached_input_tokens"] = json!(60);
        last["cache_write_input_tokens"] = json!(10);
    }
    it.codex("a", &lines);
    let total = it.week().await.total;
    assert_eq!((total.requests, total.output), (1, 5));
    assert_eq!((total.input, total.cached), (100, 60));
}
