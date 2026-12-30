//! Tasks. The rehearsals in them are also what changes most often.

use owo_git_domain::model::{AgentPolicy, AiPolicy};
use owo_git_engine::git::Git;
use owo_git_engine::workspace::{Agreed, Task};
use serde_json::{Value, json};

use super::{Disk, LATER_TEXT, knows_the_same, seen, with, without};
use crate::common::TestRepo;
use crate::version_1_0_0::work as old;

const ID: &str = "abcd1234";
/// Version 1.0.0 keeps these in other files.
const NOT_IN_FIRST: [&str; 5] = ["route", "payer", "bill", "effort", "works"];

fn rehearsal() -> Value {
    let touched = json!([{ "kind": "M", "path": "a.txt" }]);
    let picture = json!({
        "dots": [{ "id": "a1", "parents": ["b2"], "subject": "fix: it", "from": "c3" }],
        "pointers": [{ "name": "refs/heads/main", "commit": "a1" }], "head": "a1",
        "branch": "main", "unstaged": touched, "staged": touched, "unstaged_total": 1,
        "staged_total": 1 });
    let secrets = json!({ "places": [{ "path": ".env", "line": 3, "kind": "private_key" }],
        "more": 1, "failed": true });
    json!({ "before": picture, "after": picture, "files": touched, "files_total": 1,
        "deleted_total": 1, "tags": touched, "conflicts": ["a.txt"], "fails": "no",
        "unknown": "why", "secrets": secrets,
        "submodules": [{ "path": "lib", "from": "a1", "to": "b2" }],
        "unpushed": [{ "path": "lib", "commits": 2 }] })
}

/// One step of each kind.
fn steps() -> Value {
    json!([
        { "kind": "user", "text": "make it" },
        { "kind": "agent", "text": "Done." },
        { "kind": "tool", "id": "1", "name": "Bash", "about": "ls", "outcome": "done" },
        { "kind": "request", "id": "2", "name": "Write", "about": "a.txt", "allowed": true,
            "unanswered": true },
        { "kind": "git", "id": "3", "operation": "commit", "command": "git commit",
            "rehearsal": rehearsal(), "allowed": false, "unanswered": true },
        { "kind": "check", "command": "make", "output": "ok", "outcome": "failed" },
        { "kind": "problem", "code": "task_cut_off", "detail": "why" },
    ])
}

fn task(beginning: &Value) -> Value {
    let tokens = json!({ "input": 1, "cached": 2, "cache_write": 3, "output": 4 });
    json!({ "route": { "provider": "custom", "model": "m" }, "payer": "metered",
        "provider_name": "Mine", "bill": { "requests": 2, "incomplete": true, "cost": 5 },
        "result": "nothing_done", "id": ID, "title": "Make it", "agent": "codex",
        "permission": "manual", "push": true, "model": "m", "effort": "high",
        "works": { "model": "m", "effort": "high" }, "state": "ready",
        "created_at": LATER_TEXT, "updated_at": LATER_TEXT,
        "tree": { "folder": "/tmp/tree", "branch": "task/it" },
        "beginning": beginning,
        "conversation": "one", "steps": steps(), "tokens": tokens, "counted": tokens,
        "check": { "command": "make", "rounds": 2 }, "tries": 1 })
}

/// A project in which agents may work, and how it is before the task.
async fn project(disk: &Disk) -> (TestRepo, String, Value) {
    let repo = TestRepo::new();
    let beginning = Git::new(&repo.path).begin(ID).await.unwrap();
    let workspace = disk.open();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.agent_policy = AgentPolicy::Allow;
    entry.ai_policy = AiPolicy::Allow;
    let id = workspace.update(entry).unwrap().id;
    (repo, id, json!(beginning))
}

#[test]
fn everything_in_a_task_is_known() {
    let beginning = json!({ "files": "a1", "head": "b2", "branch": "main" });
    knows_the_same::<Task, old::Task>(&task(&beginning));
}

#[tokio::test]
async fn a_task_and_its_second_file() {
    let disk = Disk::new();
    let (_repo, id, beginning) = project(&disk).await;
    // It worked in the project itself, and did something.
    let whole = with(
        &task(&beginning),
        &[("/tree", Value::Null), ("/result", Value::Null)],
    );
    let first = without(&whole, &NOT_IN_FIRST);
    let more = json!({ "effort": "high", "works": { "model": "m", "effort": "high" } });
    let file = format!("tasks/{id}/{ID}.json");
    let second = format!("tasks.more/{id}/{ID}.json");
    disk.put(&file, &first);
    disk.knows_the_same::<old::MoreOfTask>(&second, &more, || disk.open().task(&id, ID).map(drop));

    let workspace = disk.open();
    let agreed = Agreed::default();
    let done = workspace.accept_task(&id, ID, "feat: it", &[], &agreed);
    let done = done.await.unwrap();
    let changes = [
        ("/state", json!("accepted")),
        ("/updated_at", json!(done.updated_at)),
    ];
    let expected = seen::<old::Task>(&with(&first, &changes));
    assert_eq!(disk.read::<old::Task>(&file), expected);
    assert_eq!(disk.read::<old::MoreOfTask>(&second), more);
}

#[tokio::test]
async fn a_task_with_another_model() {
    let disk = Disk::new();
    let (_repo, id, beginning) = project(&disk).await;
    let whole = task(&beginning);
    let binding = json!({ "session": "one", "address": "a", "key": "k", "policy": "allow",
        "payer": "metered" });
    let routed = json!({ "task": whole, "binding": binding });
    let file = format!("routed-tasks/{id}/{ID}.json");
    let program = || disk.open().task(&id, ID).map(drop);
    disk.knows_the_same::<old::Routed>(&file, &routed, program);
    // It worked in the project itself.
    let routed = with(&routed, &[("/task/tree", Value::Null)]);
    disk.put(&file, &routed);

    let workspace = disk.open();
    let gone = workspace.discard_task(&id, ID, &Agreed::default()).await;
    let changes = [
        ("/task/state", json!("discarded")),
        ("/task/updated_at", json!(gone.unwrap().updated_at)),
    ];
    assert_eq!(disk.read::<old::Routed>(&file), with(&routed, &changes));
}
