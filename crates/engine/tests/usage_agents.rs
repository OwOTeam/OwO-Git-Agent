//! What tasks used, as the agents tell it.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::board::Agent;
use owo_git_domain::model::AgentPolicy;
use owo_git_domain::task::{Permission, State};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewTask, Task, UsageView, Workspace};

struct Fixture {
    workspace: Arc<Workspace>,
    id: String,
    home: tempfile::TempDir,
    _repo: TestRepo,
}

fn open(home: &Path) -> Arc<Workspace> {
    let agents = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
    let workspace = Workspace::open(Home::isolated_in(home)).unwrap();
    Arc::new(workspace.with_agents(&agents.join("claude"), &agents.join("codex")))
}

async fn fixture() -> Fixture {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path());
    let repo = TestRepo::new();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.agent_policy = AgentPolicy::Allow;
    let id = workspace.update(entry).unwrap().id;
    Fixture {
        workspace,
        id,
        home,
        _repo: repo,
    }
}

impl Fixture {
    async fn done(&self, text: &str) -> Task {
        let new = NewTask {
            agent: Agent::Codex,
            permission: Permission::Full,
            tree: false,
            push: false,
            model: None,
            text: text.to_owned(),
            check: None,
            card: None,
        };
        let task = self.workspace.begin_task(&self.id, new).await.unwrap();
        self.ready(&task.id).await
    }

    async fn ready(&self, task: &str) -> Task {
        for _ in 0..1500 {
            let now = self.workspace.task(&self.id, task).unwrap();
            if now.state == State::Ready {
                return now;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{:?}", self.workspace.task(&self.id, task));
    }

    fn usage(&self) -> UsageView {
        self.workspace.usage(1, 0, true).unwrap()
    }
}

/// Without the cache, from the cache, and received.
fn counted(task: &Task) -> (u64, u64, u64) {
    (task.tokens.input, task.tokens.cached, task.tokens.output)
}

#[tokio::test]
async fn a_report_that_comes_again_is_counted_once() {
    let all = fixture().await;
    let task = all.done("make it").await;
    assert_eq!(counted(&task), (6, 4, 2));
    let sum = all.usage().total;
    assert_eq!((sum.requests, sum.input, sum.output), (1, 10, 2));
}

#[tokio::test]
async fn the_next_turn_does_not_count_the_last_one_again() {
    let mut all = fixture().await;
    let first = all.done("make it").await;
    // Also after a restart: Codex counts the whole conversation.
    all.workspace = open(all.home.path());
    let more = all.workspace.say_to_task(&all.id, &first.id, "and more");
    more.await.unwrap();
    let second = all.ready(&first.id).await;
    let ((input, cached, output), before) = (counted(&second), counted(&first));
    let added = (input - before.0, cached - before.1, output - before.2);
    assert_eq!(added, (6, 4, 2));
}
