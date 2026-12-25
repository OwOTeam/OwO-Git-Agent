//! Changes in the meantime, secrets, several agents, and no window.

use std::sync::Arc;
use std::time::Duration;

use owo_git_domain::requests::Warning;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Decided, Workspace};

use super::common::TestRepo;
use super::{COMMIT, World, world};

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
