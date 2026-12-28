//! Tasks from the beginning to the end, with a stand-in for Codex.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "tasks/plan.rs"]
mod plan;

use std::{path::Path, sync::Arc, time::Duration};

use common::TestRepo;
use owo_git_domain::board::Agent;
use owo_git_domain::model::{AgentPolicy, AiPolicy};
use owo_git_domain::quota::Level;
use owo_git_domain::task::{Check, Outcome, Permission, State, Step};
use owo_git_engine::EngineError;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Agreed, NewTask, Program, Task, Workspace};

struct Fixture {
    repo: TestRepo,
    workspace: Arc<Workspace>,
    id: String,
    home: tempfile::TempDir,
}

fn open(home: &Path) -> Arc<Workspace> {
    let codex = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
    let workspace = Workspace::open(Home::isolated_in(home)).unwrap();
    Arc::new(workspace.with_agents(Path::new("/no/claude"), &codex))
}

async fn fixture() -> Fixture {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path());
    let repo = TestRepo::new();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.agent_policy = AgentPolicy::Allow;
    let id = workspace.update(entry).unwrap().id;
    Fixture {
        repo,
        workspace,
        id,
        home,
    }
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

impl Fixture {
    async fn begin(&self, new: NewTask) -> Task {
        self.workspace.begin_task(&self.id, new).await.unwrap()
    }

    async fn accept(&self, task: &str, message: &str) -> Result<Task, EngineError> {
        let (own, none) = (&self.workspace, Agreed::default());
        own.accept_task(&self.id, task, message, &[], &none).await
    }

    async fn until(&self, task: &str, state: State) -> Task {
        for _ in 0..1500 {
            let now = self.workspace.task(&self.id, task).unwrap();
            if now.state == state {
                return now;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{:?}", self.workspace.task(&self.id, task));
    }
}

fn last_words(task: &Task) -> &str {
    let said = task.steps.iter().rev().find_map(|step| match step {
        Step::Agent { text } => Some(text.as_str()),
        _ => None,
    });
    said.unwrap_or_default()
}

#[tokio::test]
async fn asks_before_it_writes_and_goes_on_later() {
    let all = fixture().await;
    let task = all.begin(new("write a file\nplease")).await;
    assert_eq!(task.title, "write a file");
    let asking = all.until(&task.id, State::Asking).await;
    let Some(Step::Request {
        id,
        about,
        allowed: None,
        ..
    }) = asking.steps.last()
    else {
        panic!("{:?}", asking.steps);
    };
    assert_eq!(about, "hello.txt");
    // Only one at a time in the same folder, and nothing is taken over yet.
    let second = all.workspace.begin_task(&all.id, new("again")).await;
    assert_eq!(second.unwrap_err().code, "task_running");
    let early = all.accept(&task.id, "").await;
    assert_eq!(early.unwrap_err().code, "task_running");

    let answer = all.workspace.answer_task(&all.id, &task.id, id, true);
    answer.await.unwrap();
    let ready = all.until(&task.id, State::Ready).await;
    assert_eq!(last_words(&ready), "done");
    assert!(ready.steps.iter().any(|step| matches!(
        step,
        Step::Tool {
            outcome: Outcome::Done,
            ..
        }
    )));
    let changes = all.workspace.task_changes(&all.id, &task.id).await.unwrap();
    assert_eq!(changes.files.len(), 1);
    let (own, now) = (&all.workspace, &changes.now);
    let diff = own.task_diff(&all.id, &task.id, now, "hello.txt", None);
    assert_eq!(diff.await.unwrap().hunks.len(), 1);

    // The conversation goes on after the service was started again.
    let workspace = open(all.home.path());
    let again = workspace
        .say_to_task(&all.id, &task.id, "go on")
        .await
        .unwrap();
    assert_eq!(again.conversation.as_deref(), Some("thread"));
}

#[tokio::test]
async fn an_open_question_is_not_refused_when_the_program_ends() {
    let all = fixture().await;
    let task = all.begin(new("write a file")).await;
    all.until(&task.id, State::Asking).await;
    // Killed: only the file is left.
    let later = open(all.home.path()).task(&all.id, &task.id).unwrap();
    // Closed: it still has time to write it down.
    all.workspace.stop_all_tasks();
    let closed = all.until(&task.id, State::Stopped).await;
    for task in [later, closed] {
        assert_eq!(task.state, State::Stopped);
        let [.., question, reason] = &task.steps[..] else {
            panic!("{:?}", task.steps);
        };
        assert!(matches!(
            question,
            Step::Request {
                allowed: Some(false),
                unanswered: true,
                ..
            }
        ));
        assert!(matches!(reason, Step::Problem { code, .. } if code == "task_cut_off"));
    }
}

#[tokio::test]
async fn a_refusal_reaches_the_agent() {
    let all = fixture().await;
    let task = all.begin(new("write")).await;
    let asking = all.until(&task.id, State::Asking).await;
    let Some(Step::Request { id, .. }) = asking.steps.last() else {
        panic!()
    };
    all.workspace
        .answer_task(&all.id, &task.id, id, false)
        .await
        .unwrap();
    let ready = all.until(&task.id, State::Ready).await;
    assert_eq!(last_words(&ready), "refused");
    assert!(ready.steps.iter().any(|step| matches!(
        step,
        Step::Tool {
            outcome: Outcome::Refused,
            ..
        }
    )));
    // Answered already.
    let late = all.workspace.answer_task(&all.id, &task.id, id, true).await;
    assert_eq!(late.unwrap_err().code, "git_outdated_view");
}

#[tokio::test]
async fn stops_and_takes_everything_back() {
    let all = fixture().await;
    all.repo.write("mine.txt", "mine\n");
    let task = all.begin(new("wait")).await;
    all.repo.write("file.txt", "by the agent\n");
    all.workspace.stop_task(&all.id, &task.id).await.unwrap();
    all.until(&task.id, State::Stopped).await;
    let gone = all
        .workspace
        .discard_task(&all.id, &task.id, &Default::default())
        .await;
    assert_eq!(gone.unwrap().state, State::Discarded);
    assert_eq!(all.repo.read("file.txt"), "a\nb\nc\n");
    assert_eq!(all.repo.read("mine.txt"), "mine\n");
    assert_eq!(all.repo.git(&["for-each-ref", "refs/owo-task"]), "");
    let closed = all.workspace.say_to_task(&all.id, &task.id, "go on").await;
    assert_eq!(closed.unwrap_err().code, "task_closed");
    all.workspace.remove_task(&all.id, &task.id).unwrap();
    assert!(all.workspace.tasks(&all.id).unwrap().is_empty());
}

#[tokio::test]
async fn a_folder_of_its_own_becomes_a_branch() {
    let all = fixture().await;
    all.repo.write("mine.txt", "mine\n");
    let task = all
        .begin(NewTask {
            tree: true,
            permission: Permission::Auto,
            ..new("make it")
        })
        .await;
    let ready = all.until(&task.id, State::Ready).await;
    assert_eq!(last_words(&ready), "thread workspace-write");
    assert_eq!(
        (ready.tokens.input, ready.tokens.cached, ready.tokens.output),
        (6, 4, 2)
    );
    assert!(!all.repo.path.join("made.txt").exists());
    let tree = ready.tree.unwrap();
    assert!(tree.branch.starts_with("task/make-it-"));
    // Nobody else decides about its folder.
    let trees = all.workspace.trees(&all.id).await.unwrap();
    let removed = all.workspace.remove_tree(&all.id, &trees[1].id, None);
    assert_eq!(removed.await.unwrap_err().code, "tree_of_task");
    all.accept(&task.id, "feat: make it").await.unwrap();
    assert!(!tree.folder.exists());
    assert_eq!(
        all.repo.git(&["log", "-1", "--format=%s", &tree.branch]),
        "feat: make it"
    );
    assert_eq!(
        all.repo
            .git(&["show", &format!("{}:made.txt", tree.branch)]),
        "x"
    );
    assert_eq!(all.repo.read("mine.txt"), "mine\n");
}

#[tokio::test]
async fn pushes_only_when_allowed() {
    let all = fixture().await;
    all.repo.with_remote();
    for (push, words) in [(false, "push refused"), (true, "push worked")] {
        let task = all
            .begin(NewTask {
                push,
                ..new("push it")
            })
            .await;
        assert_eq!(last_words(&all.until(&task.id, State::Ready).await), words);
        all.accept(&task.id, "").await.unwrap();
    }
}

#[tokio::test]
async fn says_why_it_cannot_work() {
    let all = fixture().await;
    let task = all.begin(new("fail")).await;
    let failed = all.until(&task.id, State::Failed).await;
    assert!(
        matches!(failed.steps.last(), Some(Step::Problem { code, .. }) if code == "agent_limit_reached")
    );

    let missing = NewTask {
        agent: Agent::Claude,
        tree: true,
        ..new("x")
    };
    let begun = all.workspace.begin_task(&all.id, missing).await;
    assert_eq!(begun.unwrap_err().code, "agent_not_found");
    // Nothing is left of the attempt.
    assert_eq!(all.workspace.tasks(&all.id).unwrap().len(), 1);
    assert_eq!(all.repo.git(&["branch", "--list", "task/*"]), "");

    let mut entry = all.workspace.repo(&all.id).unwrap();
    entry.ai_policy = AiPolicy::LocalOnly;
    all.workspace.update(entry).unwrap();
    let error = all
        .workspace
        .begin_task(&all.id, new("x"))
        .await
        .unwrap_err();
    assert_eq!(error.code, "ai_local_only");
}

#[tokio::test]
async fn tells_what_is_left_of_a_subscription() {
    let all = fixture().await;
    let plans = all.workspace.plans(true).await.unwrap();
    let codex = plans
        .iter()
        .find(|plan| plan.agent == Program::Codex)
        .unwrap();
    assert!(codex.installed && codex.signed_in && codex.subscription);
    assert_eq!(
        (codex.windows[0].left, codex.windows[0].level),
        (15, Level::Low)
    );
    let claude = plans
        .iter()
        .find(|plan| plan.agent == Program::Claude)
        .unwrap();
    assert!(!claude.installed && claude.error.is_none());
}

fn checked(text: &str, command: &str, rounds: u32) -> NewTask {
    NewTask {
        check: Some(Check {
            command: command.to_owned(),
            rounds,
        }),
        ..new(text)
    }
}

fn checks(task: &Task) -> Vec<(Outcome, &str)> {
    let steps = task.steps.iter();
    steps
        .filter_map(|step| match step {
            Step::Check {
                outcome, output, ..
            } => Some((*outcome, output.as_str())),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_failed_check_sends_the_agent_back_but_not_for_ever() {
    let all = fixture().await;
    // It passes once the agent was told twice.
    let command = "echo tokens; echo 'token = \"abcdefghijkl\"'; test $(wc -l < fixed.txt) = 2";
    let task = all.begin(checked("go", command, 3)).await;
    let ready = all.until(&task.id, State::Ready).await;
    let found = checks(&ready);
    let outcomes: Vec<Outcome> = found.iter().map(|(outcome, _)| *outcome).collect();
    assert_eq!(outcomes, [Outcome::Failed, Outcome::Failed, Outcome::Done]);
    assert!(found[0].1.contains("tokens") && found[0].1.contains("exit code"));
    assert!(!found[0].1.contains("abcdefghijkl"));
    // Only what the user said is shown as said by the user.
    let said = |step: &&Step| matches!(step, Step::User { .. });
    assert_eq!(ready.steps.iter().filter(said).count(), 1);
    let accept = all.accept(&task.id, "").await;
    accept.unwrap();

    let task = all.begin(checked("go", "false", 1)).await;
    let ready = all.until(&task.id, State::Ready).await;
    assert_eq!(checks(&ready).len(), 2);
    // Whoever says something gives it new chances.
    let again = all.workspace.say_to_task(&all.id, &task.id, "go on").await;
    again.unwrap();
    assert_eq!(checks(&all.until(&task.id, State::Ready).await).len(), 4);
}

#[tokio::test]
async fn a_check_can_be_stopped_and_a_plan_has_none() {
    let all = fixture().await;
    let task = all.begin(checked("go", "sleep 60", 3)).await;
    for _ in 0..500 {
        if !checks(&all.workspace.task(&all.id, &task.id).unwrap()).is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // The folder is still in use.
    let second = all.workspace.begin_task(&all.id, new("again")).await;
    assert_eq!(second.unwrap_err().code, "task_running");
    all.workspace.stop_task(&all.id, &task.id).await.unwrap();
    let stopped = all.until(&task.id, State::Stopped).await;
    assert_eq!(checks(&stopped), [(Outcome::Refused, "")]);

    let plan = NewTask {
        permission: Permission::Plan,
        ..checked("go", "false", 3)
    };
    let task = all.begin(plan).await;
    assert!(checks(&all.until(&task.id, State::Ready).await).is_empty());
    let wrong = all
        .workspace
        .begin_task(&all.id, checked("go", " ", 1))
        .await;
    assert_eq!(wrong.unwrap_err().code, "bad_request");
}
