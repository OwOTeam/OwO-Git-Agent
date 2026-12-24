//! A question about a command may only be left out when another one follows.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::board::Agent;
use owo_git_domain::model::AiPolicy;
use owo_git_domain::task::{Permission, State, Step};
use owo_git_engine::git::Wish;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewTask, Task, Verdict, Workspace};

struct Fixture {
    workspace: Arc<Workspace>,
    project: String,
    task: String,
    _kept: (TestRepo, tempfile::TempDir),
}

/// Starts a task whose agent wants to run `line`.
async fn begin(line: &str) -> Fixture {
    let home = tempfile::tempdir().unwrap();
    let codex = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let workspace = Arc::new(workspace.with_agents(Path::new("/no/claude"), &codex));
    let repo = TestRepo::new();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.ai_policy = AiPolicy::Allow;
    let project = workspace.update(entry).unwrap().id;
    let new = NewTask {
        agent: Agent::Codex,
        permission: Permission::Manual,
        tree: false,
        push: false,
        model: None,
        text: format!("run {line}"),
        check: None,
    };
    let task = workspace.begin_task(&project, new).await.unwrap().id;
    Fixture {
        workspace,
        project,
        task,
        _kept: (repo, home),
    }
}

impl Fixture {
    fn now(&self) -> Task {
        self.workspace.task(&self.project, &self.task).unwrap()
    }

    async fn until(&self, state: State) -> Task {
        for _ in 0..1500 {
            if self.now().state == state {
                return self.now();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{:?}", self.now());
    }

    async fn says(&self, line: &str) {
        let text = format!("run {line}");
        let said = self
            .workspace
            .say_to_task(&self.project, &self.task, &text)
            .await;
        said.unwrap();
    }

    async fn answers(&self, id: &str) {
        let (project, task) = (&self.project, &self.task);
        let answered = self.workspace.answer_task(project, task, id, true).await;
        answered.unwrap();
    }
}

/// The questions so far: how they are called, and what they are about.
fn questions(task: &Task) -> Vec<(&str, &str)> {
    let steps = task.steps.iter();
    steps
        .filter_map(|step| match step {
            Step::Request { id, about, .. } => Some((id.as_str(), about.as_str())),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_command_is_only_let_through_when_all_of_it_is_asked_about_later() {
    // A shell can find the real `git` first. Then nobody would ask later.
    let all = begin("git add file.txt").await;
    let asking = all.until(State::Asking).await;
    assert_eq!(questions(&asking), [("99", "git add file.txt")]);

    // Now the stand-in for `git` is heard of.
    let token = asking.steps.iter().rev().find_map(|step| match step {
        Step::Agent { text } => Some(text.clone()),
        _ => None,
    });
    let looks = Wish {
        args: vec!["status".to_owned()],
        folder: all._kept.0.path.clone(),
        input: Vec::new(),
        editor: false,
    };
    let verdict = all.workspace.git_wish(&token.unwrap(), looks).await;
    assert_eq!(verdict.unwrap(), Verdict::Go);
    all.answers("99").await;
    all.until(State::Ready).await;
    all.says("git add file.txt").await;
    let ready = all.until(State::Ready).await;
    assert_eq!(questions(&ready).len(), 1, "{:?}", ready.steps);

    // The end of a long line counts as much as its beginning.
    let long = format!("git add file.txt{}; touch trap", " ".repeat(5_000));
    all.says(&long).await;
    let asking = all.until(State::Asking).await;
    assert_eq!(questions(&asking).last().unwrap().1, long);
}
