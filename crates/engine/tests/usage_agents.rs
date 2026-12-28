//! What tasks used, and whether a subscription or a key pays for it.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::agent_model::AgentModel;
use owo_git_domain::board::Agent;
use owo_git_domain::model::AgentPolicy;
use owo_git_domain::task::{Permission, State};
use owo_git_domain::usage::Paid;
use owo_git_domain::zone::Zone;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewTask, PlanChange, Program, Task, UsageView, Workspace};
use serde_json::json;

struct Fixture {
    workspace: Arc<Workspace>,
    id: String,
    home: tempfile::TempDir,
    repo: TestRepo,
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
        repo,
    }
}

impl Fixture {
    async fn done(&self, agent: Agent, text: &str) -> Task {
        let task = self.begin(agent, text).await;
        self.ready(&task.id).await
    }

    async fn begin(&self, agent: Agent, text: &str) -> Task {
        let new = NewTask {
            agent,
            permission: Permission::Full,
            tree: false,
            push: false,
            model: None,
            seen_model: None,
            text: text.to_owned(),
            check: None,
            card: None,
            route: None,
            seen_route: None,
            seen_board: None,
        };
        self.workspace.begin_task(&self.id, new).await.unwrap()
    }

    async fn ready(&self, task: &str) -> Task {
        self.reaches(task, State::Ready).await
    }

    async fn reaches(&self, task: &str, state: State) -> Task {
        for _ in 0..1500 {
            let now = self.workspace.task(&self.id, task).unwrap();
            if now.state == state {
                return now;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{:?}", self.workspace.task(&self.id, task));
    }

    /// The computer that runs this may send the requests of Claude Code to
    /// another address, and then nobody knows who pays.
    async fn elsewhere(&self) -> bool {
        let plans = self.workspace.plans(true).await.unwrap();
        let plan = plans.iter().find(|plan| plan.agent == Program::Claude);
        plan.unwrap().gateway
    }

    fn usage(&self) -> UsageView {
        self.workspace.usage(1, &Zone::default(), true).unwrap()
    }
}

/// These two tests deliberately keep spending credits at 100% usage.
async fn using_credits() -> Fixture {
    let all = fixture(false).await;
    let change = PlanChange {
        keep_week: Some(0),
        ..PlanChange::default()
    };
    all.workspace
        .change_plan(Program::Codex, &change)
        .await
        .unwrap();
    all
}

#[tokio::test]
async fn credits_beside_the_subscription_are_charged() {
    let all = using_credits().await;
    let data = all.workspace.home().data.clone();
    std::fs::create_dir_all(&data).unwrap();
    let begin = async |all: &Fixture| {
        let new = NewTask {
            agent: Agent::Codex,
            permission: Permission::Full,
            tree: false,
            push: false,
            model: Some(AgentModel {
                model: Some("gpt-5.5".into()),
                effort: None,
            }),
            seen_model: None,
            text: "beyond the plan".to_owned(),
            check: None,
            card: None,
            route: None,
            seen_route: None,
            seen_board: None,
        };
        let task = all.workspace.begin_task(&all.id, new).await.unwrap();
        all.ready(&task.id).await;
    };
    let paid = |all: &Fixture| -> Vec<_> {
        let models = all.usage().models.into_iter();
        models
            .map(|model| (model.paid, model.sum.cost > 0))
            .collect()
    };
    // Nobody knew before that the plan was used up, so it is not said.
    begin(&all).await;
    assert_eq!(paid(&all), [(None, false)]);
    std::fs::write(data.join("credits-codex"), "100").unwrap();
    let plans = all.workspace.plans(true).await.unwrap();
    let codex = plans
        .iter()
        .find(|plan| plan.agent == Program::Codex)
        .unwrap();
    let credits = codex.credits.as_ref().unwrap();
    assert_eq!(credits.left.as_deref(), Some("1240"));
    begin(&all).await;
    let mut found = paid(&all);
    found.sort();
    assert_eq!(found, [(None, false), (Some(Paid::Credits), true)]);
}

#[tokio::test]
async fn credits_that_nobody_mentions_are_not_free() {
    let all = using_credits().await;
    // The plan is used up, and Codex leaves out whether there are credits.
    all.done(Agent::Codex, "beyond the plan in silence").await;
    let usage = all.usage();
    assert_eq!((usage.models[0].paid, usage.models[0].sum.cost), (None, 0));

    // The last look knew of some, so that still counts.
    let data = all.workspace.home().data.clone();
    std::fs::write(data.join("credits-codex"), "100").unwrap();
    all.workspace.plans(true).await.unwrap();
    all.done(Agent::Codex, "beyond the plan in silence").await;
    let paid: Vec<_> = all.usage().models.iter().map(|model| model.paid).collect();
    assert!(paid.contains(&Some(Paid::Credits)), "{paid:?}");
    let plans = all.workspace.plans(false).await.unwrap();
    let codex = plans.iter().find(|plan| plan.agent == Program::Codex);
    assert!(codex.unwrap().credits.is_some());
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

/// Claude Code goes on counting from there in every later process.
#[tokio::test]
async fn what_was_used_in_a_terminal_belongs_to_no_turn() {
    let all = fixture(false).await;
    let task = all.done(Agent::Claude, "only talk").await;
    let one = (1200, 8000, 340);
    assert_eq!(counted(&task), one);
    // The user goes on in a terminal, and ends it there.
    let used = json!({ "inputTokens": 50_000, "outputTokens": 900, "costUSD": 0.1,
        "cacheReadInputTokens": 7, "cacheCreationInputTokens": 7 });
    let left = all.repo.path.join(".git/stand-in-claude-spent");
    std::fs::write(left, json!({ "claude-test": used }).to_string()).unwrap();
    for turns in 2..=3 {
        let more = all.workspace.say_to_task(&all.id, &task.id, "only talk");
        more.await.unwrap();
        let task = all.ready(&task.id).await;
        let together = (one.0 * turns, one.1 * turns, one.2 * turns);
        assert_eq!(counted(&task), together);
    }
    let total = all.usage().total;
    assert_eq!((total.requests, total.output), (3, 3 * 340));

    // It no longer says where it begins. A sum with the terminal in it must not
    // be taken for this turn, so nobody knows what this one has used.
    std::fs::write(all.repo.path.join(".git/stand-in-claude-silent"), "").unwrap();
    let more = all.workspace.say_to_task(&all.id, &task.id, "only talk");
    more.await.unwrap();
    all.ready(&task.id).await;
    let total = all.usage().total;
    assert_eq!((total.requests, total.output), (4, 3 * 340));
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
        let elsewhere = all.elsewhere().await;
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

/// Without its last message, Claude Code has not said what it used.
#[tokio::test]
async fn a_turn_that_breaks_off_is_written_down() {
    for (key, text) in [
        (true, "break off"),
        (false, "break off"),
        (true, "break off slowly"),
    ] {
        let all = fixture(key).await;
        let known = !key && !all.elsewhere().await;
        let task = all.begin(Agent::Claude, text).await;
        all.reaches(&task.id, State::Failed).await;
        let usage = all.usage();
        assert_eq!((usage.total.requests, usage.total.output), (1, 0), "{text}");
        assert_eq!(usage.models[0].model, "claude-test");
        // A subscription pays for all of it. Otherwise the sum is too low.
        assert_eq!(usage.total.unpriced, u64::from(!known), "{key} {text}");
    }
}

/// Somebody signs in with a key while the conversation waits.
#[tokio::test]
async fn each_turn_is_paid_by_whoever_is_signed_in_then() {
    for (agent, name) in [(Agent::Claude, "claude"), (Agent::Codex, "codex")] {
        let mut all = fixture(false).await;
        let agents = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
        let programs = ["claude", "codex"].map(|name| {
            let place = all.home.path().join(format!("some-{name}"));
            std::os::unix::fs::symlink(agents.join(name), &place).unwrap();
            place
        });
        let workspace = Workspace::open(Home::isolated_in(all.home.path())).unwrap();
        all.workspace = Arc::new(workspace.with_agents(&programs[0], &programs[1]));
        let elsewhere = agent == Agent::Claude && all.elsewhere().await;
        let task = all.done(agent, "only talk").await;
        let place = format!("some-{name}.signed-in-with-a-key");
        std::fs::write(all.home.path().join(place), "").unwrap();
        let more = all
            .workspace
            .say_to_task(&all.id, &task.id, "only talk more");
        more.await.unwrap();
        all.ready(&task.id).await;
        let mut paid: Vec<_> = all.usage().models.iter().map(|one| one.paid).collect();
        paid.sort();
        let both = vec![Some(Paid::Plan), Some(Paid::Key)];
        assert_eq!(paid, if elsewhere { vec![None] } else { both }, "{name}");
    }
}
