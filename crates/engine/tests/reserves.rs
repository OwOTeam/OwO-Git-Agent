//! Reserve enforcement without a browser, a real agent or a real subscription.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::board::Agent;
use owo_git_domain::model::AgentPolicy;
use owo_git_domain::task::{Check, Permission, State, Step};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewTask, PlanChange, PlanView, Program, Task, Workspace};

struct World {
    home: tempfile::TempDir,
    repo: TestRepo,
    ws: Arc<Workspace>,
    id: String,
}

fn open(home: &Path) -> Arc<Workspace> {
    let codex = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
    let ws = Workspace::open(Home::isolated_in(home)).unwrap();
    Arc::new(
        ws.with_agents(Path::new("/no/claude"), &codex)
            .with_speaker(&home.join("say")),
    )
}

fn new(text: &str) -> NewTask {
    NewTask {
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
        text: text.to_owned(),
        check: None,
    }
}

impl World {
    async fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let say = home.path().join("say");
        std::fs::write(&say, "#!/bin/sh\necho \"$@\" >> \"$0.log\"\n").unwrap();
        std::fs::set_permissions(&say, std::fs::Permissions::from_mode(0o755)).unwrap();
        let ws = open(home.path());
        let repo = TestRepo::new();
        let mut entry = ws.add(&repo.path).await.unwrap();
        entry.agent_policy = AgentPolicy::Allow;
        let id = ws.update(entry).unwrap().id;
        Self { ws, repo, home, id }
    }

    fn used(&self, percent: u8) {
        std::fs::write(self.home.path().join("credits-codex"), percent.to_string()).unwrap();
    }

    async fn change(&self, change: PlanChange) -> PlanView {
        self.ws.change_plan(Program::Codex, &change).await.unwrap()
    }

    async fn until(&self, id: &str, state: State) -> Task {
        for _ in 0..500 {
            let task = self.ws.task(&self.id, id).unwrap();
            if task.state == state {
                return task;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{:?}", self.ws.task(&self.id, id));
    }
}

#[tokio::test]
async fn first_task_waits_before_creating_a_tree_and_exceptions_survive_restart() {
    let mut world = World::new().await;
    world.used(95);
    let task = || NewTask {
        tree: true,
        ..new("test")
    };
    let error = world.ws.begin_task(&world.id, task()).await.unwrap_err();
    assert_eq!(error.code, "agent_reserve_reached");
    assert!(world.ws.tasks(&world.id).unwrap().is_empty());
    assert!(!world.home.path().join("worktrees").exists());
    let missing = PlanChange {
        allow_until_reset: Some(true),
        ..PlanChange::default()
    };
    assert!(
        world
            .ws
            .change_plan(Program::Codex, &missing)
            .await
            .is_err()
    );
    let outdated = PlanChange {
        allow_until_reset: Some(true),
        seen_reset: Some("2000-01-01T04:00:00Z".into()),
        ..PlanChange::default()
    };
    assert!(
        world
            .ws
            .change_plan(Program::Codex, &outdated)
            .await
            .is_err()
    );
    let mut answer = PlanChange {
        seen_reset: Some(error.detail.clone()),
        ..PlanChange::default()
    };
    let read = world.change(answer.clone()).await;
    assert!(read.guard.reserve.unwrap().seen);
    assert!(world.ws.begin_task(&world.id, task()).await.is_err());
    answer.allow_until_reset = Some(true);
    let allowed = world.change(answer).await;
    assert_eq!(allowed.guard.allowed_until, Some(error.detail));
    world.ws = open(world.home.path());
    let task = world
        .ws
        .begin_task(&world.id, new("only talk"))
        .await
        .unwrap();
    world.until(&task.id, State::Ready).await;
    let back = world
        .change(PlanChange {
            allow_until_reset: Some(false),
            ..PlanChange::default()
        })
        .await;
    assert!(back.guard.allowed_until.is_none());
    let again = world.ws.say_to_task(&world.id, &task.id, "more").await;
    assert_eq!(again.unwrap_err().code, "agent_reserve_reached");
    let log = world.home.path().join("say.log");
    let text = std::fs::read_to_string(log).unwrap();
    assert_eq!(text.lines().count(), 1);
    assert!(text.contains("Codex") && text.contains("5%"));
}

#[tokio::test]
async fn completes_the_file_and_stops_before_a_check_or_another_turn() {
    let world = World::new().await;
    let mut ask = new("write a file");
    ask.check = Some(Check {
        command: "exit 1".into(),
        rounds: 1,
    });
    let task = world.ws.begin_task(&world.id, ask).await.unwrap();
    let waiting = world.until(&task.id, State::Asking).await;
    let Some(Step::Request { id, .. }) = waiting.steps.last() else {
        panic!()
    };
    world.used(96);
    world.ws.plans(true).await.unwrap();
    assert_eq!(
        world.ws.task(&world.id, &task.id).unwrap().state,
        State::Asking
    );
    world
        .ws
        .answer_task(&world.id, &task.id, id, true)
        .await
        .unwrap();
    let paused = world.until(&task.id, State::Stopped).await;
    assert!(world.repo.path.join("hello.txt").is_file());
    assert_eq!(paused.tries, 0);
    assert!(
        !paused
            .steps
            .iter()
            .any(|step| matches!(step, Step::Check { .. }))
    );
    let Some(Step::Problem { code, detail }) = paused.steps.last() else {
        panic!()
    };
    assert_eq!(code, "agent_reserve_reached");
    world
        .change(PlanChange {
            allow_until_reset: Some(true),
            seen_reset: Some(detail.clone()),
            ..PlanChange::default()
        })
        .await;
    world
        .ws
        .say_to_task(&world.id, &task.id, "only talk")
        .await
        .unwrap();
    let ready = world.until(&task.id, State::Ready).await;
    assert_eq!(paused.conversation, ready.conversation);
}

#[tokio::test]
async fn a_sparse_reading_counts_and_remind_only_and_zero_do_not_block() {
    let world = World::new().await;
    let start = world
        .ws
        .begin_task(&world.id, new("beyond the plan"))
        .await
        .unwrap();
    let paused = world.until(&start.id, State::Stopped).await;
    assert!(paused.tokens.output > 0);
    world.used(100);
    let warn = world
        .change(PlanChange {
            stop_at_reserve: Some(false),
            ..PlanChange::default()
        })
        .await;
    assert_eq!(warn.guard.reserve.unwrap().left, 0);
    world
        .ws
        .say_to_task(&world.id, &start.id, "more")
        .await
        .unwrap();
    world.until(&start.id, State::Ready).await;
    let off = world
        .change(PlanChange {
            stop_at_reserve: Some(true),
            keep_week: Some(0),
            ..PlanChange::default()
        })
        .await;
    assert!(off.guard.reserve.is_none());
    world
        .ws
        .say_to_task(&world.id, &start.id, "more")
        .await
        .unwrap();
    world.until(&start.id, State::Ready).await;
}
