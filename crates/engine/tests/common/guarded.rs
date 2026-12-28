//! A task whose agent has the stand-in for `git`, which asks before it goes on.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use owo_git_domain::board::Agent;
use owo_git_domain::model::AgentPolicy;
use owo_git_domain::rehearsal::Rehearsal;
use owo_git_domain::task::{Outcome, Permission, State, Step};
use owo_git_engine::git::Wish;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewTask, Task, Verdict, Workspace};
use tokio::task::JoinHandle;

use super::TestRepo;

pub struct Fixture {
    pub workspace: Arc<Workspace>,
    pub project: String,
    pub task: String,
    pub kept: (TestRepo, tempfile::TempDir),
}

/// Starts a task whose agent wants to run `line`.
pub async fn begin(line: &str) -> Fixture {
    begin_in(line, false).await
}

/// With `tree`, the task gets a folder of its own.
pub async fn begin_in(line: &str, tree: bool) -> Fixture {
    let home = tempfile::tempdir().unwrap();
    let codex = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let workspace = Arc::new(workspace.with_agents(Path::new("/no/claude"), &codex));
    workspace.guards_git_with(home.path().to_owned());
    workspace.listens_at("http://127.0.0.1:1".into());
    let repo = TestRepo::new();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.agent_policy = AgentPolicy::Allow;
    let project = workspace.update(entry).unwrap().id;
    let new = NewTask {
        card: None,
        seen_board: None,
        agent: Agent::Codex,
        permission: Permission::Manual,
        tree,
        push: false,
        model: None,
        seen_model: None,
        text: format!("run {line}"),
        check: None,
    };
    let task = workspace.begin_task(&project, new).await.unwrap().id;
    Fixture {
        workspace,
        project,
        task,
        kept: (repo, home),
    }
}

impl Fixture {
    pub fn now(&self) -> Task {
        self.workspace.task(&self.project, &self.task).unwrap()
    }

    pub async fn until(&self, state: State) -> Task {
        for _ in 0..1500 {
            if self.now().state == state {
                return self.now();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{:?}", self.now());
    }

    pub async fn says(&self, line: &str) {
        let text = format!("run {line}");
        let said = self
            .workspace
            .say_to_task(&self.project, &self.task, &text)
            .await;
        said.unwrap();
        self.greet().await;
    }

    /// Runs a line, and then the agent goes on working.
    pub async fn holds(&self, line: &str) {
        let (project, task) = (&self.project, &self.task);
        let said = self.workspace.say_to_task(project, task, line).await;
        said.unwrap();
        self.greet().await;
        for _ in 0..1500 {
            let steps = self.now().steps;
            if matches!(steps.last(), Some(Step::Tool { outcome, .. }) if *outcome == Outcome::Done)
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    pub async fn answers(&self, id: &str) {
        let (project, task) = (&self.project, &self.task);
        let answered = self.workspace.answer_task(project, task, id, true).await;
        answered.unwrap();
    }
}

/// The questions so far: how they are called, and what they are about.
pub fn questions(task: &Task) -> Vec<(&str, &str)> {
    let steps = task.steps.iter();
    steps
        .filter_map(|step| match step {
            Step::Request { id, about, .. } => Some((id.as_str(), about.as_str())),
            _ => None,
        })
        .collect()
}

/// What the stand-in for `git` reports, with the folder it was called in.
pub fn wish(folder: &Path, args: &[&str]) -> Wish {
    Wish {
        args: args.iter().map(|&word| word.to_owned()).collect(),
        folder: folder.to_owned(),
        input: Vec::new(),
        editor: false,
    }
}

impl Fixture {
    fn gate_folder(&self) -> std::path::PathBuf {
        std::fs::read_dir(self.kept.1.path())
            .unwrap()
            .flatten()
            .find(|f| f.file_name().to_string_lossy().starts_with("turn-"))
            .unwrap()
            .path()
    }

    pub fn token(&self) -> String {
        owo_git_engine::hold::Gate::find(&Home::isolated_in(self.gate_folder()))
            .unwrap()
            .key
    }

    pub fn bridge_key(&self) -> String {
        let file = self.gate_folder().join("bridge.json");
        let (_, key) = owo_git_engine::store::read_json::<(u16, String)>(&file)
            .unwrap()
            .unwrap();
        key
    }

    async fn greet(&self) {
        let wish = wish(&self.kept.0.path, &["status"]);
        self.workspace.git_wish(&self.token(), wish).await.unwrap();
        self.skip_greeting();
    }

    pub fn skip_greeting(&self) {
        std::fs::write(self.gate_folder().join("ready"), "").unwrap();
    }

    /// Has the stand-in for `git` heard of, and is ready for the next line.
    pub async fn guarded() -> Self {
        let all = begin("git add file.txt").await;
        let asking = all.until(State::Asking).await;
        // A shell can find the real `git` first. Then nobody would ask later.
        assert_eq!(questions(&asking), [("99", "git add file.txt")]);
        let looks = wish(&all.kept.0.path, &["status"]);
        let verdict = all.workspace.git_wish(&all.token(), looks).await;
        assert!(matches!(verdict.unwrap(), Verdict::Go { .. }));
        all.answers("99").await;
        all.until(State::Ready).await;
        all
    }

    /// The same, and the agent goes on working, so that it can ask about more.
    pub async fn at_work() -> Self {
        let all = Fixture::guarded().await;
        all.holds("hold git add file.txt").await;
        all
    }

    pub fn repo(&self) -> &TestRepo {
        &self.kept.0
    }

    /// Whether the user wants to see beforehand what an agent does.
    pub fn shows_previews(&self, on: bool) {
        let mut settings = self.workspace.settings();
        settings.rehearse.on = on;
        self.workspace.save_settings(settings).unwrap();
    }

    /// What the stand-in for `git` hears in the end.
    pub fn wishes(&self, wish: Wish) -> JoinHandle<Verdict> {
        let (workspace, token) = (Arc::clone(&self.workspace), self.token());
        tokio::spawn(async move { workspace.git_wish(&token, wish).await.unwrap() })
    }

    /// The question about Git that is open: its name, the command, and what the
    /// user sees.
    pub async fn git_question(&self) -> (String, String, Rehearsal) {
        for _ in 0..1500 {
            if let Some(Step::Git {
                id,
                command,
                rehearsal,
                allowed: None,
                ..
            }) = self.now().steps.last()
            {
                return (id.clone(), command.clone(), (**rehearsal).clone());
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{:?}", self.now());
    }

    pub async fn decides(&self, id: &str, allow: bool) {
        let (project, task) = (&self.project, &self.task);
        let answer = self.workspace.answer_task(project, task, id, allow);
        answer.await.unwrap();
    }

    pub fn git_questions(&self) -> usize {
        let steps = self.now().steps;
        let git = steps.iter().filter(|step| matches!(step, Step::Git { .. }));
        git.count()
    }
}
