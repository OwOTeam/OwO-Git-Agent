//! What Codex does not say, although it is followed: the end of a step that was
//! refused, and a turn that broke off. And a task of this program, which has the
//! same hook. The conversations are invented.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
#[cfg(unix)]
use std::time::{Duration, Instant};

use common::follow::{last, now};
use common::talks::{Fixture, fixture};
use owo_git_domain::board::Agent;
use owo_git_domain::time::rfc3339;
use owo_git_domain::work::desks::lamp::Light;
use owo_git_domain::work::desks::{Doing, State, Why};
use owo_git_engine::workspace::Followed;
use serde_json::{Value, json};

/// A conversation of Codex. Times are seconds since 1970.
struct Codex<'a> {
    it: &'a Fixture,
    talk: &'a str,
    lines: Vec<Value>,
}

impl<'a> Codex<'a> {
    fn note(&mut self, at: i64, kind: &str, payload: Value) {
        let line = json!({ "timestamp": rfc3339(at), "type": kind, "payload": payload });
        self.lines.push(line);
        let file = format!("codex/sessions/2026/12/26/rollout-{}.jsonl", self.talk);
        self.it.write(Path::new(&file), &self.lines);
    }

    fn begin(it: &'a Fixture, talk: &'a str, parent: Option<&str>, at: i64) -> Codex<'a> {
        let lines = Vec::new();
        let mut codex = Codex { it, talk, lines };
        let begun = json!({ "id": talk, "cwd": it.repo.path, "parent_thread_id": parent });
        codex.note(at, "session_meta", begun);
        let words = json!([{ "type": "input_text", "text": "Sort the list" }]);
        let ask = json!({ "type": "message", "role": "user", "content": words });
        codex.note(at, "response_item", ask);
        codex
    }

    fn call(&mut self, at: i64, id: &str) {
        let arguments = json!({ "command": ["bash", "-lc", "cargo test"] }).to_string();
        let call = json!({ "type": "function_call", "name": "shell", "call_id": call_of(self.talk, id), "arguments": arguments });
        self.note(at, "response_item", call);
    }

    fn result(&mut self, at: i64, id: &str, output: &str) {
        let result = json!({ "type": "function_call_output", "call_id": call_of(self.talk, id), "output": output });
        self.note(at, "response_item", result);
    }
}

/// Two conversations with the same calls would be copies of each other.
fn call_of(talk: &str, id: &str) -> String {
    format!("{talk}-{id}")
}

fn step_of(talk: &str, id: &str) -> Value {
    json!({ "tool_name": "Bash", "tool_use_id": call_of(talk, id), "tool_input": { "command": "cargo test" } })
}

#[tokio::test]
async fn a_step_that_codex_does_not_end_is_over_when_the_records_say_so() {
    let it = fixture().await;
    let start = now() / 1000 - 55;
    let hook = async |after: i64, event: &str, id: &str| {
        let at = (start + after) * 1000;
        it.hook_of(Agent::Codex, "x", at, event, step_of("x", id))
            .await;
    };
    // Two that do the same. Only one of them has a hook.
    let mut both = ["x", "y"].map(|talk| Codex::begin(&it, talk, None, start));
    both.iter_mut().for_each(|one| one.call(start + 5, "c1"));
    it.follow().await;
    hook(5, "PreToolUse", "c1").await;
    hook(6, "PermissionRequest", "c1").await;
    assert_eq!(last(&it.desk_of("x").await).0, State::YourTurn);
    assert_eq!(it.listed("x").await, Some(Followed::Asks));

    // It was refused, and no message says so. The next ones go on.
    for one in &mut both {
        one.result(start + 15, "c1", "rejected by the user");
        for (id, at) in [("c2", 17), ("c3", 27)] {
            one.call(start + at, id);
            one.result(start + at + 8, id, "Exit code: 0");
        }
        one.call(start + 45, "c4");
    }
    for (id, at) in [("c2", 17), ("c3", 27)] {
        hook(at, "PreToolUse", id).await;
        hook(at + 8, "PostToolUse", id).await;
    }
    hook(45, "PreToolUse", "c4").await;
    let (followed, alone) = (it.desk_of("x").await, it.desk_of("y").await);
    assert!(followed.live && !alone.live);
    assert_eq!(followed.spells, alone.spells);
    assert_eq!(last(&followed).0, State::Working);
    assert!(it.view().await.needs.is_empty());
    assert_eq!(it.listed("x").await, Some(Followed::Goes));
}

#[tokio::test]
async fn a_turn_of_codex_that_breaks_off_is_over_everywhere() {
    let it = fixture().await;
    let start = now() / 1000 - 30;
    let mut codex = Codex::begin(&it, "x", None, start);
    codex.call(start + 5, "c1");
    codex.result(start + 25, "c1", "Exit code: 0");
    it.follow().await;
    for (at, event) in [(5, "PreToolUse"), (25, "PostToolUse")] {
        let at = (start + at) * 1000;
        it.hook_of(Agent::Codex, "x", at, event, step_of("x", "c1"))
            .await;
    }
    assert_eq!(it.listed("x").await, Some(Followed::Goes));
    // Right after the last message, and there is none about this.
    let full =
        json!({ "type": "error", "message": "x", "codex_error_info": "usage_limit_exceeded" });
    codex.note(start + 26, "event_msg", full);
    let (why, what) = (Why::Limit, String::new());
    let broke = (State::Failed, Doing::Broke { why, what });
    assert_eq!(last(&it.desk_of("x").await), broke);
    assert_eq!(it.lamps().await[0].lamp.light, Light::Limit);
    assert_eq!(it.listed("x").await, None);
}

/// The stand-ins for agents are programs that Windows cannot start.
#[cfg(unix)]
#[tokio::test]
async fn a_task_that_wants_a_permission_waits_in_this_program() {
    use common::talks::{ago, find};
    use owo_git_engine::follow::{Ear, step};
    use owo_git_engine::store::Home;
    use std::sync::Arc;

    use owo_git_domain::model::AgentPolicy;
    use owo_git_domain::task::{self, Permission};
    use owo_git_engine::workspace::{Heard, NewTask, Workspace};

    let it = fixture().await;
    let program = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
    let own = Workspace::open(Home::isolated_in(it.home.path())).unwrap();
    let own = Arc::new(own.with_agents(Path::new("/no/claude"), &program));
    let mut entry = own.repo(&it.id).unwrap();
    entry.agent_policy = AgentPolicy::Allow;
    own.update(entry).unwrap();
    own.listen(7).unwrap();
    own.follow(&it.id, true).await.unwrap();
    let new = NewTask {
        agent: Agent::Codex,
        permission: Permission::Manual,
        tree: false,
        push: false,
        model: None,
        seen_model: None,
        text: "write a file".to_owned(),
        check: None,
        card: None,
        route: None,
        seen_route: None,
        seen_board: None,
    };
    let begun = own.begin_task(&it.id, new).await.unwrap().id;
    let start = Instant::now();
    let talk = loop {
        assert!(start.elapsed() < Duration::from_secs(60), "it never asked");
        let now = own.task(&it.id, &begun).unwrap();
        if let (task::State::Asking, Some(talk)) = (now.state, now.conversation) {
            break talk;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    // The agent reads the settings of the user, so its hook speaks as well.
    let start = now() / 1000 - 20;
    Codex::begin(&it, &talk, None, start).call(start + 5, "c1");
    Codex::begin(&it, "helper", Some(&talk), start).call(start + 5, "c1");
    let key = Ear::find(&Home::isolated_in(it.home.path())).unwrap().key;
    let look = async |helper: Option<&str>, event: &str, after: i64| {
        let mut message = step_of(helper.unwrap_or(&talk), "c1");
        message["hook_event_name"] = json!(event);
        message["session_id"] = json!(talk);
        if let Some(helper) = helper {
            message["agent_id"] = json!(helper);
        }
        message["cwd"] = json!(it.repo.path);
        let at = (start + after) * 1000;
        let step = step(Agent::Codex, message.to_string().as_bytes(), at).unwrap();
        assert_eq!(own.hear_step(&key, step).await, Heard::Kept);
        let desks = own.desks(&it.id, &ago(300)).await.unwrap().desks;
        let desk = desks
            .into_iter()
            .find(|desk| desk.id == helper.unwrap_or(&talk))
            .unwrap();
        let lamps = own.lamps().await.unwrap();
        (last(&desk), desk.live, lamps[0].lamp.light)
    };
    let waits = (State::YourTurn, Doing::WantsPermission);
    for (event, after) in [("PreToolUse", 5), ("PermissionRequest", 6)] {
        let expected = (waits.clone(), false, Light::Waits);
        assert_eq!(look(None, event, after).await, expected, "{event}");
        // Nobody could answer a helper in a terminal either.
        let (helper, _, _) = look(Some("helper"), event, after).await;
        assert_eq!(helper.0, State::Working, "{event}");
    }
    let work = own.work(&it.id, Default::default()).await.unwrap();
    assert_eq!(find(&work, &talk).hook, None);
    own.stop_task(&it.id, &begun).await.unwrap();
}

#[tokio::test]
async fn a_codex_helper_with_a_thread_id_asks_its_parent() {
    use common::talks::find;
    use owo_git_domain::work::links::How;
    use owo_git_engine::workspace::Lately;

    let it = fixture().await;
    let start = now() / 1000 - 20;
    let mut lead = Codex::begin(&it, "lead", None, start);
    lead.note(
        start + 1,
        "event_msg",
        json!({ "type": "task_complete", "last_agent_message": "Sent." }),
    );
    let mut helper = Codex::begin(&it, "helper", Some("lead"), start + 2);
    helper.call(start + 2, "c1");
    // The hook can describe a question before its record has the closing words.
    it.follow().await;
    let question = json!({ "tool_name": "AskUserQuestion", "tool_use_id": "ask" });
    it.hook_of(
        Agent::Codex,
        "helper",
        (start + 3) * 1000,
        "PreToolUse",
        question,
    )
    .await;
    let desk = it.desk_of("helper").await;
    assert_eq!(
        (desk.is_helper, desk.chief.as_deref()),
        (true, Some("lead"))
    );
    assert_eq!(last(&desk).0, State::Halted);
    assert!(it.view().await.needs.is_empty());
    assert!(it.lamps().await.is_empty());

    helper.note(
        start + 4,
        "event_msg",
        json!({ "type": "task_complete", "last_agent_message": "Ascending or descending?" }),
    );
    let work = it.work().await;
    let helper = find(&work, "helper");
    assert_eq!(helper.actor.helper_parent(), Some("lead"));
    assert_eq!(helper.actor.parent.as_ref().unwrap().how, How::Helper);
    let outcome = helper.outcome.as_ref().unwrap();
    let text = "Ascending or descending?".to_owned();
    assert_eq!(
        (&outcome.doing, outcome.waits),
        (&Doing::Asked { text }, false)
    );

    let timeline = it.workspace.timeline(&it.id, Lately::Week).await.unwrap();
    let ids: Vec<_> = timeline
        .rows
        .iter()
        .map(|one| one.row.who.id.as_str())
        .collect();
    assert_eq!(ids, ["lead"]);
}
