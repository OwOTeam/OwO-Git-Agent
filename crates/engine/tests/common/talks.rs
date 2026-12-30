//! A project with invented conversations of agents.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use owo_git_domain::board::Agent;
use owo_git_domain::model::Settings;
use owo_git_domain::time::rfc3339;
use owo_git_engine::store::Home;
use owo_git_engine::talks::Removal;
use owo_git_engine::workspace::{
    ActorView, BoardView, Lately, SeenTalk, WorkPage, WorkView, Workspace,
};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::TestRepo;

pub struct Fixture {
    pub repo: TestRepo,
    pub home: TempDir,
    pub workspace: Arc<Workspace>,
    pub id: String,
}

pub async fn fixture() -> Fixture {
    let repo = TestRepo::new();
    let home = tempfile::tempdir().unwrap();
    let workspace = Arc::new(Workspace::open(Home::isolated_in(home.path())).unwrap());
    let settings = Settings {
        read_claude: Some(true),
        read_codex: Some(true),
        ..Settings::default()
    };
    workspace.save_settings(settings).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    Fixture {
        repo,
        home,
        workspace,
        id,
    }
}

thread_local! {
    /// Each test has a thread of its own, and looks at the clock once. Otherwise
    /// the second can change between two events, and ten minutes are 601 seconds.
    static NOW: i64 = {
        let now = std::time::SystemTime::now();
        now.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
    };
}

/// So many minutes ago.
pub fn ago(minutes: i64) -> String {
    rfc3339(NOW.with(|now| now - minutes * 60))
}

pub fn user(at: i64, content: Value) -> Value {
    json!({ "parentUuid": null, "type": "user", "uuid": format!("u{at}"), "timestamp": ago(at),
        "gitBranch": "main", "message": { "content": content } })
}

/// An answer with one tool, or with closing words if `tool` is empty.
pub fn answer(at: i64, id: &str, tool: &str, input: Value) -> Value {
    let block = match tool {
        "" => json!({ "type": "text", "text": "Done." }),
        _ => json!({ "type": "tool_use", "id": id, "name": tool, "input": input }),
    };
    json!({ "parentUuid": null, "type": "assistant", "timestamp": ago(at), "message": {
        "id": format!("m-{id}"), "model": "claude-opus-5-6", "content": [block],
        "stop_reason": if tool.is_empty() { "end_turn" } else { "tool_use" },
        "usage": { "input_tokens": 10, "output_tokens": 1000 } } })
}

pub fn result(at: i64, id: &str, output: &str) -> Value {
    user(
        at,
        json!([{ "type": "tool_result", "tool_use_id": id, "content": output }]),
    )
}

/// A command in the background, from its call to the answer that it runs.
pub fn begin(at: i64, id: &str, command: &str, note: &str) -> [Value; 2] {
    let input = json!({ "command": command, "description": note, "run_in_background": true });
    let mut runs = result(at, id, "It runs in the background.");
    runs["toolUseResult"] = json!({ "backgroundTaskId": format!("task-{id}") });
    [answer(at, id, "Bash", input), runs]
}

/// What Claude Code writes when it has ended.
pub fn notice(at: i64, id: &str, status: &str) -> Value {
    let text = format!(
        "<task-notification>\n<task-id>task-{id}</task-id>\n<status>{status}</status>\n</task-notification>"
    );
    json!({ "type": "queue-operation", "timestamp": ago(at), "content": text })
}

/// Where Claude Code keeps the conversations of a folder.
pub fn place_of(folder: &Path) -> PathBuf {
    let special = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
    let name: String = folder.to_string_lossy().chars().map(special).collect();
    Path::new("claude").join("projects").join(name)
}

/// Lets a file look as if nobody had touched it for so long.
pub fn touch(file: &Path, seconds_ago: u64) {
    let at = SystemTime::now() - Duration::from_secs(seconds_ago);
    let file = std::fs::File::options().write(true).open(file).unwrap();
    file.set_modified(at).unwrap();
}

/// A request and its answer a minute later. Clone it for a copy in another file.
pub fn turn(at: i64, text: &str) -> Vec<Value> {
    let mut said = answer(at - 1, &format!("a{at}"), "", Value::Null);
    said["message"]["content"][0]["text"] = json!(format!("{text}: ready."));
    vec![user(at, json!(text)), said]
}

impl Fixture {
    pub fn write(&self, file: &Path, events: &[Value]) {
        let file = self.home.path().join("agents").join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text: String = events.iter().map(|event| format!("{event}\n")).collect();
        std::fs::write(file, text).unwrap();
    }

    pub fn place(&self) -> PathBuf {
        place_of(&self.repo.path)
    }

    pub fn claude(&self, talk: &str, title: &str, events: &[Value]) {
        let mut events = events.to_vec();
        events[0]["cwd"] = json!(self.repo.path);
        events.insert(0, json!({ "type": "custom-title", "customTitle": title }));
        self.write(&self.place().join(format!("{talk}.jsonl")), &events);
    }

    /// One that nobody touched for a day.
    pub fn resting(&self, talk: &str, title: &str, parts: &[Vec<Value>]) -> PathBuf {
        self.claude(talk, title, &parts.concat());
        let place = self.home.path().join("agents").join(self.place());
        let file = place.join(format!("{talk}.jsonl"));
        touch(&file, 86_400);
        file
    }

    pub fn open(&self, talk: &str, status: &str) {
        let state = json!({ "sessionId": talk, "status": status });
        let file = format!("claude/sessions/{talk}.json");
        self.write(Path::new(&file), &[state]);
    }

    pub async fn work(&self) -> WorkView {
        self.workspace.work(&self.id, Lately::Week).await.unwrap()
    }

    pub async fn of(&self, actor: &str) -> WorkPage {
        let page = self
            .workspace
            .work_of(&self.id, Agent::Claude, actor, None, 100);
        page.await.unwrap()
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.repo.path.join(name)
    }

    pub async fn scan(&self) -> BoardView {
        let board = self.workspace.scan_board(&self.id, None, None);
        board.await.unwrap()
    }

    pub async fn bin(&self, talks: &[&str]) -> Result<BoardView, &'static str> {
        let talks = ids(talks);
        let board = self.workspace.bin_talks(&self.id, &talks);
        board.await.map_err(|error| error.code)
    }

    pub async fn put_back(&self, talk: &str) -> BoardView {
        let talks = ids(&[talk]);
        let back = self.workspace.put_talks_back(&self.id, &talks, true);
        back.await.unwrap()
    }

    pub async fn plan(&self, talk: &str) -> Vec<Removal> {
        let talks = ids(&[talk]);
        let plan = self.workspace.plan_removal(&self.id, &talks);
        plan.await.unwrap()
    }

    /// Agrees to what `plan` said.
    pub async fn delete(&self, plan: &[Removal]) -> Vec<Removal> {
        let seen = plan.iter().map(|removal| SeenTalk {
            talk: removal.talk.clone(),
            bytes: removal.bytes,
            beginning_of: losing(removal),
        });
        let seen: Vec<SeenTalk> = seen.collect();
        let done = self.workspace.remove_talks(&self.id, &seen);
        done.await.unwrap().talks
    }
}

pub fn ids(talks: &[&str]) -> Vec<String> {
    talks.iter().map(|&talk| talk.to_owned()).collect()
}

/// The conversations that lose their beginning with it.
pub fn losing(removal: &Removal) -> Vec<String> {
    let losing = removal.beginning_of.iter();
    losing.map(|one| one.talk.clone()).collect()
}

pub fn find<'a>(work: &'a WorkView, id: &str) -> &'a ActorView {
    let mut actors = work.actors.iter();
    actors.find(|view| view.actor.id == id).unwrap()
}
