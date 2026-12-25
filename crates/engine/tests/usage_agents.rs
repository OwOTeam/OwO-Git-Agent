//! What tasks used, and whether a subscription or a key pays for it.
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
use owo_git_domain::usage::Paid;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewTask, Task, UsageView, Workspace};

struct Fixture {
    workspace: Arc<Workspace>,
    id: String,
    home: tempfile::TempDir,
    _repo: TestRepo,
}

/// The stand-ins behave as if they had a key under another name.
fn open(home: &Path, key: bool) -> Arc<Workspace> {
    let agents = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
    let program = |name: &str| {
        let real = agents.join(name);
        if !key {
            return real;
        }
        let other = home.join(format!("{name}-key"));
        std::os::unix::fs::symlink(real, &other).unwrap();
        other
    };
    let (claude, codex) = (program("claude"), program("codex"));
    let workspace = Workspace::open(Home::isolated_in(home)).unwrap();
    Arc::new(workspace.with_agents(&claude, &codex))
}

async fn fixture(key: bool) -> Fixture {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path(), key);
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
    async fn done(&self, agent: Agent, text: &str) -> Task {
        let new = NewTask {
            agent,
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
    let all = fixture(false).await;
    let task = all.done(Agent::Codex, "make it").await;
    assert_eq!(counted(&task), (6, 4, 2));
    let usage = all.usage();
    let sum = usage.total;
    assert_eq!((sum.requests, sum.input, sum.output), (1, 10, 2));
    // A subscription pays for it.
    assert_eq!(usage.models[0].paid, Some(Paid::Plan));
    assert_eq!((sum.cost, sum.unpriced), (0, 0));
}

#[tokio::test]
async fn the_next_turn_does_not_count_the_last_one_again() {
    let mut all = fixture(false).await;
    let first = all.done(Agent::Codex, "make it").await;
    // Also after a restart: Codex counts the whole conversation.
    all.workspace = open(all.home.path(), false);
    let more = all.workspace.say_to_task(&all.id, &first.id, "and more");
    more.await.unwrap();
    let second = all.ready(&first.id).await;
    let ((input, cached, output), before) = (counted(&second), counted(&first));
    let added = (input - before.0, cached - before.1, output - before.2);
    assert_eq!(added, (6, 4, 2));
}

#[tokio::test]
async fn a_key_costs_something() {
    let all = fixture(true).await;
    all.done(Agent::Codex, "make it").await;
    let usage = all.usage();
    assert_eq!(usage.models[0].paid, Some(Paid::Key));
    // 6 sent, 4 from the cache, 2 received.
    let cost = 6 * 5000 + 4 * 500 + 2 * 30_000;
    assert_eq!((usage.total.cost, usage.total.unpriced), (cost, 0));
}

#[tokio::test]
async fn claude_says_what_its_key_paid() {
    for key in [false, true] {
        let all = fixture(key).await;
        // The computer that runs this may send requests to another address,
        // and then nobody knows.
        let plans = all.workspace.plans(true).await.unwrap();
        let plan = plans.iter().find(|plan| plan.agent == Agent::Claude);
        let elsewhere = plan.unwrap().gateway;
        let task = all.done(Agent::Claude, "only talk").await;
        assert_eq!(task.tokens.output, 340);
        let usage = all.usage();
        let (paid, cost, unpriced) = match (elsewhere, key) {
            (true, _) => (None, 0, 1),
            (false, true) => (Some(Paid::Key), 12_500_000, 0),
            (false, false) => (Some(Paid::Plan), 0, 0),
        };
        assert_eq!(usage.models[0].paid, paid);
        assert_eq!((usage.total.cost, usage.total.unpriced), (cost, unpriced));
    }
}
