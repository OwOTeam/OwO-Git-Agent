//! A project that is followed, and hooks that tell something. No agent is
//! started, and the settings files lie in a temporary folder.

use std::path::Path;
use std::sync::Arc;

use owo_git_domain::board::Agent;
use owo_git_domain::follow::{Deed, File, Now, Seen, Step};
use owo_git_domain::work::desks::{Doing, State};
use owo_git_engine::follow::{Ear, step};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Desk, DesksView, Followed, Heard, ProjectLamp, Workspace};
use serde_json::{Value, json};

use super::TestRepo;
use super::talks::{Fixture, ago, find};

pub struct World {
    pub home: tempfile::TempDir,
    pub repo: TestRepo,
    pub workspace: Arc<Workspace>,
    pub id: String,
}

pub fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    i64::try_from(since.unwrap().as_millis()).unwrap()
}

/// The conversations may be read, and one project is followed.
pub async fn world() -> World {
    let home = tempfile::tempdir().unwrap();
    let workspace = Arc::new(Workspace::open(Home::isolated_in(home.path())).unwrap());
    let mut settings = workspace.settings();
    settings.read_claude = Some(true);
    workspace.save_settings(settings).unwrap();
    let repo = TestRepo::new();
    let id = workspace.add(&repo.path).await.unwrap().id;
    workspace.listen(7).unwrap();
    workspace.follow(&id, true).await.unwrap();
    World {
        home,
        repo,
        workspace,
        id,
    }
}

impl World {
    pub fn ear(&self) -> Option<Ear> {
        Ear::find(&Home::isolated_in(self.home.path()))
    }

    /// As the program of the hook does it.
    pub async fn tell(&self, agent: Agent, folder: &Path, event: &str, more: Value) -> Heard {
        let mut message = json!({ "hook_event_name": event, "session_id": "a", "cwd": folder });
        let fields = more.as_object().unwrap().clone();
        message.as_object_mut().unwrap().extend(fields);
        let step = step(agent, message.to_string().as_bytes(), now()).unwrap();
        // On its way it is a text.
        let step: Step = serde_json::from_value(json!(step)).unwrap();
        let key = self.ear().map(|ear| ear.key).unwrap_or_default();
        self.workspace.hear_step(&key, step).await
    }

    pub async fn asks(&self, agent: Agent, folder: &Path) -> Heard {
        self.tell(agent, folder, "UserPromptSubmit", json!({}))
            .await
    }

    pub async fn edits(&self, folder: &Path, file: &Path) -> Vec<File> {
        let input = json!({ "file_path": file });
        let more = json!({ "tool_name": "Edit", "tool_use_id": "1", "tool_input": input });
        let heard = self.tell(Agent::Claude, folder, "PreToolUse", more).await;
        assert_eq!(heard, Heard::Kept);
        let done = json!({ "tool_name": "Edit", "tool_use_id": "1" });
        let seen = self.seen();
        self.tell(Agent::Claude, folder, "PostToolUse", done).await;
        match &seen[0].now {
            Now::Does {
                deed: Deed::Edits { files },
            } => files.clone(),
            other => panic!("{other:?}"),
        }
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.workspace.followed_now(&self.id)
    }
}

/// Invented conversations whose hooks tell something.
impl Fixture {
    pub async fn follow(&self) {
        self.workspace.listen(7).unwrap();
        self.workspace.follow(&self.id, true).await.unwrap();
    }

    /// A message of a hook, so many seconds ago.
    pub async fn hook(&self, before: i64, event: &str, more: Value) {
        self.hook_of(Agent::Claude, "a", now() - before * 1000, event, more)
            .await;
    }

    pub async fn hook_of(&self, agent: Agent, talk: &str, at: i64, event: &str, more: Value) {
        let folder = self.repo.path.clone();
        let mut message = json!({ "hook_event_name": event, "session_id": talk, "cwd": folder });
        let fields = more.as_object().unwrap().clone();
        message.as_object_mut().unwrap().extend(fields);
        let step = step(agent, message.to_string().as_bytes(), at).unwrap();
        let ear = Ear::find(&Home::isolated_in(self.home.path())).unwrap();
        assert_eq!(self.workspace.hear_step(&ear.key, step).await, Heard::Kept);
    }

    pub async fn view(&self) -> DesksView {
        self.workspace.desks(&self.id, &ago(300)).await.unwrap()
    }

    pub async fn desk(&self) -> Desk {
        self.desk_of("a").await
    }

    pub async fn desk_of(&self, talk: &str) -> Desk {
        let desks = self.view().await.desks;
        desks.into_iter().find(|desk| desk.id == talk).unwrap()
    }

    /// What the list of conversations says about it.
    pub async fn listed(&self, talk: &str) -> Option<Followed> {
        find(&self.work().await, talk).hook
    }

    pub async fn lamps(&self) -> Vec<ProjectLamp> {
        self.workspace.lamps().await.unwrap()
    }
}

/// What a desk shows now.
pub fn last(desk: &Desk) -> (State, Doing) {
    let last = desk.spells.last().unwrap();
    assert_eq!(last.to, None);
    (last.state, last.doing.clone())
}
