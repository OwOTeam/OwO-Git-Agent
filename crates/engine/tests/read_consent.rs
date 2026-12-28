//! FR-199. An agent has to wait before even a file name can go out.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::model::AiPolicy;
use owo_git_domain::visits::Visitor;
use owo_git_engine::EngineError;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{
    Caller, Decided, REQUEST, ReadDecision, ReadView, RequestAnswer, TOOLS, VisitsChange,
    Workspace, explain, reads_project,
};
use serde_json::json;
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

type Call = JoinHandle<Result<String, EngineError>>;
struct World {
    repo: TestRepo,
    workspace: Arc<Workspace>,
    id: String,
    home: tempfile::TempDir,
}

async fn world() -> World {
    let repo = TestRepo::new();
    repo.git(&["switch", "-q", "-c", "private-branch"]);
    repo.write("private-file", "private-content");
    let home = tempfile::tempdir().unwrap();
    let workspace = Arc::new(Workspace::open(Home::isolated_in(home.path())).unwrap());
    let id = workspace.add(&repo.path).await.unwrap().id;
    World {
        repo,
        workspace,
        id,
        home,
    }
}

impl World {
    fn call(&self, name: &str, tool: &'static str) -> Call {
        let visitor = Visitor::new("one", name, "");
        let input = json!({
            "folder": self.repo.path, "path": "private-file", "job": "1",
            "source": "not-there", "commit": "not-there", "args": ["add", "private-file"],
            "agent": "claude", "id": "test-talk", "question":"check",
            "decision": "allow", "ai_policy": "allow"
        });
        let workspace = self.workspace.clone();
        tokio::spawn(async move {
            workspace
                .use_tool(&Caller::Outside(visitor), tool, &input)
                .await
        })
    }

    async fn shown(&self, count: usize) -> ReadView {
        timeout(Duration::from_secs(5), async {
            loop {
                let all = self.workspace.requests(None).await;
                assert!(all.requests.is_empty());
                assert!(all.reads.len() <= 1);
                if let Some(one) = all.reads.first()
                    && one.agents.len() == count
                {
                    return one.clone();
                }
                sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap()
    }

    fn set(&self, policy: AiPolicy) {
        let mut entry = self.workspace.repo(&self.id).unwrap();
        entry.ai_policy = policy;
        self.workspace.update(entry).unwrap();
    }
}

async fn refused(call: Call, code: &str) {
    let error = timeout(Duration::from_secs(2), call)
        .await
        .unwrap()
        .unwrap()
        .unwrap_err();
    assert_eq!(error.code, code);
    assert!(error.detail.is_empty());
    let text = explain(&error);
    assert!(!text.contains("private") && !text.contains("not-there"));
    if code == "ai_consent_needed" {
        assert!(text.contains("did not consent") && text.contains("Do not ask again"));
        assert!(text.contains("Settings → Permissions"));
    }
}

#[tokio::test]
async fn only_quotas_are_independent_and_no_tool_can_consent() {
    let protected = [
        "project_status",
        "preview_integration",
        "conflicts",
        "board",
        "ci_runs",
        "ci_log",
        "commits",
        "show_commit",
        "line_history",
        "disk_usage",
        "request_git",
        "talks",
        "talk",
        "ask_talk",
    ];
    let tools: Vec<_> = TOOLS
        .iter()
        .chain([&REQUEST])
        .map(|tool| tool.name)
        .collect();
    assert_eq!(tools.len(), protected.len() + 1);
    assert!(tools.contains(&"quotas") && !reads_project("quotas"));
    assert!(!reads_project("answer_read"));
    let world = world().await;
    let mut settings = world.workspace.settings();
    settings.read_claude = Some(true);
    world.workspace.save_settings(settings).unwrap();
    let mut calls = Vec::new();
    for tool in protected {
        assert!(tools.contains(&tool) && reads_project(tool));
        calls.push(world.call(tool, tool));
    }
    let one = world.shown(calls.len()).await;
    assert_eq!(one.project, world.id);
    assert!(calls.iter().all(|call| !call.is_finished()));
    assert!(world.workspace.visits().visits.is_empty());
    assert!(!serde_json::to_string(&one).unwrap().contains("private"));
    let git = RequestAnswer {
        decision: Decided::Agree,
        round: 1,
        reason: String::new(),
    };
    assert!(world.workspace.answer_request(&one.id, &git).is_err());
    world
        .workspace
        .answer_read(&one.id, ReadDecision::No)
        .unwrap();
    for call in calls {
        refused(call, "ai_consent_needed").await;
    }
    assert!(world.workspace.requests(None).await.reads.is_empty());
    assert!(
        world
            .workspace
            .answer_read(&one.id, ReadDecision::Allow)
            .is_err()
    );
    assert_eq!(
        world.workspace.repo(&world.id).unwrap().ai_policy,
        AiPolicy::Ask
    );
    // Even another tool on a new connection cannot immediately ask again.
    let same = Caller::Outside(Visitor::new("two", "board", ""));
    let input = json!({"folder": world.repo.path});
    let again = world.workspace.use_tool(&same, "conflicts", &input);
    assert_eq!(
        timeout(Duration::from_secs(1), again)
            .await
            .unwrap()
            .unwrap_err()
            .code,
        "ai_consent_needed"
    );
}

#[tokio::test]
async fn a_refusal_is_scoped_to_one_project_one_agent_and_one_run() {
    let mut world = world().await;
    for who in ["first", "another"] {
        let call = world.call(who, "board");
        let one = world.shown(1).await;
        world
            .workspace
            .answer_read(&one.id, ReadDecision::No)
            .unwrap();
        refused(call, "ai_consent_needed").await;
    }
    refused(world.call("first", "board"), "ai_consent_needed").await;

    let other = TestRepo::new();
    let second = world.workspace.add(&other.path).await.unwrap();
    let first = std::mem::replace(&mut world.repo, other);
    let call = world.call("first", "board");
    let one = world.shown(1).await;
    assert_eq!(one.project, second.id);
    world
        .workspace
        .answer_read(&one.id, ReadDecision::No)
        .unwrap();
    refused(call, "ai_consent_needed").await;

    world.repo = first;
    world.workspace = Arc::new(Workspace::open(Home::isolated_in(world.home.path())).unwrap());
    let call = world.call("first", "board");
    let one = world.shown(1).await;
    assert_eq!(one.project, world.id);
    world
        .workspace
        .answer_read(&one.id, ReadDecision::Allow)
        .unwrap();
    assert!(call.await.unwrap().is_ok());
}

#[tokio::test]
async fn one_answer_for_everyone_and_the_latest_settings_are_kept() {
    let world = world().await;
    let a = world.call("claude-code", "project_status");
    let first = world.shown(1).await;
    let b = world.call("B\n\u{202e}ot", "board");
    let one = world.shown(2).await;
    assert_eq!(first.id, one.id);
    assert_eq!(
        one.agents,
        [Some("Claude Code".into()), Some("B ot".into())]
    );
    let mut entry = world.workspace.repo(&world.id).unwrap();
    entry.name = "renamed".into();
    world.workspace.update(entry).unwrap();
    world
        .workspace
        .answer_read(&one.id, ReadDecision::Allow)
        .unwrap();
    let text = a.await.unwrap().unwrap();
    assert!(text.contains("private-branch") && text.contains("private-file"));
    assert!(b.await.unwrap().is_ok());
    let again = Workspace::open(Home::isolated_in(world.home.path())).unwrap();
    let saved = again.repo(&world.id).unwrap();
    assert_eq!(saved.name, "renamed");
    assert_eq!(saved.ai_policy, AiPolicy::Allow);
    assert!(world.call("another", "board").await.unwrap().is_ok());
}

#[tokio::test]
async fn settings_can_answer_and_local_only_never_prompts() {
    let world = world().await;
    let a = world.call("a", "project_status");
    let question = world.shown(1).await;
    world.set(AiPolicy::LocalOnly);
    refused(a, "ai_local_only").await;
    assert!(
        world
            .workspace
            .answer_read(&question.id, ReadDecision::Allow)
            .is_err()
    );
    refused(world.call("b", "request_git"), "ai_local_only").await;
    world.set(AiPolicy::Ask);
    let b = world.call("b", "board");
    world.shown(1).await;
    world.set(AiPolicy::Allow);
    assert!(b.await.unwrap().is_ok());
    world.set(AiPolicy::Ask);
    let c = world.call("c", "board");
    let question = world.shown(1).await;
    world
        .workspace
        .answer_read(&question.id, ReadDecision::LocalOnly)
        .unwrap();
    refused(c, "ai_local_only").await;
    assert_eq!(
        world.workspace.repo(&world.id).unwrap().ai_policy,
        AiPolicy::LocalOnly
    );
}

#[tokio::test]
async fn disconnect_pause_and_shutdown_withdraw_live_questions() {
    let world = world().await;
    let a = world.call("a", "board");
    let b = world.call("b", "board");
    let one = world.shown(2).await;
    a.abort();
    let _ = a.await;
    assert_eq!(world.shown(1).await.agents, [Some("b".into())]);
    b.abort();
    let _ = b.await;
    assert!(world.workspace.requests(None).await.reads.is_empty());
    assert!(
        world
            .workspace
            .answer_read(&one.id, ReadDecision::Allow)
            .is_err()
    );
    let pause = |on| {
        world
            .workspace
            .change_visits(VisitsChange {
                paused: Some(on),
                shown: None,
            })
            .unwrap()
    };
    let c = world.call("a", "board");
    world.shown(1).await;
    pause(true);
    refused(c, "agents_paused").await;
    refused(world.call("a", "board"), "agents_paused").await;
    assert!(world.workspace.requests(None).await.reads.is_empty());
    pause(false);
    let d = world.call("a", "board");
    world.shown(1).await;
    world.workspace.close_requests();
    refused(d, "cancelled").await;
}

#[tokio::test]
async fn a_command_needs_a_second_yes() {
    let world = world().await;
    let git = world.call("a", "request_git");
    let first = world.shown(1).await;
    world
        .workspace
        .answer_read(&first.id, ReadDecision::Allow)
        .unwrap();
    let second = timeout(Duration::from_secs(10), async {
        loop {
            let all = world.workspace.requests(None).await;
            assert!(all.reads.is_empty());
            if let Some(one) = all.requests.first() {
                return one.clone();
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert_ne!(first.id, second.id);
    assert_eq!(first.ends, second.ends);
    assert!(second.command.contains("private-file") && !git.is_finished());
    let answer = RequestAnswer {
        decision: Decided::No,
        round: second.round,
        reason: String::new(),
    };
    world.workspace.answer_request(&second.id, &answer).unwrap();
    assert!(git.await.unwrap().unwrap().contains("said no"));
    assert!(
        world
            .repo
            .git(&["diff", "--cached", "--name-only"])
            .is_empty()
    );
}

#[cfg(unix)]
#[tokio::test]
async fn the_locked_screen_sees_only_names() {
    use std::os::unix::fs::PermissionsExt;
    let mut world = world().await;
    let script = world.home.path().join("speaker");
    let file = world.home.path().join("told");
    std::fs::write(
        &script,
        format!("#!/bin/sh\necho \"$1|$2\" > '{}'\n", file.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let workspace = Workspace::open(Home::isolated_in(world.home.path())).unwrap();
    let none = std::path::Path::new("/no/agent");
    world.workspace = Arc::new(workspace.with_agents(none, none).with_speaker(&script));
    let call = world.call("codex-mcp-client", "request_git");
    timeout(Duration::from_secs(5), async {
        while std::fs::read_to_string(&file)
            .unwrap_or_default()
            .is_empty()
        {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    let message = std::fs::read_to_string(file).unwrap();
    assert!(message.contains("Codex") && message.trim_end().ends_with("|repo"));
    assert!(!message.contains("private") && !message.contains("git add"));
    call.abort();
    let _ = call.await;
}
