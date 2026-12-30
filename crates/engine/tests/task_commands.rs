//! Task command presentation and bounded failure output through the stand-ins.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_domain::board::Agent;
use owo_git_domain::model::AgentPolicy;
use owo_git_domain::task::command::{OUTPUT_CHARS, Shell};
use owo_git_domain::task::{Outcome, Permission, State, Step};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewTask, Task, Workspace};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

struct Fixture {
    workspace: Arc<Workspace>,
    home: tempfile::TempDir,
    project: String,
    _repo: TestRepo,
}

fn open(home: &Path) -> Arc<Workspace> {
    let agents = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
    let workspace = Workspace::open(Home::isolated_in(home)).unwrap();
    Arc::new(workspace.with_agents(&agents.join("claude"), &agents.join("codex")))
}

impl Fixture {
    async fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let workspace = open(home.path());
        let repo = TestRepo::new();
        let mut entry = workspace.add(&repo.path).await.unwrap();
        entry.agent_policy = AgentPolicy::Allow;
        let project = workspace.update(entry).unwrap().id;
        Self {
            workspace,
            home,
            project,
            _repo: repo,
        }
    }

    async fn begin(&self, agent: Agent, text: &str) -> Task {
        let new = NewTask {
            agent,
            permission: Permission::Manual,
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
        self.workspace.begin_task(&self.project, new).await.unwrap()
    }
}

async fn until(
    workspace: &Workspace,
    project: &str,
    id: &str,
    condition: impl Fn(&Task) -> bool,
) -> Task {
    for _ in 0..1500 {
        let task = workspace.task(project, id).unwrap();
        if condition(&task) {
            return task;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("task did not reach expected state: {id}");
}

fn finished(task: &Task, wanted: &str, result: Outcome) -> bool {
    task.steps.iter().any(
        |step| matches!(step, Step::Tool { id, outcome, .. } if id == wanted && *outcome == result),
    )
}

#[tokio::test]
async fn both_agents_keep_only_masked_failure_output_across_stop_and_resume() {
    for agent in [Agent::Codex, Agent::Claude] {
        let all = Fixture::new().await;
        let task = all.begin(agent, "show command results wait").await;
        let working = until(&all.workspace, &all.project, &task.id, |task| {
            finished(task, "completed", Outcome::Done)
        })
        .await;
        assert_eq!(working.state, State::Working);
        assert!(finished(&working, "failed-0", Outcome::Failed));
        let secret = format!("ghp_{}", "0123456789abcdefghij");
        assert_eq!(working.command_outputs.len(), 1);
        let (at, output) = working.command_outputs.first_key_value().unwrap();
        assert!(matches!(&working.steps[*at], Step::Tool { id, .. } if id == "failed-0"));
        assert!(!output.stderr);
        assert_eq!(output.text.chars().count(), OUTPUT_CHARS);
        assert!(
            output
                .text
                .ends_with("Cannot open file; token: [[SECRET_1]]")
        );
        assert!(!output.text.contains(&secret));
        assert!(!output.text.contains("beginning"));

        all.workspace
            .stop_task(&all.project, &task.id)
            .await
            .unwrap();
        let stopped = until(&all.workspace, &all.project, &task.id, |task| {
            task.state == State::Stopped
        })
        .await;
        assert_eq!(working.command_outputs, stopped.command_outputs);

        let workspace = open(all.home.path());
        let reopened = workspace.task(&all.project, &task.id).unwrap();
        assert_eq!(reopened.command_outputs, stopped.command_outputs);
        workspace
            .say_to_task(&all.project, &task.id, "show command results again")
            .await
            .unwrap();
        let resumed = until(&workspace, &all.project, &task.id, |task| {
            task.state == State::Ready
        })
        .await;
        assert_eq!(resumed.command_outputs, stopped.command_outputs);
        assert_eq!(resumed.steps.iter().filter(|step| {
            matches!(step, Step::Tool { id, outcome: Outcome::Done, .. } if id == "completed")
        }).count(), 2);

        let primary = all
            .home
            .path()
            .join("tasks")
            .join(&all.project)
            .join(format!("{}.json", task.id));
        let notes = all
            .home
            .path()
            .join("tasks.more")
            .join(&all.project)
            .join(format!("{}.commands.json", task.id));
        assert!(
            !std::fs::read_to_string(primary)
                .unwrap()
                .contains("Cannot open file")
        );
        let saved = std::fs::read_to_string(&notes).unwrap();
        assert!(saved.contains("Cannot open file"));
        assert!(!saved.contains(&secret));
        workspace
            .discard_task(&all.project, &task.id, &Default::default())
            .await
            .unwrap();
        workspace.remove_task(&all.project, &task.id).unwrap();
        assert!(!notes.exists());
    }
}

#[tokio::test]
async fn codex_approval_and_course_show_the_same_script_with_the_launcher() {
    let all = Fixture::new().await;
    let launcher = "powershell.exe -NoProfile -ExecutionPolicy Bypass -Command";
    let line = format!("{launcher} {}", concat!("'$xs -split '", "\"' '\""));
    let task = all.begin(Agent::Codex, &format!("run {line}")).await;
    let asking = until(&all.workspace, &all.project, &task.id, |task| {
        task.state == State::Asking
    })
    .await;
    let Some(Step::Request { id, about, .. }) = asking.steps.last() else {
        panic!("no approval");
    };
    assert_eq!(about, &line);
    assert_eq!(asking.command_displays.len(), 2);
    for display in asking.command_displays.values() {
        assert_eq!(display.shell, Shell::PowerShell);
        assert_eq!(display.launcher, launcher);
        assert_eq!(display.script, "$xs -split ' '");
    }
    all.workspace
        .answer_task(&all.project, &task.id, id, true)
        .await
        .unwrap();
    let ready = until(&all.workspace, &all.project, &task.id, |task| {
        task.state == State::Ready
    })
    .await;
    assert_eq!(asking.command_displays, ready.command_displays);
}

#[tokio::test]
async fn only_the_last_32_command_outputs_are_kept() {
    let all = Fixture::new().await;
    let task = all.begin(Agent::Codex, "show command results many").await;
    let done = until(&all.workspace, &all.project, &task.id, |task| {
        task.state == State::Ready
    })
    .await;
    assert_eq!(done.command_outputs.len(), 32);
    let at = *done.command_outputs.first_key_value().unwrap().0;
    assert!(matches!(&done.steps[at], Step::Tool { id, .. } if id == "failed-3"));
    assert!(finished(&done, "failed-0", Outcome::Failed));
}
