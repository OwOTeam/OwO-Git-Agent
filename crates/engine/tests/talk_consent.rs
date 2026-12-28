//! FR-203. No agent should be able to tell from an unanswered or refused call
//! whether the conversation is real, or who else has asked for it.
#![allow(clippy::unwrap_used)]

mod common;
use owo_git_engine::workspace::SharingLevel::{Ask, First};

use std::time::Duration;

use common::talks::{Fixture, fixture, turn};
use owo_git_domain::model::AiPolicy;
use owo_git_domain::visits::Visitor;
use owo_git_engine::EngineError;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{
    Caller, ReadDecision, ReadView, TOOLS, VisitsChange, Workspace, explain,
};
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

type Call = JoinHandle<Result<String, EngineError>>;
const DENIED: &str = "talk_consent_needed";
const READER: &str = "codex-mcp-client";

async fn example() -> Fixture {
    let mut it = fixture().await;
    let codex = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
    let workspace = std::sync::Arc::into_inner(it.workspace).unwrap();
    it.workspace = std::sync::Arc::new(workspace.with_agents("/no/claude".as_ref(), &codex));
    it.claude("one", "Private title", &turn(81, "Confidential words"));
    it.claude("two", "Another title", &turn(79, "Another exchange"));
    it
}

impl Fixture {
    fn policy(&self, policy: AiPolicy) {
        let mut repo = self.workspace.repo(&self.id).unwrap();
        repo.ai_policy = policy;
        self.workspace.update(repo).unwrap();
    }
    fn sources(&self, claude: bool, codex: bool) {
        let mut settings = self.workspace.settings();
        settings.read_claude = Some(claude);
        settings.read_codex = Some(codex);
        self.workspace.save_settings(settings).unwrap();
    }
    fn pause(&self, on: bool) {
        self.workspace
            .change_visits(VisitsChange {
                paused: Some(on),
                shown: None,
            })
            .unwrap();
    }
    fn request(&self, connection: &str, name: &str, tool: &'static str, mut input: Value) -> Call {
        let workspace = self.workspace.clone();
        let caller = Caller::Outside(Visitor::new(connection, name, ""));
        if input.get("folder").is_none() {
            input["folder"] = json!(self.repo.path);
        }
        tokio::spawn(async move { workspace.use_tool(&caller, tool, &input).await })
    }
    fn read(&self, connection: &str, name: &str, id: &str) -> Call {
        self.request(connection,name,"talk",json!({
            "agent":"claude","id":id,"own":true,"decision":"project","allow":true,"conversation":id
        }))
    }
    async fn pending(&self, count: usize) -> Vec<ReadView> {
        timeout(Duration::from_secs(8), async {
            loop {
                let questions = self.workspace.requests(None).await;
                assert!(questions.requests.is_empty());
                if questions.reads.len() == count {
                    return questions.reads;
                }
                sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap()
    }
    async fn question(&self, talk: bool) -> String {
        let view = self.pending(1).await.pop().unwrap();
        assert_eq!(view.project, self.id);
        assert_eq!(view.talk.is_some(), talk);
        let text = serde_json::to_string(&view).unwrap();
        assert!(!text.contains("Confidential"));
        if !talk {
            assert!(!text.contains("Private"));
        }
        view.id
    }
    async fn answer(&self, decision: ReadDecision) {
        self.workspace
            .answer_read(&self.question(true).await, decision)
            .unwrap();
    }
}

async fn finish(call: Call) -> Result<String, EngineError> {
    timeout(Duration::from_secs(8), call)
        .await
        .unwrap()
        .unwrap()
}

async fn denied(call: Call, why: &'static str) -> String {
    let error = finish(call).await.unwrap_err();
    assert_eq!(error, EngineError::code(why));
    let message = explain(&error);
    assert!(!message.contains("Private") && !message.contains("Confidential"));
    message
}

#[tokio::test]
async fn earlier_gates_win_and_cannot_be_skipped_even_by_global_sharing() {
    let it = example().await;
    it.sources(false, false);
    it.workspace.set_sharing(None, Some(Ask)).unwrap();
    it.policy(AiPolicy::LocalOnly);
    it.pause(true);
    let unknown = || it.request("a", READER, "talks", json!({"folder":it.home.path()}));
    denied(unknown(), "agents_paused").await;
    it.pause(false);
    denied(unknown(), "unknown_project").await;
    denied(it.read("a", READER, "one"), "ai_local_only").await;
    it.policy(AiPolicy::Ask);
    denied(it.request("a", READER, "talks", json!({})), "talk_read_off").await;
    it.sources(false, true);
    denied(it.read("a", READER, "one"), "talk_read_off").await;
    it.pending(0).await;
    it.sources(true, true);
    let read = it.read("a", READER, "one");
    let code = it.question(false).await;
    assert!(!read.is_finished());
    assert!(
        it.workspace
            .answer_read(&code, ReadDecision::Project)
            .is_err()
    );
    it.workspace.answer_read(&code, ReadDecision::No).unwrap();
    denied(read, "ai_consent_needed").await;
    it.pending(0).await;
}

#[tokio::test]
async fn code_then_title_then_a_separate_question_even_when_the_id_is_unknown() {
    let it = example().await;
    let read = it.read("a", READER, "one");
    let code = it.question(false).await;
    assert!(it.workspace.visits().visits.is_empty());
    it.workspace
        .answer_read(&code, ReadDecision::Allow)
        .unwrap();
    let talk = it.question(true).await;
    assert_ne!(code, talk);
    assert!(!read.is_finished());
    for tool in TOOLS {
        let listing = format!("{} {} {}", tool.name, tool.about, tool.schema());
        assert!(!listing.contains("Private title") && !listing.contains("Confidential"));
        assert!(!listing.contains(&it.id) && !listing.contains(&talk));
    }
    assert!(
        it.workspace
            .answer_read(&talk, ReadDecision::Allow)
            .is_err()
    );
    let list = finish(it.request("a", READER, "talks", json!({})))
        .await
        .unwrap();
    assert!(list.contains("Private title") && !list.contains("Confidential"));
    it.workspace.answer_read(&talk, ReadDecision::No).unwrap();
    let refusal = denied(read, DENIED).await;
    assert_eq!(
        denied(it.read("b", READER, "missing"), DENIED).await,
        refusal
    );
    it.pending(0).await;

    let unknown = it.read("c", "claude-code", "missing");
    it.question(true).await;
    assert!(!unknown.is_finished());
    it.answer(ReadDecision::No).await;
    assert_eq!(denied(unknown, DENIED).await, refusal);
    let visits = serde_json::to_string(&it.workspace.visits()).unwrap();
    for hidden in ["Private", "Confidential", "missing", "Another title"] {
        assert!(!visits.contains(hidden));
    }
}

#[tokio::test]
async fn once_has_four_boundaries_and_same_name_is_not_proof_of_ownership() {
    let it = example().await;
    it.policy(AiPolicy::Allow);
    let one = it.read("a", READER, "one");
    it.answer(ReadDecision::Once).await;
    assert!(finish(one).await.unwrap().contains("Confidential"));
    assert!(finish(it.read("a", READER, "one")).await.is_ok());
    assert!(it.workspace.sharing().active.contains(&it.id));
    let calls = [
        it.read("a", READER, "two"),
        it.read("a", "claude-code", "one"),
        it.read("b", READER, "one"),
        it.request("a", READER, "talk", json!({"id":"one","agent":"codex"})),
    ];
    it.pending(4).await;
    assert!(calls.iter().all(|call| !call.is_finished()));
    it.workspace.set_sharing(Some(&it.id), Some(First)).unwrap();
    for call in calls {
        denied(call, DENIED).await;
    }
    assert!(it.workspace.sharing().active.is_empty());
    let again = it.read("a", READER, "one");
    it.answer(ReadDecision::Once).await;
    finish(again).await.unwrap();
    {
        let connection = it.workspace.watch_sharing("a");
        tokio::select! {
            biased;
            () = connection => panic!("ended before disconnect"),
            () = tokio::task::yield_now() => {}
        }
    }
    assert!(it.workspace.sharing().active.is_empty());
    let after = it.read("a", READER, "one");
    it.answer(ReadDecision::No).await;
    denied(after, DENIED).await;
}

#[tokio::test]
async fn disconnect_withdraws_only_that_call_and_late_answers_cannot_grant() {
    let it = example().await;
    it.policy(AiPolicy::Allow);
    let a = it.read("a", READER, "one");
    let first = it.question(true).await;
    let version = it.workspace.requests(None).await.version;
    let b = it.read("a", READER, "one");
    let changed = timeout(Duration::from_secs(8), it.workspace.requests(Some(version)))
        .await
        .unwrap();
    assert_eq!(changed.reads.len(), 1);
    a.abort();
    let _ = a.await;
    assert_eq!(it.question(true).await, first);
    b.abort();
    let _ = b.await;
    it.pending(0).await;
    assert!(
        it.workspace
            .answer_read(&first, ReadDecision::Project)
            .is_err()
    );
    assert!(it.workspace.sharing().projects.is_empty());
    let another = it.read("b", READER, "two");
    it.question(true).await;
    it.pause(true);
    denied(another, "agents_paused").await;
    it.pause(false);
    let third = it.read("c", READER, "one");
    it.question(true).await;
    it.workspace.close_requests();
    denied(third, "cancelled").await;
}

#[tokio::test]
async fn saving_and_revoking_while_other_windows_wait() {
    let it = example().await;
    let workspace = &it.workspace;
    let code = it.request("b", "other", "board", json!({}));
    let read = it.read("a", READER, "one");
    timeout(Duration::from_secs(5), async {
        while it.pending(1).await[0].agents.len() != 2 {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    workspace.set_sharing(None, Some(First)).unwrap();
    denied(read, DENIED).await;
    it.policy(AiPolicy::Allow);
    finish(code).await.unwrap();
    let a = it.read("a", READER, "one");
    let b = it.read("b", "other", "two");
    let questions = it.pending(2).await;
    workspace
        .answer_read(&questions[0].id, ReadDecision::Project)
        .unwrap();
    finish(a).await.unwrap();
    finish(b).await.unwrap();
    assert!(workspace.sharing().projects.contains_key(&it.id));
    let saved = Workspace::open(Home::isolated_in(it.home.path())).unwrap();
    assert!(saved.sharing().projects.contains_key(&it.id));
    workspace.set_sharing(None, Some(Ask)).unwrap();
    workspace.set_sharing(None, Some(First)).unwrap();
    finish(it.read("c", READER, "two")).await.unwrap();
    workspace.set_sharing(Some(&it.id), None).unwrap();
    let pending = it.read("d", READER, "two");
    it.question(true).await;
    workspace.set_sharing(None, Some(Ask)).unwrap();
    finish(pending).await.unwrap();
    workspace.set_sharing(None, Some(First)).unwrap();
    let pending = it.read("d", READER, "two");
    it.question(true).await;
    it.sources(false, true);
    denied(pending, "talk_read_off").await;
    it.sources(true, true);
    let pending = it.read("d", READER, "two");
    it.question(true).await;
    it.policy(AiPolicy::LocalOnly);
    denied(pending, "ai_local_only").await;
    it.policy(AiPolicy::Allow);
    let pending = it.read("d", READER, "two");
    it.question(true).await;
    workspace.remove(&it.id).unwrap();
    denied(pending, "unknown_project").await;
}

#[tokio::test]
async fn a_submodule_never_borrows_its_parents_permissions() {
    let it = example().await;
    it.policy(AiPolicy::Allow);
    it.workspace.set_sharing(Some(&it.id), Some(Ask)).unwrap();
    it.repo.git(&["init", "-q", "inside"]);
    let folder = it.repo.path.join("inside");
    let list = || it.request("a", READER, "talks", json!({"folder":folder}));
    denied(list(), "unknown_project").await;
    let mut repo = it.workspace.add(&folder).await.unwrap();
    repo.ai_policy = AiPolicy::LocalOnly;
    it.workspace.update(repo).unwrap();
    denied(list(), "ai_local_only").await;
}

#[cfg(unix)]
#[tokio::test]
async fn both_questions_share_the_tool_deadline_and_expire_without_permission() {
    let it = example().await;
    let folder = it.home.path().join("agents/codex");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("config.toml"),
        "[mcp_servers.owo-git-agent]\ntool_timeout_sec = 14\n",
    )
    .unwrap();
    let read = it.read("a", READER, "one");
    let code = it.pending(1).await.pop().unwrap();
    assert!(code.talk.is_none());
    // Cross a wall-clock second so restarting a four-second wait cannot pass.
    sleep(Duration::from_millis(1100)).await;
    it.workspace
        .answer_read(&code.id, ReadDecision::Allow)
        .unwrap();
    let talk = it.pending(1).await.pop().unwrap();
    assert!(talk.talk.is_some());
    assert_eq!(talk.ends, code.ends);
    let version = it.workspace.requests(None).await.version;
    let gone = timeout(Duration::from_secs(5), it.workspace.requests(Some(version)))
        .await
        .unwrap();
    assert!(gone.reads.is_empty());
    assert!(denied(read, "request_over").await.contains("expired"));
    assert!(it.workspace.sharing().active.is_empty());
    assert_eq!(
        it.workspace
            .answer_read(&talk.id, ReadDecision::Once)
            .unwrap_err()
            .code,
        "request_over"
    );
    denied(it.read("a", READER, "one"), DENIED).await;
    it.pending(0).await;
}
