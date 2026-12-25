//! What agents can look up in the history and on the disk.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;

use common::TestRepo;
use owo_git_domain::model::AiPolicy;
use owo_git_domain::visits::Visitor;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Caller, Workspace};
use serde_json::{Value, json};

struct World {
    repo: TestRepo,
    workspace: Arc<Workspace>,
    _home: tempfile::TempDir,
}

async fn world(repo: TestRepo, policy: AiPolicy) -> World {
    let home = tempfile::tempdir().unwrap();
    let workspace = Arc::new(Workspace::open(Home::isolated_in(home.path())).unwrap());
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.ai_policy = policy;
    workspace.update(entry).unwrap();
    World {
        repo,
        workspace,
        _home: home,
    }
}

impl World {
    async fn asks(&self, tool: &str, mut input: Value) -> Result<String, &'static str> {
        if input["folder"].is_null() {
            input["folder"] = json!(self.repo.path);
        }
        let caller = Caller::Outside(Visitor::new("one", "claude-code", ""));
        let answer = self.workspace.use_tool(&caller, tool, &input).await;
        answer.map_err(|error| error.code)
    }

    async fn told(&self, tool: &str, input: Value) -> String {
        self.asks(tool, input).await.unwrap()
    }
}

/// A commit by somebody on a day.
fn commit(repo: &TestRepo, name: &str, day: &str, message: &str) {
    repo.git(&["add", "--all"]);
    let address = format!("{}@example.com", name.to_lowercase());
    let date = format!("{day}T12:00:00Z");
    let mut git = std::process::Command::new("git");
    git.args(["commit", "-q", "-m", message]);
    for who in ["AUTHOR", "COMMITTER"] {
        git.env(format!("GIT_{who}_NAME"), name);
        git.env(format!("GIT_{who}_EMAIL"), &address);
        git.env(format!("GIT_{who}_DATE"), &date);
    }
    assert!(git.current_dir(&repo.path).status().unwrap().success());
}

fn story() -> TestRepo {
    let repo = TestRepo::new();
    repo.write("price.txt", "one\ntwo\nthree\n");
    commit(&repo, "Ann", "2026-03-01", "feat: add prices");
    repo.write("price.txt", "one\n2\nthree\n");
    let why =
        "fix: round prices\n\nThe bank refuses fractions.\n\nSigned-off-by: Bob <bob@example.com>";
    commit(&repo, "Bob", "2026-03-05", why);
    repo.write("other.txt", "x\n");
    commit(&repo, "Ann", "2026-03-09", "docs: explain");
    repo
}

#[tokio::test]
async fn finds_who_changed_something_last_and_why() {
    let world = world(story(), AiPolicy::Allow).await;
    let lines = world
        .told(
            "line_history",
            json!({ "path": "price.txt", "first": 1, "last": 2 }),
        )
        .await;
    assert!(lines.starts_with("Lines 1 to 2 of 3:\n["), "{lines}");
    let changed = lines.lines().position(|line| line == "2\t2").unwrap();
    let from = lines.lines().nth(changed - 1).unwrap();
    assert!(
        from.ends_with("fix: round prices (Bob, 2026-03-05T12:00:00Z)]"),
        "{from}"
    );

    let id = from.trim_start_matches('[').split(' ').next().unwrap();
    let whole = world.told("show_commit", json!({ "commit": id })).await;
    assert!(whole.contains("The bank refuses fractions."), "{whole}");
    assert!(whole.contains("Signed-off-by: Bob") && whole.contains("+2"));

    // A name is enough. Nobody needs the address.
    let all = world.told("commits", json!({})).await;
    for told in [&lines, &whole, &all] {
        assert!(!told.contains("example.com"), "{told}");
    }
    assert!(
        world
            .told("line_history", json!({ "path": "price.txt", "first": 9 }))
            .await
            .contains("only 3 lines")
    );
}

#[tokio::test]
async fn finds_commits_by_message_author_day_and_file() {
    let world = world(story(), AiPolicy::Allow).await;
    let found = async |input: Value| {
        let text = world.told("commits", input).await;
        text.split_once(" commits:")
            .unwrap()
            .0
            .parse::<u32>()
            .unwrap()
    };
    let before = found(json!({})).await;
    assert_eq!(found(json!({ "words": "PRICES" })).await, 2);
    assert_eq!(
        found(json!({ "words": "prices", "author": "ann" })).await,
        1
    );
    assert_eq!(found(json!({ "path": "price.txt" })).await, 2);
    // The address does not count as a name, and no letter has a special meaning.
    assert_eq!(found(json!({ "author": "example.com" })).await, 0);
    assert_eq!(found(json!({ "words": "round.*prices" })).await, 0);
    assert_eq!(found(json!({ "words": "Fix: ROUND" })).await, 1);
    // The whole first and last day count.
    let days = json!({ "since": "2026-03-05", "until": "2026-03-09" });
    assert_eq!(found(days).await, 2);
    assert_eq!(
        found(json!({ "until": "2026-03-04", "author": "Ann" })).await,
        1
    );
    assert_eq!(found(json!({ "author": "--output=evil" })).await, 0);
    assert_eq!(found(json!({ "all_branches": true })).await, before);
    for day in ["yesterday", "2026-13-01", "--all"] {
        assert_eq!(
            world.asks("commits", json!({ "since": day })).await,
            Err("bad_request")
        );
    }
    assert!(!world.repo.path.join("evil").exists());
}

#[tokio::test]
async fn a_long_list_says_how_much_is_missing() {
    let repo = TestRepo::new();
    for number in 0..60 {
        repo.git(&[
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            &format!("step {number}"),
        ]);
    }
    repo.write("long.txt", &"word\n".repeat(3000));
    repo.commit("long");
    let world = world(repo, AiPolicy::Allow).await;
    let first = world.told("commits", json!({ "words": "step" })).await;
    assert!(first.starts_with("60 commits:") && first.contains("step 59"));
    assert!(first.ends_with("[10 more. Go on with skip 50.]"), "{first}");
    let rest = world
        .told("commits", json!({ "words": "step", "skip": 50 }))
        .await;
    assert!(
        rest.contains("step 0") && !rest.contains("more. Go on"),
        "{rest}"
    );
    let lines = world
        .told("line_history", json!({ "path": "long.txt" }))
        .await;
    assert!(lines.starts_with("Lines 1 to 1000 of 3000:"));
    let change = world.told("show_commit", json!({ "commit": "HEAD" })).await;
    assert!(change.chars().count() < 41_000);
}

#[tokio::test]
async fn keeps_secrets_and_what_is_outside() {
    let repo = TestRepo::new();
    repo.write(".env", "PASSWORD=hunter2\n");
    let token = format!("ghp_{}", "a1B2c3D4e5F6".repeat(3));
    repo.write("config.py", &format!("token = \"{token}\"\n"));
    repo.commit("settings");
    let world = world(repo, AiPolicy::Allow).await;
    let change = world.told("show_commit", json!({ "commit": "HEAD" })).await;
    assert!(change.contains("not_shown") && !change.contains("hunter2"));
    let lines = world
        .told("line_history", json!({ "path": "config.py" }))
        .await;
    assert!(
        !change.contains(&token) && !lines.contains(&token),
        "{lines}"
    );
    let refused = [
        (
            "line_history",
            json!({ "path": ".env" }),
            "ai_sensitive_file",
        ),
        ("line_history", json!({ "path": "../x" }), "bad_path"),
        ("disk_usage", json!({ "path": "../.." }), "file_missing"),
        (
            "show_commit",
            json!({ "commit": "--output=evil" }),
            "git_unknown_revision",
        ),
    ];
    for (tool, input, code) in refused {
        assert_eq!(world.asks(tool, input).await, Err(code), "{tool}");
    }
}

#[tokio::test]
async fn says_what_takes_up_the_disk_and_what_can_go() {
    let repo = TestRepo::new();
    repo.write(".gitignore", "node_modules/\ntarget/\nprivate/\n");
    repo.commit("rules");
    let noise: String = (0..400_000_u32)
        .map(|at| char::from(b'a' + (at.wrapping_mul(2_654_435_761) >> 27) as u8 % 26))
        .collect();
    repo.write("target/debug/app", &noise);
    repo.write("web/node_modules/x/index.js", &noise[..200_000]);
    repo.write("private/diary.txt", &noise[..50_000]);
    let world = world(repo, AiPolicy::Allow).await;
    let whole = world.told("disk_usage", json!({})).await;
    let made = whole.split("built or downloaded again:").nth(1).unwrap();
    let made = made.split("Largest in it").next().unwrap();
    assert!(
        made.contains(": target/") && made.contains(": web/node_modules/"),
        "{whole}"
    );
    // Ignored, but nobody could bring it back.
    assert!(!made.contains("private"), "{whole}");
    assert!(whole.contains(": private/, ignored by Git"), "{whole}");
    let inside = world.told("disk_usage", json!({ "path": "web/" })).await;
    assert!(
        inside.starts_with("web: ") && inside.contains(": node_modules/, ignored by Git"),
        "{inside}"
    );
}

#[tokio::test]
async fn an_agent_in_a_work_tree_sees_its_own_branch() {
    let repo = story();
    repo.write(".gitignore", ".trees/\n");
    repo.commit("rules");
    repo.git(&["worktree", "add", "-q", "-b", "topic", ".trees/topic"]);
    std::fs::write(repo.path.join(".trees/topic/price.txt"), "new\ntwo\n").unwrap();
    let world = world(repo, AiPolicy::Allow).await;
    let tree = world.repo.path.join(".trees/topic");
    for folder in [tree.clone(), tree.join("src")] {
        let status = world
            .told("project_status", json!({ "folder": folder }))
            .await;
        assert!(
            status.contains("\"topic\"") && status.contains("price.txt"),
            "{status}"
        );
        let lines = world
            .told(
                "line_history",
                json!({ "folder": folder, "path": "price.txt" }),
            )
            .await;
        assert!(lines.contains("[not committed yet]\n1\tnew"), "{lines}");
    }
    let main = world.told("project_status", json!({})).await;
    assert!(!main.contains("price.txt"), "{main}");
}

#[tokio::test]
async fn a_project_without_cloud_models_tells_nothing() {
    let world = world(story(), AiPolicy::LocalOnly).await;
    for tool in ["commits", "show_commit", "line_history", "disk_usage"] {
        assert_eq!(
            world.asks(tool, json!({ "path": "price.txt" })).await,
            Err("ai_local_only")
        );
    }
}
