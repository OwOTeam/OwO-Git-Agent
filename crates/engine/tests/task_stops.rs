//! A stop also reaches a task between two rounds, when no agent and no check
//! is there to hear it.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::board::Agent;
use owo_git_domain::model::AgentPolicy;
use owo_git_domain::task::{Check, Permission, State, Step};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewTask, Task, Workspace};

const PAUSE: Duration = Duration::from_millis(20);

#[tokio::test]
async fn a_stop_between_two_rounds_counts() {
    let home = tempfile::tempdir().unwrap();
    let codex = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
    let ws = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let ws = Arc::new(ws.with_agents(Path::new("/no/claude"), &codex));
    let repo = TestRepo::new();
    let mut entry = ws.add(&repo.path).await.unwrap();
    entry.agent_policy = AgentPolicy::Allow;
    let id = ws.update(entry).unwrap().id;
    // The next round begins, but its agent does not answer yet.
    repo.write("slow-resume", "");
    let task = NewTask {
        card: None,
        route: None,
        seen_route: None,
        seen_board: None,
        agent: Agent::Codex,
        permission: Permission::Manual,
        tree: false,
        push: false,
        model: None,
        seen_model: None,
        text: "go".to_owned(),
        check: Some(Check {
            command: "false".to_owned(),
            rounds: 3,
        }),
    };
    let task = ws.begin_task(&id, task).await.unwrap().id;
    let resuming = repo.path.join("resuming");
    for _ in 0..1500 {
        if resuming.exists() {
            break;
        }
        tokio::time::sleep(PAUSE).await;
    }
    assert!(resuming.exists());
    ws.stop_task(&id, &task).await.unwrap();
    std::fs::remove_file(repo.path.join("slow-resume")).unwrap();
    let stopped = ended(&ws, &id, &task).await;
    assert_eq!(stopped.state, State::Stopped, "{:?}", stopped.steps);
    let checks = stopped.steps.iter();
    let checks = checks.filter(|step| matches!(step, Step::Check { .. }));
    assert_eq!(checks.count(), 1);

    // It is no stop for ever.
    ws.say_to_task(&id, &task, "go on").await.unwrap();
    let again = ended(&ws, &id, &task).await;
    assert_eq!(again.state, State::Ready, "{:?}", again.steps);
}

async fn ended(ws: &Workspace, id: &str, task: &str) -> Task {
    for _ in 0..1500 {
        let now = ws.task(id, task).unwrap();
        if !now.state.is_active() {
            return now;
        }
        tokio::time::sleep(PAUSE).await;
    }
    panic!("{:?}", ws.task(id, task));
}
