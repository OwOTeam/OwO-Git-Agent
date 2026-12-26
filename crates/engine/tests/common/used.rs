//! Conversations that were held outside of this program, and what is counted of
//! them.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use owo_git_domain::model::Settings;
use owo_git_domain::time::rfc3339;
use owo_git_domain::zone::Zone;
use owo_git_engine::ledger::now;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{ProjectTokens, Span, TalkUsageView, Workspace};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::TestRepo;

pub const DAY: i64 = 86_400;
pub const OPUS: &str = "claude-opus-5-6";
/// Must never get into a file of this program.
pub const WORDS: &str = "nobody may keep these words";

pub struct Fixture {
    pub repo: TestRepo,
    pub home: TempDir,
    pub workspace: Arc<Workspace>,
    pub id: String,
}

pub fn allow(claude: Option<bool>, codex: Option<bool>) -> Settings {
    Settings {
        read_claude: claude,
        read_codex: codex,
        ..Settings::default()
    }
}

pub fn open(home: &TempDir) -> Arc<Workspace> {
    Arc::new(Workspace::open(Home::isolated_in(home.path())).unwrap())
}

pub async fn fixture() -> Fixture {
    let (repo, home) = (TestRepo::new(), tempfile::tempdir().unwrap());
    let workspace = open(&home);
    workspace
        .save_settings(allow(Some(true), Some(true)))
        .unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    Fixture {
        repo,
        home,
        workspace,
        id,
    }
}

/// The beginning of a day that is over, in London.
pub fn midnight() -> i64 {
    (now() / DAY - 2) * DAY
}

/// One line of an answer. The same id is the same answer.
pub fn line(id: &str, at: i64, output: u64) -> Value {
    json!({ "parentUuid": null, "type": "assistant", "timestamp": rfc3339(at), "uuid": format!("{id}-{at}"),
        "entrypoint": "cli", "message": { "id": id, "model": OPUS,
            "content": [{ "type": "text", "text": WORDS }],
            "usage": { "input_tokens": 10, "cache_read_input_tokens": 100, "output_tokens": output } } })
}

/// The same, held with something else.
pub fn through(entrypoint: &str, mut line: Value) -> Value {
    line["entrypoint"] = json!(entrypoint);
    line
}

pub fn text(lines: &[Value]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

impl Fixture {
    pub fn data(&self) -> PathBuf {
        self.home.path().join("talk-usage")
    }

    pub fn write(&self, file: impl AsRef<Path>, text: &str) -> PathBuf {
        let file = self.home.path().join("agents").join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, text).unwrap();
        file
    }

    /// A conversation in the project, or in another folder.
    pub fn claude_in(&self, folder: &Path, talk: &str, lines: &[Value]) -> PathBuf {
        let mut lines = lines.to_vec();
        for line in &mut lines {
            line["cwd"] = json!(folder);
            if line["sessionId"].is_null() {
                line["sessionId"] = json!(talk.split('/').next());
            }
        }
        self.write(format!("claude/projects/-p/{talk}.jsonl"), &text(&lines))
    }

    pub fn claude(&self, talk: &str, lines: &[Value]) -> PathBuf {
        self.claude_in(&self.repo.path, talk, lines)
    }

    pub fn codex(&self, talk: &str, lines: &[Value]) {
        let file = format!("codex/sessions/2026/12/10/rollout-{talk}.jsonl");
        self.write(file, &text(lines));
    }

    /// Once everything is read. What was read a moment ago is not read again.
    pub async fn told(&self, span: Span, zone: Zone) -> TalkUsageView {
        tokio::time::sleep(Duration::from_millis(1100)).await;
        self.told_soon(span, zone).await
    }

    /// The same, but also right after another look.
    pub async fn told_soon(&self, span: Span, zone: Zone) -> TalkUsageView {
        for _ in 0..500 {
            let view = self.workspace.talk_usage(span.clone(), zone.clone());
            let view = view.await.unwrap();
            if view.reading.is_none() {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("still reading");
    }

    pub async fn week(&self) -> TalkUsageView {
        self.told(Span::Days(7), Zone::default()).await
    }

    /// Requests, and tokens that came back.
    pub async fn sums(&self) -> (u64, u64) {
        let total = self.week().await.total;
        (total.requests, total.output)
    }

    /// What the project has used from its beginning, once everything is read.
    pub async fn whole(&self) -> ProjectTokens {
        // What was read a moment ago is not read again.
        tokio::time::sleep(Duration::from_millis(1100)).await;
        for _ in 0..500 {
            let view = self
                .workspace
                .project_tokens(&self.id, Zone::default())
                .await
                .unwrap();
            if view.reading.is_none() {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("still reading");
    }

    /// Adds a line to the ledger, as the program writes it: new, read from the
    /// cache, written to it, and output.
    pub fn spend(&self, provider: &str, feature: &str, at: i64, tokens: [u64; 4]) {
        let [input, cached, cache_write, output] = tokens;
        let tokens = json!({ "input": input, "cached": cached, "cache_write": cache_write, "output": output });
        let line = json!({ "at": at, "project": self.id, "provider": provider, "model": OPUS, "local": false,
            "feature": feature, "tokens": tokens, "cost": 0, "paid": "plan" });
        let folder = self.home.path().join("usage");
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(format!("{}.jsonl", &rfc3339(at)[..7]));
        let before = std::fs::read_to_string(&file).unwrap_or_default();
        std::fs::write(file, format!("{before}{line}\n")).unwrap();
    }

    /// The file of a task that has this conversation.
    pub fn task(&self, project: &str, talk: &str) -> PathBuf {
        let file = self.home.path().join(format!("tasks/{project}/ab12.json"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let content = json!({ "id": "ab12", "conversation": talk });
        let task = json!({ "schema_version": 1, "content": content });
        std::fs::write(&file, task.to_string()).unwrap();
        file
    }

    /// The next process. Whatever this one only knew in memory is gone.
    pub fn again(self) -> Self {
        Fixture {
            workspace: open(&self.home),
            ..self
        }
    }

    /// Everything that is kept of the numbers, as text.
    pub fn kept(&self) -> String {
        let mut all = String::new();
        let mut folders = vec![self.data()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                if entry.path().is_dir() {
                    folders.push(entry.path());
                } else {
                    all += &std::fs::read_to_string(entry.path()).unwrap();
                }
            }
        }
        all
    }
}

/// A conversation of Codex. After each answer, it says how many tokens went
/// there and came back, and what that is together.
pub fn codex_talk(talk: &str, meta: Option<Value>, answers: &[(u64, u64)]) -> Vec<Value> {
    let event = |kind: &str, payload: Value| json!({ "timestamp": rfc3339(midnight()), "type": kind, "payload": payload });
    let mut own = json!({ "id": talk, "cwd": "/p", "source": "cli", "originator": "codex_cli_rs",
        "base_instructions": { "text": WORDS } });
    if let Some(Value::Object(meta)) = meta {
        for (name, value) in meta {
            own[name] = value;
        }
    }
    let mut lines = vec![
        event("session_meta", own),
        event("turn_context", json!({ "cwd": "/p", "model": "gpt-5.5" })),
        event(
            "response_item",
            json!({ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": WORDS }] }),
        ),
    ];
    let mut sum = (0, 0);
    for (sent, back) in answers {
        sum = (sum.0 + sent, sum.1 + back);
        let count = |(input, output)| json!({ "input_tokens": input, "cached_input_tokens": 0, "output_tokens": output });
        let info =
            json!({ "total_token_usage": count(sum), "last_token_usage": count((*sent, *back)) });
        let told = event("event_msg", json!({ "type": "token_count", "info": info }));
        // It is told again when the limits change.
        lines.extend([told.clone(), told]);
    }
    lines
}

/// What Codex writes when somebody changes a setting of a conversation.
pub fn codex_speed(talk: &str, speed: Option<&str>) -> Value {
    let mut settings = json!({ "model": "gpt-5.5" });
    if let Some(speed) = speed {
        settings["service_tier"] = json!(speed);
    }
    json!({ "timestamp": rfc3339(midnight()), "type": "event_msg", "payload": {
        "type": "thread_settings_applied", "thread_id": talk, "thread_settings": settings } })
}
