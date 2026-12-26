//! What a project has used from its beginning, out of conversations and of the
//! ledger. All records are made up.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::talks::{place_of, turn};
use common::used::{
    DAY, Fixture, WORDS, allow, codex_talk, fixture, line, midnight, text, through,
};
use owo_git_domain::board::Agent;
use owo_git_domain::time::{rfc3339, seconds};
use owo_git_domain::usage::Tokens;
use owo_git_domain::usage::project::{Amount, Spender};
use owo_git_domain::zone::Zone;
use owo_git_engine::workspace::{ProjectTokens, Span};
use owo_git_engine::zone::zone;
use serde_json::{Value, json};

/// Of each line: ten new, a hundred from the cache.
const LINE: u64 = 110;

fn day(at: i64) -> String {
    rfc3339(at)[..10].to_owned()
}

/// The four kinds are the total, and so is every list.
fn all(view: &ProjectTokens) -> u64 {
    let sum = |amounts: &mut dyn Iterator<Item = Amount>| {
        let mut tokens = Tokens::default();
        amounts.for_each(|amount| tokens += amount.tokens);
        tokens
    };
    let total = view.total.tokens;
    assert_eq!(sum(&mut view.months.iter().map(|one| one.amount)), total);
    assert_eq!(sum(&mut view.models.iter().map(|one| one.amount)), total);
    assert_eq!(sum(&mut view.spenders.iter().map(|one| one.amount)), total);
    let kinds = total.input + total.cached + total.cache_write + total.output;
    assert_eq!(view.total.all(), kinds);
    kinds
}

fn talks(view: &ProjectTokens) -> Vec<(&str, u64, bool)> {
    let talks = view.talks.iter();
    talks
        .map(|talk| (&*talk.talk, talk.amount.all(), talk.task))
        .collect()
}

#[tokio::test]
async fn every_answer_counts_once_wherever_it_stands() {
    let it = fixture().await;
    let at = midnight();
    it.claude("a", &[line("m1", at, 1), line("m2", at + 1, 2)]);
    // Copied, held with another program, and a helper.
    let other = through("claude-desktop", line("m3", at + 2, 4));
    it.claude("b", &[line("m2", at + 1, 2), other]);
    it.claude("a/subagents/agent-x", &[line("m4", at + 3, 8)]);
    // In a further folder of the project, and in one of somebody else.
    let tree = it.repo.path.with_file_name("tree");
    let path = tree.to_str().unwrap();
    it.repo.git(&["worktree", "add", "-q", "-b", "work", path]);
    it.claude_in(&tree, "c", &[line("m5", at + 4, 16)]);
    it.claude_in(Path::new("/nowhere"), "d", &[line("m6", at, 1000)]);
    // A task has a record as well. What it used is in the ledger, also when the
    // task itself is gone.
    let task = it.task(&it.id, "task");
    it.claude("task", &[through("sdk-cli", line("m7", at, 32))]);
    it.spend("claude-code", "task", at, [10, 100, 7, 32]);
    // A question to this program.
    it.spend("anthropic", "chat", at - 40 * DAY, [1, 0, 0, 1]);

    let view = it.whole().await;
    let expected = 5 * LINE + (1 + 2 + 4 + 8 + 16) + 149 + 2;
    assert_eq!(all(&view), expected);
    assert_eq!((view.total.requests, view.total.untold), (7, 0));
    assert_eq!(view.total.tokens.cache_write, 7);
    let spenders: Vec<_> = view.spenders.iter().map(|one| one.by).collect();
    assert_eq!(spenders, [Spender::Claude, Spender::Own]);
    assert_eq!(view.since, Some(day(at - 40 * DAY)));
    let months: Vec<&str> = view.months.iter().map(|one| &*one.month).collect();
    let (last, first) = (day(at), day(at - 40 * DAY));
    assert_eq!(months, [&last[..7], &first[..7]]);
    let expected = [
        ("a", 3 * LINE + 11, false),
        ("task", LINE + 32, true),
        ("c", LINE + 16, false),
        ("b", LINE + 4, false),
    ];
    assert_eq!(talks(&view), expected);

    // Read again, by another process that does not know how far this one was,
    // and without the task and the further folder.
    let total = view.total;
    assert_eq!(it.whole().await.total, total);
    it.repo.git(&["worktree", "remove", path]);
    std::fs::remove_file(task).unwrap();
    let it = it.again();
    assert_eq!(it.whole().await.total, total);
}

#[tokio::test]
async fn a_record_that_is_gone_takes_nothing_with_it() {
    let it = fixture().await;
    let at = midnight();
    let old = at - 900 * DAY;
    let lines = [line("m1", old, 1), line("m2", at, 2)];
    let file = it.claude("a", &lines);
    it.codex("x", &codex_talk("x", None, &[(10, 2)]));
    let view = it.whole().await;
    // The list by day ends after 400 days, and this one does not. Codex works in
    // another folder.
    assert_eq!((all(&view), view.since), (2 * LINE + 3, Some(day(old))));
    assert_eq!(it.sums().await, (2, 4));

    std::fs::remove_file(file).unwrap();
    assert_eq!(it.whole().await.total, view.total);
    it.workspace.stop_counting_talks();
    let it = it.again();
    let view = it.whole().await;
    assert_eq!(all(&view), 2 * LINE + 3);
    // It is still in the list, but nobody knows what it was called.
    let talk = &view.talks[0];
    assert_eq!((&*talk.talk, &talk.title, talk.open), ("a", &None, false));
    assert!(!it.kept().contains(WORDS));
}

#[tokio::test]
async fn without_permission_only_the_ledger_is_known() {
    let it = fixture().await;
    let at = midnight();
    it.claude("a", &[line("m1", at, 1)]);
    it.spend("claude-code", "task", at, [1, 2, 3, 4]);
    it.workspace.save_settings(allow(None, None)).unwrap();
    let view = it.whole().await;
    assert_eq!((view.agents.len(), all(&view)), (0, 10));
    assert!(view.talks.is_empty() && view.earlier.is_none());
    assert!(!it.data().exists());

    it.workspace.save_settings(allow(Some(true), None)).unwrap();
    let view = it.whole().await;
    assert_eq!(view.agents, [Agent::Claude]);
    assert_eq!(all(&view), 10 + LINE + 1);

    // No means no: what was counted of the conversations is gone, too.
    it.workspace
        .save_settings(allow(Some(false), None))
        .unwrap();
    assert_eq!(all(&it.whole().await), 10);
    assert!(
        it.workspace
            .project_tokens("unknown", Zone::default())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn nothing_found_is_not_the_same_as_nothing_used() {
    let it = fixture().await;
    let view = it.whole().await;
    assert_eq!((view.total.requests, &view.since), (0, &None));
    // Stopped before it said anything about its tokens.
    it.spend("anthropic", "chat", midnight(), [0; 4]);
    let folder = it.home.path().join("usage");
    let file = folder.join(format!("{}.jsonl", &rfc3339(midnight())[..7]));
    let line = std::fs::read_to_string(&file).unwrap();
    let mut line: Value = serde_json::from_str(&line).unwrap();
    line["tokens"] = Value::Null;
    std::fs::write(file, format!("{line}\n")).unwrap();
    let total = it.whole().await.total;
    assert_eq!((total.requests, total.untold), (1, 1));
}

/// The user looks back in winter, when their clock is one hour ahead of UTC. In
/// summer, it was two hours ahead.
#[tokio::test]
async fn a_night_in_summer_has_the_day_of_its_own_clock() {
    let it = fixture().await;
    let berlin = zone(Some("Europe/Berlin"), 60).unwrap();
    // Half past midnight on the first of July.
    let at = seconds("2026-06-30T22:30:00Z").unwrap();
    it.claude("a", &[line("m1", at, 5)]);
    it.spend("claude-code", "task", at, [1, 2, 3, 4]);
    for (day, requests) in [("2026-06-30", 0), ("2026-07-01", 1), ("2026-07-02", 0)] {
        let ledger = it.workspace.usage_day(day, &berlin, true).await.unwrap();
        let talks = it.told(Span::Day(day.to_owned()), berlin.clone()).await;
        for (total, days) in [
            (ledger.usage.total, ledger.usage.days),
            (talks.total, talks.days),
        ] {
            assert_eq!(total.requests, requests, "{day}");
            let days: Vec<String> = days.into_iter().map(|item| item.day).collect();
            assert_eq!(days, vec![day; requests as usize]);
        }
    }
    let whole = it.workspace.project_tokens(&it.id, berlin).await.unwrap();
    assert_eq!((whole.reading.is_none(), whole.total.requests), (true, 2));
    assert_eq!(whole.since.as_deref(), Some("2026-07-01"));
    assert_eq!(
        (whole.months.len(), &*whole.months[0].month),
        (1, "2026-07")
    );
}

/// Empty commits of the user on these days.
fn commits(it: &Fixture, days: impl Iterator<Item = i64>, more: &[&str]) {
    for at in days {
        let date = format!("--date=@{} +0000", at + 3600);
        let args = ["commit", "-q", "--allow-empty", "-m", "work", &date];
        it.repo.git(&[&args[..], more].concat());
    }
}

#[tokio::test]
async fn the_time_before_the_first_record_is_estimated() {
    let it = fixture().await;
    let first = midnight() - 6 * DAY;
    it.claude("a", &[line("m1", first + 60, 490)]);
    let days = |range: std::ops::Range<i64>| range.map(move |day| first + day * DAY);
    commits(&it, days(0..3), &[]);
    commits(&it, days(-3..-1), &[]);
    // Work of somebody else says nothing about the agents of the user.
    commits(
        &it,
        days(-9..-4),
        &["--author=Somebody <somebody@example.com>"],
    );
    let earlier = it.whole().await.earlier.unwrap();
    assert_eq!((&*earlier.before, earlier.days), (&*day(first), 2));
    // Three days are too few to compare with.
    assert_eq!(earlier.guess, None);

    commits(&it, days(3..6), &[]);
    let view = it.whole().await;
    let guess = view.earlier.unwrap().guess.unwrap();
    assert_eq!((guess.tokens, guess.average, guess.compared), (200, 100, 6));
    // It never gets into what was found.
    assert_eq!(view.total.all(), 600);
}

#[tokio::test]
async fn a_conversation_has_a_name_and_can_be_opened() {
    let it = fixture().await;
    let place = place_of(&it.repo.path);
    let write = |talk: &str, title: &str, turns: &[Vec<Value>]| {
        let mut events = turns.concat();
        events[0]["cwd"] = json!(it.repo.path);
        events.insert(0, json!({ "type": "custom-title", "customTitle": title }));
        it.write(place.join(format!("{talk}.jsonl")), &text(&events));
    };
    let first = turn(4000, "Import the customers");
    write("a-old", "Import", std::slice::from_ref(&first));
    // Claude Code went on in another file, and copied what was said last.
    let next = turn(3900, "Now the suppliers");
    write("b-new", "Import all", &[first, next]);
    write("c", "Sign-in", &[turn(3800, "Sign-in")]);

    let view = it.whole().await;
    let told: Vec<_> = view
        .talks
        .iter()
        .map(|talk| (&*talk.talk, talk.title.as_deref(), talk.open))
        .collect();
    let expected = [
        ("b-new", Some("Import all"), true),
        ("c", Some("Sign-in"), true),
    ];
    assert_eq!(told, expected);
    assert_eq!(view.talks[0].amount.requests, 2);
    let page = it
        .workspace
        .work_of(&it.id, Agent::Claude, "b-new", None, 1);
    assert!(page.await.is_ok());
}
