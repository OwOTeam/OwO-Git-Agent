//! Counting conversations outside of this program when something goes wrong, or
//! when somebody changes their mind.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::used::{DAY, allow, codex_speed, codex_talk, fixture, line, midnight, through};
use owo_git_domain::board::Agent;
use owo_git_domain::time::rfc3339;
use owo_git_domain::zone::Zone;
use owo_git_engine::workspace::Span;
use serde_json::{Value, json};

/// So many records that reading them takes a while, also on a fast computer.
const MANY: u64 = 3000;

/// Without the checks of the round, the old reading goes on with numbers that
/// are gone, and says that it failed.
#[tokio::test]
async fn no_and_yes_in_the_middle_of_a_reading() {
    let it = fixture().await;
    for number in 0..MANY {
        let answer = line(&format!("m{number}"), midnight(), 1);
        it.claude(&format!("t{number}"), &[answer]);
    }
    let workspace = Arc::clone(&it.workspace);
    let asked =
        tokio::spawn(async move { workspace.talk_usage(Span::Days(7), Zone::default()).await });
    // The first numbers are written down, and most records are still waiting.
    let kept = it.data().join("claude");
    while !kept.exists() {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let no = allow(Some(false), Some(true));
    it.workspace.save_settings(no).unwrap();
    assert!(!kept.exists());
    let yes = allow(Some(true), Some(true));
    it.workspace.save_settings(yes).unwrap();
    // The first time that it says it is finished, everything has to be there.
    let view = it.told_soon(Span::Days(7), Zone::default()).await;
    assert_eq!((view.failed, view.unread), (Vec::new(), 0));
    assert_eq!(view.total.requests, MANY);
    asked.await.unwrap().unwrap();
}

#[tokio::test]
async fn one_that_fails_does_not_stop_the_other() {
    let it = fixture().await;
    it.claude("a", &[line("m1", midnight(), 1)]);
    it.codex("x", &codex_talk("x", None, &[(10, 2)]));
    assert_eq!(it.sums().await, (2, 3));

    // A folder instead of a file can be neither read nor deleted as one.
    let it = it.again();
    let wrong = it.data().join("claude/2020-01.jsonl");
    std::fs::create_dir(&wrong).unwrap();
    let view = it.week().await;
    assert_eq!(view.failed, [Agent::Claude]);
    assert_eq!((view.total.requests, view.total.output), (1, 2));

    std::fs::remove_dir(wrong).unwrap();
    let view = it.week().await;
    assert_eq!((view.failed, view.total.output), (Vec::new(), 3));
}

#[tokio::test]
async fn what_could_not_be_written_down_is_not_lost() {
    let it = fixture().await;
    let (now, earlier) = (midnight(), midnight() - 40 * DAY);
    it.claude("a", &[line("m1", now, 1)]);
    assert_eq!(it.sums().await, (1, 1));

    // The month of the next answer cannot be written to.
    let month = format!("claude/{}.jsonl", &rfc3339(earlier)[..7]);
    let wrong = it.data().join(month);
    std::fs::create_dir(&wrong).unwrap();
    it.claude("b", &[line("m2", earlier, 2)]);
    let all = Span::Days(60);
    assert_eq!(
        it.told(all.clone(), Zone::default()).await.failed,
        [Agent::Claude]
    );

    std::fs::remove_dir(wrong).unwrap();
    let view = it.told(all.clone(), Zone::default()).await;
    assert_eq!((view.failed, view.total.output), (Vec::new(), 3));
    // Not only in memory: the next process knows it, without the record.
    it.workspace.stop_counting_talks();
    std::fs::remove_dir_all(it.home.path().join("agents/claude")).unwrap();
    let view = it.again().told(all, Zone::default()).await;
    assert_eq!((view.total.requests, view.total.output), (2, 3));
}

#[tokio::test]
async fn a_record_that_cannot_be_read_is_counted() {
    let it = fixture().await;
    it.codex("x", &codex_talk("x", None, &[(10, 2)]));
    let packed = "codex/sessions/2026/12/10/rollout-y.jsonl.zst";
    let packed = it.write(packed, "this was never packed");
    let view = it.week().await;
    assert_eq!((view.unread, view.total.requests), (1, 1));
    // Not only the first time.
    assert_eq!(it.week().await.unread, 1);
    std::fs::remove_file(packed).unwrap();
    assert_eq!(it.week().await.unread, 0);
}

/// A task that is deleted stands nowhere else than in this list.
#[tokio::test]
async fn a_list_of_tasks_that_cannot_be_read_stays_as_it_is() {
    let it = fixture().await;
    let deleted = it.task(&it.id, "deleted");
    it.claude("deleted", &[through("sdk-cli", line("m1", midnight(), 1))]);
    it.claude("other", &[line("m2", midnight(), 2)]);
    assert_eq!(it.sums().await, (1, 2));
    std::fs::remove_file(deleted).unwrap();

    let list = it.data().join("tasks.json");
    let whole = std::fs::read_to_string(&list).unwrap();
    let damaged = &whole[..whole.len() / 2];
    std::fs::write(&list, damaged).unwrap();
    let it = it.again();
    it.task(&it.id, "new");
    it.claude("new", &[through("sdk-cli", line("m3", midnight(), 4))]);
    let view = it.week().await;
    // Nobody knows that the first one was a task, and the page says so.
    assert_eq!(view.failed, [Agent::Claude, Agent::Codex]);
    assert_eq!(view.total.output, 3);
    assert_eq!(std::fs::read_to_string(&list).unwrap(), damaged);

    std::fs::write(&list, &whole).unwrap();
    let view = it.week().await;
    assert_eq!((view.failed, view.total.output), (Vec::new(), 2));
    let list = std::fs::read_to_string(&list).unwrap();
    assert!(list.contains("deleted") && list.contains("new"), "{list}");
}

/// Reading waits as long as nobody opens the other end of a pipe, which stands
/// here in place of a slow disk. It lies among the tasks of a project that is
/// not in the list, where nobody else looks.
#[cfg(unix)]
mod slow {
    use std::path::PathBuf;

    use common::used::Fixture;

    use super::*;

    fn pipe(it: &Fixture) -> PathBuf {
        let folder = it.home.path().join("tasks/a-project-that-was-removed");
        std::fs::create_dir_all(&folder).unwrap();
        let pipe = folder.join("slow.json");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success());
        pipe
    }

    /// Lets the reading go on. This waits until it has come to the pipe.
    async fn release(pipe: PathBuf) {
        let open = move || {
            let end = std::fs::OpenOptions::new().write(true).open(&pipe);
            std::fs::remove_file(&pipe).unwrap();
            drop(end.unwrap());
        };
        tokio::task::spawn_blocking(open).await.unwrap();
    }

    #[tokio::test]
    async fn says_that_it_still_reads() {
        let it = fixture().await;
        it.claude("a", &[line("m1", midnight(), 1)]);
        let pipe = pipe(&it);
        let span = Span::Days(7);
        for _ in 0..2 {
            let view = it
                .workspace
                .talk_usage(span.clone(), Zone::default())
                .await
                .unwrap();
            assert!(view.reading.is_some());
            assert_eq!(view.total.requests, 0);
        }
        release(pipe).await;
        let view = it.told_soon(span, Zone::default()).await;
        assert_eq!((view.failed.len(), view.total.requests), (0, 1));
    }

    #[tokio::test]
    async fn hears_a_no_before_there_is_anything_to_delete() {
        let it = fixture().await;
        it.claude("a", &[line("m1", midnight(), 1)]);
        it.codex("x", &codex_talk("x", None, &[(10, 2)]));
        let pipe = pipe(&it);
        let view = it
            .workspace
            .talk_usage(Span::Days(7), Zone::default())
            .await
            .unwrap();
        assert!(view.reading.is_some());
        let no = allow(Some(false), Some(true));
        it.workspace.save_settings(no).unwrap();
        release(pipe).await;
        let view = it.told_soon(Span::Days(7), Zone::default()).await;
        assert_eq!((view.agents, view.total.output), (vec![Agent::Codex], 2));
        assert!(!it.data().join("claude").exists());
    }
}

/// Conversations that have parted can reach the same sums.
#[tokio::test]
async fn branches_of_codex_with_the_same_sums_are_two() {
    let it = fixture().await;
    let common = codex_talk("a", None, &[(100, 5)]);
    // What it says after that, and the sums go on.
    let next = codex_talk("a", None, &[(100, 5), (10, 1), (10, 1)]).split_off(common.len());
    // Each answer is told twice.
    let (one, two) = next.split_at(2);
    // Copied, and then on its own. Codex writes a line in between.
    let branch = |talk: &str, of: &str, begun: &[Value], own: &[Value]| {
        let mut all = codex_talk(talk, Some(json!({ "forked_from_id": of })), &[]);
        all.truncate(1);
        all.extend_from_slice(begun);
        all.push(codex_speed(talk, None));
        all.extend_from_slice(own);
        all
    };
    let first = [&common, one, two].concat();
    let second = branch("b", "a", &common, one);
    let third = branch("c", "b", &second, two);
    it.codex("a", &first);
    assert_eq!(it.sums().await, (3, 7));
    it.codex("b", &second);
    assert_eq!(it.sums().await, (4, 8));
    it.codex("c", &third);
    assert_eq!(it.sums().await, (5, 9));
    // All of them once more, in one go.
    std::fs::remove_dir_all(it.data()).unwrap();
    assert_eq!(it.again().sums().await, (5, 9));
}
