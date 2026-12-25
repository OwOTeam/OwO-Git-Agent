//! Who did what in a project, read from invented conversations.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};

use common::TestRepo;
use owo_git_domain::board::Agent;
use owo_git_domain::model::Settings;
use owo_git_domain::time::rfc3339;
use owo_git_domain::work::links::How;
use owo_git_domain::work::presence::Presence;
use owo_git_domain::work::{End, What};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{ActorView, WorkPage, WorkView, Workspace};
use serde_json::{Value, json};
use tempfile::TempDir;

const BRIEF: &str =
    "Sort the list of customers by their last order. Write the tests first, then the code.";

const LOOK: &str = "Look for every place where the list of customers is printed.";

struct Fixture {
    repo: TestRepo,
    home: TempDir,
    workspace: Workspace,
    id: String,
}

async fn fixture() -> Fixture {
    let repo = TestRepo::new();
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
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

/// So many minutes ago.
fn ago(minutes: i64) -> String {
    let now = std::time::SystemTime::now();
    let now = now.duration_since(std::time::UNIX_EPOCH).unwrap();
    rfc3339(now.as_secs() as i64 - minutes * 60)
}

fn user(at: i64, content: Value) -> Value {
    json!({ "parentUuid": null, "type": "user", "uuid": format!("u{at}"), "timestamp": ago(at),
        "gitBranch": "main", "message": { "content": content } })
}

/// An answer with one tool, or with closing words if `tool` is empty.
fn answer(at: i64, id: &str, tool: &str, input: Value) -> Value {
    let block = match tool {
        "" => json!({ "type": "text", "text": "Done." }),
        _ => json!({ "type": "tool_use", "id": id, "name": tool, "input": input }),
    };
    json!({ "parentUuid": null, "type": "assistant", "timestamp": ago(at), "message": {
        "id": format!("m-{id}"), "model": "claude-opus-5-6", "content": [block],
        "stop_reason": if tool.is_empty() { "end_turn" } else { "tool_use" },
        "usage": { "input_tokens": 10, "output_tokens": 1000 } } })
}

fn result(at: i64, id: &str, output: &str) -> Value {
    user(
        at,
        json!([{ "type": "tool_result", "tool_use_id": id, "content": output }]),
    )
}

impl Fixture {
    fn write(&self, file: &Path, events: &[Value]) {
        let file = self.home.path().join("agents").join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text: String = events.iter().map(|event| format!("{event}\n")).collect();
        std::fs::write(file, text).unwrap();
    }

    fn place(&self) -> PathBuf {
        let special = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
        let path = self.repo.path.to_string_lossy();
        let name: String = path.chars().map(special).collect();
        Path::new("claude/projects").join(name)
    }

    fn claude(&self, talk: &str, title: &str, events: &[Value]) {
        let mut events = events.to_vec();
        events[0]["cwd"] = json!(self.repo.path);
        events.insert(0, json!({ "type": "custom-title", "customTitle": title }));
        self.write(&self.place().join(format!("{talk}.jsonl")), &events);
    }

    fn open(&self, talk: &str, status: &str) {
        let state = json!({ "sessionId": talk, "status": status });
        let file = format!("claude/sessions/{talk}.json");
        self.write(Path::new(&file), &[state]);
    }

    async fn work(&self) -> WorkView {
        self.workspace.work(&self.id, false).await.unwrap()
    }

    async fn of(&self, actor: &str) -> WorkPage {
        let page = self
            .workspace
            .work_of(&self.id, Agent::Claude, actor, None, 100);
        page.await.unwrap()
    }

    fn file(&self, name: &str) -> PathBuf {
        self.repo.path.join(name)
    }
}

fn find<'a>(work: &'a WorkView, id: &str) -> &'a ActorView {
    let mut actors = work.actors.iter();
    actors.find(|view| view.actor.id == id).unwrap()
}

#[tokio::test]
async fn shows_what_a_conversation_did() {
    let it = fixture().await;
    it.repo.write("a.rs", "x");
    it.repo.commit("feat: sort");
    let full = it.repo.head();
    let short = &full[..7];
    let steps = json!({ "todos": [
        { "content": "Sort", "status": "completed" }, { "content": "Test", "status": "in_progress" }] });
    it.claude(
        "a",
        "[WIP] Sorting",
        &[
            user(20, json!("Sort the list")),
            answer(19, "t1", "TodoWrite", steps),
            result(19, "t1", "ok"),
            answer(
                18,
                "t2",
                "Edit",
                json!({ "file_path": it.file("src/a.rs") }),
            ),
            result(18, "t2", "ok"),
            answer(
                17,
                "t3",
                "Write",
                json!({ "file_path": "/somewhere/else.md" }),
            ),
            result(17, "t3", "ok"),
            answer(
                16,
                "t4",
                "Bash",
                json!({ "command": "git commit -m x", "description": "Save it" }),
            ),
            // The second one is from another project.
            result(
                15,
                "t4",
                &format!("[main {short}] feat: sort\n[main 0123456] other"),
            ),
            answer(
                14,
                "t5",
                "Bash",
                json!({ "command": "make", "description": "Build it" }),
            ),
        ],
    );
    it.open("a", "busy");

    let work = it.work().await;
    let a = find(&work, "a");
    assert_eq!((a.actor.presence, a.going), (Presence::Busy, true));
    assert_eq!(a.actor.branch.as_deref(), Some("main"));
    assert_eq!(a.actor.model.as_deref(), Some("claude-opus-5-6"));
    assert_eq!(a.doing.as_deref(), Some("Test"));
    assert_eq!(a.totals.files.iter().collect::<Vec<_>>(), ["src/a.rs"]);
    assert_eq!(a.totals.commits, [full]);
    assert_eq!(a.totals.steps, Some((1, 2)));
    // Five answers with a thousand tokens each, and a price for all of them.
    assert_eq!(a.totals.spent.unwrap().output, 5000);
    assert_eq!((a.totals.cost, a.totals.unpriced), (Some(100_200_000), 0));

    let page = it.of("a").await;
    assert_eq!((&page.goal[..], page.steps.len()), ("Sort the list", 2));
    let subjects: Vec<_> = page.commits.iter().map(|one| &one.subject[..]).collect();
    assert_eq!(subjects, ["feat: sort"]);
    assert_eq!((page.files.len(), &page.files[0].elsewhere), (1, &None));
    let last = page.acts.last().unwrap();
    let is_command = matches!(&last.what, What::Ran { note, .. } if note == "Build it");
    assert!(is_command || matches!(last.what, What::Answered { .. }));
    let running = page.acts.iter().filter(|act| act.end == End::Running);
    assert_eq!(running.count(), 1);
    // Nothing of the commands themselves.
    let text = serde_json::to_string(&page).unwrap();
    assert!(
        !text.contains("git commit") && !text.contains("make"),
        "{text}"
    );

    // Only what is new, and what still runs.
    let since = ago(15);
    let part = it
        .workspace
        .work_of(&it.id, Agent::Claude, "a", Some(&since), 100);
    let part = part.await.unwrap();
    assert_eq!((part.total, part.actor), (2, page.actor));
    let one = it.workspace.work_of(&it.id, Agent::Claude, "a", None, 1);
    let one = one.await.unwrap();
    assert_eq!((one.acts.len(), one.total), (1, page.total));
}

#[tokio::test]
async fn ties_conversations_and_helpers_together() {
    let it = fixture().await;
    let start = json!({ "title": "Sort", "prompt": BRIEF });
    it.claude(
        "lead",
        "Plan",
        &[
            user(30, json!("Plan the work")),
            answer(29, "t1", "mcp__ccd_session__start_session", start),
            result(29, "t1", "Started local_child."),
            answer(
                28,
                "t2",
                "Agent",
                json!({ "description": "Look around", "prompt": LOOK }),
            ),
            answer(
                27,
                "t3",
                "SendMessage",
                json!({ "to": "local_child", "message": "Go on" }),
            ),
            result(27, "t3", "ok"),
        ],
    );
    it.open("lead", "busy");
    it.claude(
        "child",
        "Sort",
        &[
            user(28, json!(format!("From another session:\n\n{BRIEF}"))),
            answer(5, "t9", "", Value::Null),
        ],
    );
    let mut asked = user(28, json!(LOOK));
    let mut looked = answer(26, "h1", "Read", json!({ "file_path": "/x" }));
    for event in [&mut asked, &mut looked] {
        event["isSidechain"] = json!(true);
    }
    let helper = it.place().join("lead/subagents/agent-h7.jsonl");
    it.write(&helper, &[asked, looked]);
    let about = json!({ "agentType": "Explore", "description": "Look around" });
    it.write(&helper.with_file_name("agent-h7.meta.json"), &[about]);

    let work = it.work().await;
    assert_eq!(work.actors[0].actor.id, "child");
    let parent = work.actors[0].actor.parent.clone().unwrap();
    assert_eq!((&parent.actor[..], parent.how), ("lead", How::Instructions));
    // It is closed, so nothing is going on there.
    assert_eq!(work.actors[0].actor.presence, Presence::Quiet);
    let helper = find(&work, "lead:h7");
    assert_eq!(helper.actor.title, "Look around");
    assert_eq!(helper.actor.parent.as_ref().unwrap().how, How::Helper);
    // The call has no result yet.
    assert_eq!(helper.actor.presence, Presence::Busy);

    let whom = |page: &WorkPage| {
        let acts = page.acts.iter().filter_map(|act| match &act.what {
            What::Started { whom, .. } | What::Told { whom } => Some(whom.clone()),
            _ => None,
        });
        acts.collect::<Vec<_>>()
    };
    let child = Some("child".to_owned());
    assert_eq!(
        whom(&it.of("lead").await),
        [child.clone(), Some("lead:h7".to_owned()), child]
    );
    let page = it.of("lead:h7").await;
    assert_eq!((page.actor, &page.goal[..]), (helper.clone(), ""));
    assert!(page.acts.iter().any(|act| act.id == "h1"));
    // What was compared stays in here.
    let text = serde_json::to_string(&work).unwrap();
    assert!(
        !text.contains("customers") && !text.contains("local_"),
        "{text}"
    );
}

#[tokio::test]
async fn older_ones_are_only_counted() {
    let it = fixture().await;
    let week = 8 * 24 * 60;
    it.claude(
        "old",
        "Old",
        &[
            user(week, json!("Sort")),
            answer(week - 1, "t1", "", Value::Null),
        ],
    );
    it.claude(
        "new",
        "New",
        &[user(9, json!("Print")), answer(8, "t2", "", Value::Null)],
    );
    it.claude("none", "", &[user(week, json!("Hello"))]);
    let ids = |work: &WorkView| {
        let ids = work.actors.iter().map(|view| view.actor.id.clone());
        ids.collect::<Vec<_>>()
    };
    let work = it.work().await;
    assert_eq!(
        (ids(&work), work.older, work.trashed),
        (vec!["new".to_owned()], 1, 1)
    );
    let all = it.workspace.work(&it.id, true).await.unwrap();
    assert_eq!((ids(&all).len(), all.older), (2, 0));
    // One that is not in the list can still be opened.
    assert_eq!(it.of("old").await.goal, "Sort");
    let unknown = it
        .workspace
        .work_of(&it.id, Agent::Claude, "none", None, 10);
    assert_eq!(unknown.await.unwrap_err().code, "unknown_talk");
}

#[tokio::test]
async fn reads_codex_as_far_as_it_tells() {
    let it = fixture().await;
    let event = |at: i64, kind: &str, payload: Value| json!({ "timestamp": ago(at), "type": kind, "payload": payload });
    let ask = json!({ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "Sort the list" }] });
    let patch = "*** Begin Patch\n*** Update File: src/a.rs\n*** End Patch";
    let patch = json!({ "type": "custom_tool_call", "name": "apply_patch", "call_id": "c1", "input": patch });
    let helper = json!({ "subagent": { "thread_spawn": { "parent_thread_id": "x" } } });
    let day = "codex/sessions/2026/12/25";
    let meta = |id: &str, source: Value| json!({ "id": id, "cwd": it.repo.path, "git": { "branch": "main" }, "source": source });
    it.write(
        &Path::new(day).join("rollout-x.jsonl"),
        &[
            event(9, "session_meta", meta("x", json!("cli"))),
            event(
                9,
                "turn_context",
                json!({ "model": "gpt-6.2-sol", "cwd": it.repo.path }),
            ),
            event(9, "response_item", ask.clone()),
            event(8, "response_item", patch),
        ],
    );
    it.write(
        &Path::new(day).join("rollout-y.jsonl"),
        &[
            event(7, "session_meta", meta("y", helper)),
            event(7, "response_item", ask),
        ],
    );
    let work = it.work().await;
    let x = find(&work, "x");
    assert_eq!(
        (x.actor.agent, x.actor.presence),
        (Agent::Codex, Presence::Recent)
    );
    assert_eq!(x.totals.files.iter().collect::<Vec<_>>(), ["src/a.rs"]);
    // It does not say what it used, and that is not nothing.
    assert_eq!((x.totals.spent, x.totals.cost), (None, None));
    let parent = find(&work, "y").actor.parent.clone().unwrap();
    assert_eq!((&parent.actor[..], parent.how), ("x", How::Helper));
}

#[tokio::test]
async fn nothing_is_read_without_permission() {
    let it = fixture().await;
    it.claude(
        "a",
        "Sort",
        &[user(9, json!("Sort")), answer(8, "t1", "", Value::Null)],
    );
    assert_eq!(it.work().await.actors.len(), 1);
    it.workspace.save_settings(Settings::default()).unwrap();
    let work = it.work().await;
    assert_eq!((work.actors.len(), work.older, work.trashed), (0, 0, 0));
}
