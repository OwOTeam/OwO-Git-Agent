//! Changes in the meantime, secrets, several agents, and no window.

use std::sync::Arc;
use std::time::{Duration, Instant};

use owo_git_domain::git_command::Operation;
use owo_git_domain::requests::Warning;
use owo_git_domain::visits::Visitor;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Caller, Decided, Workspace};
use serde_json::json;

use super::common::TestRepo;
use super::{COMMIT, World, world};

/// Much longer than anything here takes, also on a busy computer. Without it, a
/// mistake would let a test wait forever.
const PATIENCE: Duration = Duration::from_secs(60);

#[tokio::test]
async fn asks_again_if_it_would_do_something_else() {
    let world = world().await;
    let told = world.asks("claude-code", COMMIT);
    let first = world.shown(1).await;
    world.repo.write("more.txt", "x\n");
    world.repo.git(&["add", "more.txt"]);
    assert_eq!(world.decide(&first, Decided::Agree, ""), "ok");
    let second = world.shown(2).await;
    assert!(second.changed);
    assert_eq!(world.commits(), "base");
    // A click that was meant for the first one.
    assert_eq!(
        world.decide(&first, Decided::Agree, ""),
        "git_outdated_view"
    );
    // The same names, but not the same content.
    world.repo.write("more.txt", "y\n");
    world.repo.git(&["add", "more.txt"]);
    world.decide(&second, Decided::Agree, "");
    let third = world.shown(3).await;
    // This has nothing to do with it.
    world.repo.write("unrelated.txt", "x\n");
    world.decide(&third, Decided::Agree, "");
    assert!(told.await.unwrap().unwrap().starts_with("Done."));
    assert_eq!(world.commits(), "fix: x\nbase");
    assert_eq!(world.repo.git(&["show", "HEAD:more.txt"]), "y");
}

#[tokio::test]
async fn warns_about_secrets_and_what_leaves_the_computer() {
    let world = world().await;
    let remote = world.repo.with_remote();
    let token = format!("ghp_{}", "a1B2c3D4e5F6".repeat(3));
    world
        .repo
        .write("config.py", &format!("token = \"{token}\"\n"));
    world.repo.git(&["add", "config.py"]);
    let told = world.asks("claude-code", COMMIT);
    let request = world.shown(1).await;
    let secrets = request
        .rehearsal
        .as_ref()
        .unwrap()
        .secrets
        .as_ref()
        .unwrap();
    assert_eq!(secrets.places[0].path, "config.py");
    assert!(!serde_json::to_string(&request).unwrap().contains(&token));
    world.decide(&request, Decided::No, "");
    told.await.unwrap().unwrap();

    world.repo.git(&["reset", "-q", "--hard"]);
    world.repo.write("file.txt", "new\n");
    world.repo.commit("feat: new");
    let told = world.asks("claude-code", &["push", "origin", "main"]);
    let request = world.shown(1).await;
    assert_eq!(request.warnings, [Warning::Published]);
    world.decide(&request, Decided::Agree, "");
    assert!(told.await.unwrap().unwrap().starts_with("Done."));
    let pushed = TestRepo::git(
        &world.repo,
        &[
            "--git-dir",
            remote.to_str().unwrap(),
            "log",
            "-1",
            "--format=%s",
            "main",
        ],
    );
    assert_eq!(pushed, "feat: new");
}

#[tokio::test]
async fn one_question_of_an_agent_at_a_time_and_five_together() {
    let world = world().await;
    let folder = || world.repo.path.clone();
    let mut waiting = vec![world.asks_in(folder(), "1", "claude-code", COMMIT)];
    world.shown(1).await;
    let more = world.asks_in(folder(), "1", "claude-code", COMMIT);
    assert_eq!(more.await.unwrap().unwrap_err().code, "too_many_requests");
    for connection in ["2", "3", "4", "5"] {
        waiting.push(world.asks_in(folder(), connection, "claude-code", COMMIT));
    }
    let mut known = 0;
    loop {
        // Comes back as soon as there is something new, not after half a minute.
        let now = tokio::time::timeout(
            Duration::from_secs(20),
            world.workspace.requests(Some(known)),
        );
        let now = now.await.unwrap();
        known = now.version;
        if now.requests.len() == 5 {
            break;
        }
    }
    let more = world.asks_in(folder(), "6", "claude-code", COMMIT);
    assert_eq!(more.await.unwrap().unwrap_err().code, "too_many_requests");
    // The end of the service is the end of all questions.
    world.workspace.close_requests();
    for told in waiting {
        assert_eq!(told.await.unwrap().unwrap_err().code, "cancelled");
    }
}

#[tokio::test]
async fn works_in_the_work_tree_of_the_agent() {
    let world = world().await;
    world
        .repo
        .git(&["worktree", "add", "-q", "-b", "topic", ".trees/topic"]);
    let tree = world.repo.path.join(".trees/topic");
    std::fs::write(tree.join("file.txt"), "in the tree\n").unwrap();
    let args = &["commit", "-a", "-m", "feat: tree"];
    let told = world.asks_in(tree, "1", "claude-code", args);
    let request = world.shown(1).await;
    assert_eq!(request.branch.as_deref(), Some("topic"));
    assert_eq!(request.tree.as_deref(), Some("topic"));
    world.decide(&request, Decided::Agree, "");
    assert!(told.await.unwrap().unwrap().starts_with("Done."));
    assert_eq!(
        world.repo.git(&["log", "-1", "--format=%s", "topic"]),
        "feat: tree"
    );
    assert_eq!(world.commits(), "base");
}

#[tokio::test]
async fn without_a_window_the_system_tells_the_user() {
    let world = world().await;
    let (script, said) = (
        world.home.path().join("speak"),
        world.home.path().join("said"),
    );
    std::fs::write(
        &script,
        format!("#!/bin/sh\necho \"$1|$2\" >> '{}'\n", said.display()),
    )
    .unwrap();
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(&script, mode).unwrap();
    let workspace = Workspace::open(Home::isolated_in(world.home.path())).unwrap();
    let world = World {
        workspace: Arc::new(workspace.with_speaker(&script)),
        ..world
    };
    let told = world.asks("codex-mcp-client", COMMIT);
    for _ in 0..500 {
        if said.exists() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let words = std::fs::read_to_string(&said).unwrap();
    assert!(
        words.contains("Codex") && words.contains("git commit · repo"),
        "{words}"
    );
    // What it is about does not belong on a locked screen.
    assert!(!words.contains("fix: x"), "{words}");
    world.decide(&world.shown(1).await, Decided::No, "");
    told.await.unwrap().unwrap();
    // Now there is a window.
    let told = world.asks("codex-mcp-client", COMMIT);
    world.decide(&world.shown(1).await, Decided::No, "");
    told.await.unwrap().unwrap();
    assert_eq!(
        std::fs::read_to_string(&said)
            .unwrap()
            .matches("Codex")
            .count(),
        1
    );
}

/// Agrees to a request after something has happened, and says whether it is
/// another question by then.
async fn is_asked_again(world: &World, args: &[&str], change: impl Fn(&TestRepo)) -> bool {
    let told = world.asks("claude-code", args);
    let first = world.shown(1).await;
    change(&world.repo);
    assert_eq!(world.decide(&first, Decided::Agree, ""), "ok");
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < PATIENCE, "{args:?}");
        if told.is_finished() {
            assert!(
                told.await.unwrap().unwrap().starts_with("Done."),
                "{args:?}"
            );
            return false;
        }
        let now = world.workspace.requests(None).await.requests;
        if let Some(request) = now.first().filter(|request| request.round == 2) {
            assert!(request.changed);
            assert_eq!(world.decide(request, Decided::No, ""), "ok");
            told.await.unwrap().unwrap();
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn what_a_name_stands_for_counts_and_not_the_name() {
    let world = world().await;
    let repo = &world.repo;
    repo.git(&["reset", "-q", "--hard"]);
    repo.git(&["branch", "topic"]);
    let more = |repo: &TestRepo| {
        repo.git(&["switch", "-q", "topic"]);
        repo.git(&["commit", "-q", "--allow-empty", "-m", "more"]);
        repo.git(&["switch", "-q", "main"]);
    };
    more(repo);
    assert!(is_asked_again(&world, &["merge", "topic"], more).await);
    assert!(
        !is_asked_again(&world, &["merge", "topic"], |repo| repo
            .write("new.txt", "x\n"))
        .await
    );

    let stash = |repo: &TestRepo| {
        repo.write(
            "file.txt",
            &format!("{}\n", repo.git(&["stash", "list"]).len()),
        );
        repo.git(&["stash", "push", "-q"]);
    };
    stash(repo);
    stash(repo);
    let kept = repo.git(&["rev-parse", "stash@{0}"]);
    assert!(is_asked_again(&world, &["stash", "drop", "stash@{0}"], stash).await);
    assert_eq!(repo.git(&["rev-parse", "stash@{1}"]), kept);
}

#[tokio::test]
async fn a_push_without_a_preview_is_still_searched_for_secrets() {
    let world = world().await;
    world.repo.git(&["reset", "-q", "--hard"]);
    let remote = world.repo.with_remote();
    let mut settings = world.workspace.settings();
    settings.rehearse.on = false;
    world.workspace.save_settings(settings).unwrap();
    world.repo.write("a.txt", "a\n");
    world.repo.commit("harmless");
    let told = world.asks("claude-code", &["push", "origin", "main"]);
    let first = world.shown(1).await;
    assert!(first.rehearsal.is_none());
    let token = format!("ghp_{}", "a1B2c3D4e5F6".repeat(3));
    world
        .repo
        .write("config.py", &format!("token = \"{token}\"\n"));
    world.repo.commit("more");
    world.decide(&first, Decided::Agree, "");
    let second = world.shown(2).await;
    let secrets = second.rehearsal.as_ref().unwrap().secrets.as_ref().unwrap();
    assert_eq!(secrets.places[0].path, "config.py");
    world.decide(&second, Decided::No, "");
    told.await.unwrap().unwrap();
    let log = world.repo.git(&[
        "--git-dir",
        remote.to_str().unwrap(),
        "log",
        "--format=%s",
        "main",
    ]);
    assert_eq!(log, "base");
}

#[tokio::test]
async fn two_windows_and_two_requests_of_the_same_agent() {
    let world = world().await;
    let told = world.asks("claude-code", COMMIT);
    let request = world.shown(1).await;
    // Both windows show it. Only the first click counts, and the other hears why.
    assert_eq!(world.decide(&request, Decided::Agree, ""), "ok");
    for late in [Decided::Agree, Decided::No, Decided::Never] {
        assert_eq!(world.decide(&request, late, ""), "request_agreed");
    }
    assert!(told.await.unwrap().unwrap().starts_with("Done."));
    assert_eq!(world.decide(&request, Decided::Agree, ""), "request_agreed");
    assert!(world.workspace.visits().stopped.is_empty());

    let folder = || world.repo.path.clone();
    let args = &["branch", "one"][..];
    let first = world.asks_in(folder(), "1", "claude-code", args);
    world.shown(1).await;
    let second = world.asks_in(folder(), "2", "claude-code", args);
    let other = world.asks_in(folder(), "3", "codex-mcp-client", args);
    let mut waiting = Vec::new();
    let start = Instant::now();
    while waiting.len() < 3 {
        assert!(start.elapsed() < PATIENCE, "{} are shown", waiting.len());
        tokio::time::sleep(Duration::from_millis(20)).await;
        waiting = world.workspace.requests(None).await.requests;
    }
    world.decide(&waiting[0], Decided::Never, "Enough");
    for told in [first, second] {
        assert!(
            told.await
                .unwrap()
                .unwrap()
                .contains("do not want to be asked again")
        );
    }
    let left = world.shown(1).await;
    assert_eq!(left.name.as_deref(), Some("Codex"));
    world.decide(&left, Decided::No, "");
    other.await.unwrap().unwrap();
}

#[tokio::test]
async fn runs_where_the_agent_is_and_nowhere_else() {
    let world = world().await;
    std::fs::create_dir(world.repo.path.join("web")).unwrap();
    world.repo.write("web/a.txt", "a\n");
    world.repo.commit("web");
    world.repo.write("web/a.txt", "changed\n");
    world.repo.write("file.txt", "changed\n");
    // It was started in `web`, so `.` is not the whole project.
    let web = world.repo.path.join("web");
    let told = world.asks_in(web.clone(), "1", "claude-code", &["checkout", "--", "."]);
    let request = world.shown(1).await;
    assert_eq!(request.folder.as_deref(), Some("web"));
    assert_eq!(request.warnings, [Warning::Discards]);
    let files = &request.rehearsal.as_ref().unwrap().files;
    assert_eq!(files.len(), 1, "{files:?}");
    world.decide(&request, Decided::Agree, "");
    told.await.unwrap().unwrap();
    assert_eq!(world.repo.read("web/a.txt"), "a\n");
    assert_eq!(world.repo.read("file.txt"), "changed\n");

    let caller = Caller::Outside(Visitor::new("1", "claude-code", ""));
    let ask = async |inside: &str| {
        let input = json!({ "folder": web, "inside": inside, "args": ["checkout", "file.txt"] });
        world
            .workspace
            .use_tool(&caller, "request_git", &input)
            .await
    };
    for inside in ["..", "../..", "/", ".git", "web/../.git/hooks", "missing"] {
        assert_eq!(
            ask(inside).await.unwrap_err().code,
            "bad_request",
            "{inside}"
        );
    }
    let (told, ()) = tokio::join!(ask("."), async {
        let request = world.shown(1).await;
        // One name without `--`, but it is a file and not a branch.
        assert_eq!(
            (request.folder.as_deref(), request.operation),
            (None, Operation::Restore)
        );
        assert_eq!(request.warnings, [Warning::Discards]);
        world.decide(&request, Decided::Agree, "");
    });
    assert!(told.unwrap().starts_with("Done."));
    assert_ne!(world.repo.read("file.txt"), "changed\n");
}

#[tokio::test]
async fn nothing_leads_into_the_folder_of_git_and_nothing_is_hidden() {
    let world = world().await;
    std::os::unix::fs::symlink(".git", world.repo.path.join("link")).unwrap();
    for target in [".git/x", ".GIT/x", "link/x"] {
        let told = world.asks("claude-code", &["mv", "file.txt", target]).await;
        let told = told.unwrap().unwrap();
        assert!(
            told.starts_with("Nothing was done.") && told.contains(".git"),
            "{told}"
        );
    }
    let told = world.asks("claude-code", &["commit", "-m", "a\u{202e}b"]);
    let request = world.shown(1).await;
    assert_eq!(request.command, "git commit -m 'a⟨U+202E⟩b'");
    let after = &request.rehearsal.as_ref().unwrap().after;
    assert_eq!(after.dots[0].subject, "a⟨U+202E⟩b");
    world.decide(&request, Decided::No, "");
    told.await.unwrap().unwrap();
}
