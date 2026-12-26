//! What is counted of conversations outside of this program.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::used::{
    DAY, Fixture, OPUS, WORDS, allow, codex_talk, fixture, line, midnight, open, text, through,
};
use owo_git_domain::board::Agent;
use owo_git_domain::time::rfc3339;
use owo_git_domain::usage::talks::Program;
use owo_git_engine::workspace::{Span, TalkUsageView};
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
    let kept = it.kept();
    assert!(!kept.is_empty() && !kept.contains(WORDS), "{kept}");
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

    // The user goes on in a terminal. The next turn of the task may count that.
    it.claude("task", &[ours("m1", 1), line("m5", at + 9, 16)]);
    // And then in a copy.
    it.claude("copy", &[line("m1", at, 1), line("m6", at + 10, 32)]);
    assert_eq!(it.sums().await, (2, 40));

    // The task is deleted. What it used stays in the ledger.
    std::fs::remove_file(task).unwrap();
    let again = Fixture {
        workspace: open(&it.home),
        ..it
    };
    assert_eq!(again.sums().await, (2, 40));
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
    let it = Fixture {
        workspace: open(&it.home),
        ..it
    };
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
    let it = Fixture {
        workspace: open(&it.home),
        ..it
    };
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
        let view = it.told(Span::Day(day(at)), offset).await;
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
        assert!(it.workspace.talk_usage(span, 0).await.is_err());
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
        let ledger = it.workspace.usage(7, 0, agents).unwrap();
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
    let it = Fixture {
        workspace: open(&it.home),
        ..it
    };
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
    assert!(view.total.cost > 0 && view.total.unpriced == 0);
}
