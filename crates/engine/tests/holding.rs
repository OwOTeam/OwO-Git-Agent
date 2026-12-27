//! Lines with Git that agents run in the user's own terminal: they wait until
//! the user has seen what they do, and the agent runs them itself afterwards.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::TestRepo;
use owo_git_domain::board::Agent;
use owo_git_domain::follow::Who;
use owo_git_domain::git_command::{Operation, Shell};
use owo_git_domain::hold::{Held, Verdict};
use owo_git_domain::requests::{Ending, Warning};
use owo_git_engine::EngineError;
use owo_git_engine::hold::{Answer, Gate};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Decided, RequestAnswer, RequestView, VisitsChange, Workspace};
use tokio::task::JoinHandle;

type Told = JoinHandle<Result<Answer, EngineError>>;

/// For previews on a busy computer. Without it, a line waits for ten minutes.
const PATIENCE: Duration = Duration::from_secs(20);

struct World {
    repo: TestRepo,
    workspace: Arc<Workspace>,
    id: String,
    home: tempfile::TempDir,
}

/// A project that is held, with one change that is not staged.
async fn world_with(change: impl FnOnce(Workspace) -> Workspace) -> World {
    let repo = TestRepo::new();
    repo.write("file.txt", "a\nb\nchanged\n");
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let workspace = Arc::new(change(workspace));
    let id = workspace.add(&repo.path).await.unwrap().id;
    workspace.open_gate(7).unwrap();
    workspace.hold(&id, true).unwrap();
    World {
        repo,
        workspace,
        id,
        home,
    }
}

async fn world() -> World {
    world_with(|workspace| workspace).await
}

impl World {
    fn gate(&self) -> Option<Gate> {
        Gate::find(&Home::isolated_in(self.home.path()))
    }

    fn runs_in(&self, folder: &Path, line: &str) -> Told {
        let held = Held {
            who: Who {
                agent: Agent::Claude,
                talk: "a".to_owned(),
                helper: None,
            },
            folder: folder.to_string_lossy().into_owned(),
            line: line.to_owned(),
            shell: Shell::Posix,
        };
        let (workspace, key) = (Arc::clone(&self.workspace), self.gate().unwrap().key);
        tokio::spawn(async move { workspace.hold_line(&key, held).await })
    }

    fn runs(&self, line: &str) -> Told {
        self.runs_in(&self.repo.path, line)
    }

    /// The questions, as soon as they are like this. `missing` is said if that never happens.
    async fn until(
        &self,
        missing: &str,
        wanted: impl Fn(&[RequestView]) -> bool,
    ) -> Vec<RequestView> {
        let start = Instant::now();
        loop {
            let now = self.workspace.requests(None).await.requests;
            if wanted(&now) {
                return now;
            }
            assert!(start.elapsed() < PATIENCE, "{missing}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// The only question, as soon as it is shown for this time.
    async fn shown(&self, round: u32) -> RequestView {
        let is_it = |request: &RequestView| request.round >= round && !request.working;
        let only = |now: &[RequestView]| matches!(now, [request] if is_it(request));
        self.until("no question", only).await.remove(0)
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

    /// Shows the question about a line, and says no.
    async fn question(&self, line: &str) -> RequestView {
        let told = self.runs(line);
        let request = self.shown(1).await;
        assert_eq!(self.decide(&request, Decided::No, ""), "ok");
        assert!(matches!(verdict(told).await, Verdict::No { .. }), "{line}");
        request
    }

    fn ended(&self) -> Option<Ending> {
        self.workspace.visits().visits[0].ended
    }

    fn commits(&self) -> String {
        self.repo.git(&["log", "--format=%s"])
    }
}

async fn ended(told: Told) -> Result<Answer, EngineError> {
    match tokio::time::timeout(PATIENCE, told).await {
        Ok(told) => told.unwrap(),
        Err(_) => panic!("the line still waits"),
    }
}

async fn verdict(told: Told) -> Verdict {
    ended(told).await.unwrap().verdict
}

const COMMIT: &str = "git add -A && git commit -m 'fix: x'";

#[tokio::test]
async fn the_agent_goes_on_only_after_a_yes() {
    let world = world().await;
    let told = world.runs(COMMIT);
    let request = world.shown(1).await;
    assert!(request.held && !request.others && request.unseen.is_empty());
    assert_eq!(request.name.as_deref(), Some("Claude Code"));
    assert_eq!(
        (&request.command[..], &request.project),
        (COMMIT, &world.id)
    );
    assert_eq!(request.operation, Operation::Commit);
    // Both commands together, or else there would be nothing to commit.
    let shown = request.rehearsal.as_ref().unwrap();
    assert_eq!(shown.after.dots[0].subject, "fix: x");
    assert!(shown.fails.is_none() && shown.unknown.is_none());
    assert_eq!(world.ended(), Some(Ending::Waiting));
    assert!(!told.is_finished());
    assert_eq!(world.decide(&request, Decided::Agree, ""), "ok");
    let answer = ended(told).await.unwrap();
    assert_eq!(answer.verdict, Verdict::Go);
    assert_eq!(answer.proof, world.gate().unwrap().answer);
    // The agent runs it, and not this program.
    assert_eq!(world.commits(), "base");
    assert_eq!(world.ended(), Some(Ending::Allowed));
    assert!(world.workspace.requests(None).await.requests.is_empty());
}

#[tokio::test]
async fn a_no_and_silence_stop_the_line() {
    let world = world().await;
    let told = world.runs(COMMIT);
    let request = world.shown(1).await;
    // An agent can always run something in its own terminal.
    assert_eq!(world.decide(&request, Decided::Never, ""), "bad_request");
    assert_eq!(world.decide(&request, Decided::No, "In English"), "ok");
    let Verdict::No { reason } = verdict(told).await else {
        panic!("it runs");
    };
    assert!(reason.contains("They wrote: \"In English\"."), "{reason}");
    assert_eq!(world.ended(), Some(Ending::Refused));

    // The time begins before the preview. If that took longer on a busy computer,
    // nobody would ever see the question.
    let world = world_with(|workspace| workspace.with_hold_limit(10)).await;
    let told = world.runs(COMMIT);
    let request = world.shown(1).await;
    let Verdict::No { reason } = verdict(told).await else {
        panic!("it runs");
    };
    assert!(reason.starts_with("Nobody answered in time."), "{reason}");
    assert_eq!(world.ended(), Some(Ending::Expired));
    assert_eq!(world.decide(&request, Decided::Agree, ""), "request_over");
}

#[tokio::test]
async fn asks_again_if_the_project_has_changed() {
    let world = world().await;
    let told = world.runs(COMMIT);
    let first = world.shown(1).await;
    world.repo.write("more.txt", "x\n");
    assert_eq!(world.decide(&first, Decided::Agree, ""), "ok");
    let second = world.shown(2).await;
    assert!(second.changed && !told.is_finished());
    world.decide(&second, Decided::Agree, "");
    assert_eq!(verdict(told).await, Verdict::Go);
}

#[tokio::test]
async fn says_what_the_preview_leaves_out() {
    let world = world().await;
    world.repo.with_remote();
    let line = "git add -A; git commit -m x && git push origin main && touch done";
    let request = world.question(line).await;
    assert_eq!(request.operation, Operation::Push);
    assert_eq!(request.warnings, [Warning::Published]);
    assert_eq!(request.unseen, ["git push origin main"]);
    assert!(request.others);
    let shown = request.rehearsal.as_ref().unwrap();
    assert_eq!(shown.after.dots[0].subject, "x");

    // Nobody knows what the shell makes of it.
    world.repo.git(&["branch", "old"]);
    let request = world
        .question("for b in old; do git branch -D \"$b\"; done")
        .await;
    let shown = request.rehearsal.as_ref().unwrap();
    assert_eq!(shown.unknown.as_deref(), Some("line"));
    assert!(request.others && request.unseen.is_empty());

    // A name of the user is looked up.
    world.repo.git(&["config", "alias.ci", "commit -a"]);
    let request = world.question("git ci -m short").await;
    assert_eq!(request.operation, Operation::Commit);
    assert_eq!(request.command, "git ci -m short");
    let shown = request.rehearsal.as_ref().unwrap();
    assert_eq!(shown.after.dots[0].subject, "short");
    // The first one fails, so the shell never gets to the second one.
    let request = world
        .question("git merge nowhere && git commit -am y")
        .await;
    assert!(request.rehearsal.as_ref().unwrap().fails.is_some());
    assert_eq!(request.unseen, ["git commit -am y"]);
}

#[tokio::test]
async fn only_what_changes_a_held_project_waits() {
    let world = world().await;
    let other = TestRepo::new();
    let id = world.workspace.add(&other.path).await.unwrap().id;
    let there = other.path.display();
    for line in [
        "git status && git log --oneline | head",
        "npm test",
        &format!("cd '{there}' && {COMMIT}"),
        &format!("git -C '{there}' commit -am x"),
    ] {
        assert_eq!(verdict(world.runs(line)).await, Verdict::Free, "{line}");
    }
    assert!(!world.workspace.is_held(&id) && world.workspace.is_held(&world.id));
    // From somewhere else, into the project.
    let here = world.repo.path.display();
    for line in [
        format!("cd '{here}' && git commit -am x"),
        format!("git -C '{here}' commit -am x"),
    ] {
        let told = world.runs_in(&other.path, &line);
        let request = world.shown(1).await;
        assert_eq!(request.project, world.id);
        world.decide(&request, Decided::No, "");
        assert!(matches!(verdict(told).await, Verdict::No { .. }), "{line}");
    }
    // The user has said it for all folders of the project.
    world
        .repo
        .git(&["worktree", "add", "-q", "-b", "topic", ".trees/topic"]);
    let tree = world.repo.path.join(".trees/topic");
    std::fs::write(tree.join("file.txt"), "in the tree\n").unwrap();
    let told = world.runs_in(&tree, "git commit -am 'feat: tree'");
    let request = world.shown(1).await;
    assert_eq!(request.tree.as_deref(), Some("topic"));
    world.decide(&request, Decided::Agree, "");
    assert_eq!(verdict(told).await, Verdict::Go);
}

#[tokio::test]
async fn finds_secrets_and_saves_what_would_be_gone() {
    let world = world().await;
    let token = format!("ghp_{}", "a1B2c3D4e5F6".repeat(3));
    let text = format!("token = \"{token}\"\n");
    world.repo.write("config.py", &text);
    // It is not staged yet when the user is asked.
    let request = world.question(COMMIT).await;
    let shown = request.rehearsal.as_ref().unwrap();
    assert_eq!(shown.secrets.as_ref().unwrap().places[0].path, "config.py");
    assert!(!serde_json::to_string(&request).unwrap().contains(&token));

    let git = world.repo.engine();
    let before = git.backups().await.unwrap().len();
    let told = world.runs("git reset --hard");
    world.decide(&world.shown(1).await, Decided::Agree, "");
    assert_eq!(verdict(told).await, Verdict::Go);
    assert!(git.backups().await.unwrap().len() > before);

    // No backup has what Git ignores.
    world.repo.write(".gitignore", ".env\n");
    world.repo.write(".env", "KEY=mine\n");
    let Verdict::No { reason } = verdict(world.runs("git clean -fdx")).await else {
        panic!("it runs");
    };
    assert!(reason.starts_with("Nothing was done. "), "{reason}");
    assert!(reason.contains(".env"), "{reason}");
    assert_eq!(world.ended(), Some(Ending::NotPossible));
}

#[tokio::test]
async fn the_gate_is_open_only_while_somebody_can_be_asked() {
    let world = world().await;
    let gate = world.gate().unwrap();
    assert_eq!(gate.port, 7);
    let held = Held {
        who: Who {
            agent: Agent::Codex,
            talk: "a".to_owned(),
            helper: None,
        },
        folder: world.repo.path.to_string_lossy().into_owned(),
        line: COMMIT.to_owned(),
        shell: Shell::Posix,
    };
    let refused = async |key: &str| {
        let answer = world.workspace.hold_line(key, held.clone()).await;
        answer.err().map(|error| error.code)
    };
    assert_eq!(refused("").await, Some("signed_out"));
    assert_eq!(refused(&gate.answer).await, Some("signed_out"));
    world.workspace.hold(&world.id, false).unwrap();
    assert!(world.gate().is_none());
    assert_eq!(refused(&gate.key).await, Some("signed_out"));

    // The user has agreed for this one, not for whatever comes next.
    world.workspace.hold(&world.id, true).unwrap();
    assert_ne!(world.gate().unwrap().key, gate.key);
    world.workspace.remove(&world.id).unwrap();
    assert!(world.gate().is_none() && !world.workspace.is_held(&world.id));

    let id = world.workspace.add(&world.repo.path).await.unwrap().id;
    world.workspace.hold(&id, true).unwrap();
    world.workspace.close_gate();
    assert!(world.gate().is_none() && world.workspace.is_held(&id));
}

#[tokio::test]
async fn the_end_of_the_program_is_no_answer() {
    let world = world().await;
    let told = world.runs(COMMIT);
    let request = world.shown(1).await;
    assert!(world.workspace.holds_a_line());
    // This is about what the program does for agents.
    let pause = VisitsChange {
        paused: Some(true),
        shown: None,
    };
    world.workspace.change_visits(pause).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!told.is_finished());
    // The hook lets the line run then, and says so the next time.
    world.workspace.close_requests();
    let error = ended(told).await.err().unwrap();
    assert_ne!(error.code, "signed_out");
    assert_eq!(world.ended(), Some(Ending::Missed));
    assert_eq!(world.decide(&request, Decided::Agree, ""), "request_over");
    assert!(!world.workspace.holds_a_line());
}

#[tokio::test]
async fn several_helpers_wait_at_the_same_time() {
    let world = world().await;
    let waiting: Vec<Told> = (0..7).map(|_| world.runs(COMMIT)).collect();
    for left in (0..7).rev() {
        let is_shown = |request: &RequestView| request.round > 0;
        let missing = format!("the question before the last {left} never comes");
        let now = world.until(&missing, |now| now.iter().any(is_shown)).await;
        let request = now.into_iter().find(is_shown).unwrap();
        assert_eq!(world.decide(&request, Decided::Agree, ""), "ok", "{left}");
        let is_gone = |now: &[RequestView]| now.iter().all(|other| other.id != request.id);
        let missing = format!("the question before the last {left} never goes");
        world.until(&missing, is_gone).await;
    }
    for told in waiting {
        assert_eq!(verdict(told).await, Verdict::Go);
    }
}
