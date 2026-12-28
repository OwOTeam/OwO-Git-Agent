//! Agents outside ask for a Git command, and the user decides.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[path = "../common/mod.rs"]
mod common;
mod limits;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::model::AiPolicy;
use owo_git_domain::requests::Ending;
use owo_git_domain::visits::Visitor;
use owo_git_engine::EngineError;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{
    Caller, Decided, RequestAnswer, RequestView, Stopped, VisitsChange, Workspace,
};
use serde_json::json;
use tokio::task::JoinHandle;

type Told = JoinHandle<Result<String, EngineError>>;

struct World {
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

/// A project with one staged change.
async fn world() -> World {
    let repo = TestRepo::new();
    repo.write("file.txt", "a\nb\nchanged\n");
    repo.git(&["add", "file.txt"]);
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path());
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.ai_policy = AiPolicy::Allow;
    let id = workspace.update(entry).unwrap().id;
    World {
        repo,
        workspace,
        id,
        home,
    }
}

const COMMIT: &[&str] = &["commit", "-m", "fix: x"];

impl World {
    fn asks_in(&self, folder: PathBuf, connection: &str, name: &str, args: &[&str]) -> Told {
        let caller = Caller::Outside(Visitor::new(connection, name, ""));
        let input = json!({ "folder": folder, "args": args });
        let workspace = Arc::clone(&self.workspace);
        tokio::spawn(async move { workspace.use_tool(&caller, "request_git", &input).await })
    }

    fn asks(&self, name: &str, args: &[&str]) -> Told {
        self.asks_in(self.repo.path.clone(), name, name, args)
    }

    /// The only request, as soon as it is shown for this time.
    async fn shown(&self, round: u32) -> RequestView {
        for _ in 0..3000 {
            let now = self.workspace.requests(None).await.requests;
            if let [request] = &now[..]
                && request.round >= round
                && !request.working
            {
                return request.clone();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("no question");
    }

    fn decide(&self, about: &RequestView, decision: Decided, reason: &str) -> &'static str {
        let answer = RequestAnswer {
            decision,
            round: about.round,
            reason: reason.to_owned(),
        };
        let result = self.workspace.answer_request(&about.id, &answer);
        result.map_or_else(|error| error.code, |()| "ok")
    }

    fn ended(&self) -> Option<Ending> {
        self.workspace.visits().visits[0].ended
    }

    fn commits(&self) -> String {
        self.repo.git(&["log", "--format=%s"])
    }
}

#[tokio::test]
async fn the_program_carries_out_what_the_user_agrees_to() {
    let world = world().await;
    let told = world.asks("codex-mcp-client", COMMIT);
    let request = world.shown(1).await;
    assert_eq!(request.name.as_deref(), Some("Codex"));
    assert_eq!(request.project, world.id);
    assert_eq!(request.command, "git commit -m 'fix: x'");
    assert_eq!(
        (request.branch.as_deref(), request.tree),
        (Some("main"), None)
    );
    assert!(request.warnings.is_empty() && !request.changed);
    let after = &request.rehearsal.as_ref().unwrap().after;
    assert_eq!(after.dots[0].subject, "fix: x");
    // Nothing happens before the answer.
    assert_eq!(world.commits(), "base");
    assert_eq!(world.ended(), Some(Ending::Waiting));
    let request = world.shown(1).await;
    assert_eq!(world.decide(&request, Decided::Agree, ""), "ok");
    let told = told.await.unwrap().unwrap();
    assert!(told.starts_with("Done. The user agreed.\n{"), "{told}");
    assert_eq!(world.commits(), "fix: x\nbase");
    assert_eq!(world.ended(), Some(Ending::Done));
    assert!(world.workspace.requests(None).await.requests.is_empty());
    assert_eq!(world.decide(&request, Decided::Agree, ""), "request_agreed");

    // Agreed to as well, but Git cannot do it.
    let told = world.asks("codex-mcp-client", COMMIT);
    world.decide(&world.shown(1).await, Decided::Agree, "");
    assert!(told.await.unwrap().unwrap().contains("Git could not do it"));
    assert_eq!(world.ended(), Some(Ending::Failed));
}

#[tokio::test]
async fn a_refusal_says_why_and_may_be_the_last_one() {
    let world = world().await;
    let told = world.asks("claude-code", COMMIT);
    let request = world.shown(1).await;
    world.decide(&request, Decided::No, " Say what was wrong ");
    let told = told.await.unwrap().unwrap();
    assert!(
        told.contains("Nothing was done. They wrote: \"Say what was wrong\"."),
        "{told}"
    );
    assert_eq!(world.ended(), Some(Ending::Refused));

    // It may come back with something better.
    let told = world.asks("claude-code", &["merge", "main"]);
    world.decide(&world.shown(1).await, Decided::Never, "");
    assert!(
        told.await
            .unwrap()
            .unwrap()
            .contains("do not want to be asked again")
    );
    let refused = async |world: &World| {
        let told = world
            .asks("claude-code", &["rebase", "main"])
            .await
            .unwrap();
        told.unwrap_err().code
    };
    assert_eq!(refused(&world).await, "agent_stopped");
    // The other agent is not meant.
    let told = world.asks("codex-mcp-client", COMMIT);
    world.decide(&world.shown(1).await, Decided::No, "");
    told.await.unwrap().unwrap();

    // It lasts, until the user takes it back.
    let world = World {
        workspace: open(world.home.path()),
        ..world
    };
    assert_eq!(refused(&world).await, "agent_stopped");
    let stopped = world.workspace.visits().stopped;
    assert_eq!(
        (stopped.len(), stopped[0].name.as_deref()),
        (1, Some("Claude Code"))
    );
    let whom = Stopped {
        project: world.id.clone(),
        name: Some("Claude Code".to_owned()),
    };
    assert!(world.workspace.let_ask(&whom).unwrap().stopped.is_empty());
    let told = world.asks("claude-code", COMMIT);
    world.decide(&world.shown(1).await, Decided::No, "");
    told.await.unwrap().unwrap();
    assert_eq!(world.commits(), "base");
}

#[tokio::test]
async fn nobody_is_asked_about_what_is_not_possible() {
    let world = world().await;
    for args in [
        &["config", "user.name", "x"][..],
        &["-c", "core.pager=x", "commit"],
        &["rebase", "-x", "evil", "main"],
        &["push", "https://example.com/x.git"],
        &["log"],
        &[],
    ] {
        let told = world.asks("claude-code", args).await.unwrap().unwrap();
        assert!(told.starts_with("Nothing was done. "), "{args:?}: {told}");
        assert_eq!(world.ended(), Some(Ending::NotPossible));
    }
    // It would replace a file that only the user has, also without previews.
    let repo = &world.repo;
    repo.write(".gitignore", ".env\n");
    repo.commit("rules");
    repo.git(&["switch", "-q", "-c", "other"]);
    repo.write(".env", "KEY=theirs\n");
    repo.git(&["add", "--force", ".env"]);
    repo.git(&["commit", "-q", "-m", "env"]);
    repo.git(&["switch", "-q", "main"]);
    repo.write(".env", "KEY=mine\n");
    for on in [true, false] {
        let mut settings = world.workspace.settings();
        settings.rehearse.on = on;
        world.workspace.save_settings(settings).unwrap();
        let told = world.asks("claude-code", &["switch", "other"]).await;
        let told = told.unwrap().unwrap();
        assert!(told.contains("would replace files") && told.contains(": .env."));
        assert_eq!(world.ended(), Some(Ending::NotPossible));
    }
    assert_eq!(repo.read(".env"), "KEY=mine\n");
    let caller = Caller::Outside(Visitor::new("a", "claude-code", ""));
    for args in [json!("commit"), json!([1]), json!(null)] {
        let input = json!({ "folder": world.repo.path, "args": args });
        let told = world.workspace.use_tool(&caller, "request_git", &input);
        assert_eq!(told.await.unwrap_err().code, "bad_request");
    }
    let mut entry = world.workspace.repo(&world.id).unwrap();
    entry.ai_policy = AiPolicy::LocalOnly;
    world.workspace.update(entry).unwrap();
    let told = world.asks("claude-code", COMMIT).await.unwrap();
    assert_eq!(told.unwrap_err().code, "ai_local_only");
}

#[tokio::test]
async fn agreeing_too_late_does_nothing() {
    let world = world().await;
    // Five seconds must cover both the Git preview and the pending question.
    let folder = world.home.path().join("agents/codex");
    std::fs::create_dir_all(&folder).unwrap();
    let settings = "[mcp_servers.owo-git-agent]\ncommand = \"a\"\ntool_timeout_sec = 15\n";
    std::fs::write(folder.join("config.toml"), settings).unwrap();
    let told = world.asks("codex-mcp-client", COMMIT);
    let request = world.shown(1).await;
    let told = told.await.unwrap().unwrap();
    assert!(
        told.starts_with("Nobody answered in time. Nothing was done"),
        "{told}"
    );
    assert_eq!(world.decide(&request, Decided::Agree, ""), "request_over");
    assert_eq!(world.ended(), Some(Ending::Expired));

    // The agent goes first.
    let told = world.asks("claude-code", COMMIT);
    let request = world.shown(1).await;
    told.abort();
    let _ = told.await;
    assert_eq!(world.decide(&request, Decided::Agree, ""), "request_over");
    assert_eq!(world.ended(), Some(Ending::Withdrawn));

    // The user pauses all of them.
    let told = world.asks("claude-code", COMMIT);
    let request = world.shown(1).await;
    let pause = VisitsChange {
        paused: Some(true),
        shown: None,
    };
    world.workspace.change_visits(pause).unwrap();
    assert_eq!(told.await.unwrap().unwrap_err().code, "agents_paused");
    assert_eq!(world.decide(&request, Decided::Agree, ""), "request_over");
    assert!(world.workspace.requests(None).await.requests.is_empty());
    assert_eq!(world.commits(), "base");
}
