//! Tags here compared with those on the server, and bringing them over.
#![allow(clippy::unwrap_used)]

mod common;

use std::time::Duration;

use common::TestRepo;
use owo_git_domain::remote_tag::is_tag_name;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{ServerTags, Workspace};
use serde_json::json;

struct World {
    repo: TestRepo,
    workspace: Workspace,
    id: String,
    home: tempfile::TempDir,
}

impl World {
    async fn of(repo: TestRepo) -> Self {
        repo.git(&["config", "tag.gpgSign", "false"]);
        let home = tempfile::tempdir().unwrap();
        let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
        let id = workspace.add(&repo.path).await.unwrap().id;
        World {
            repo,
            workspace,
            id,
            home,
        }
    }

    async fn ask(&self) -> ServerTags {
        self.workspace.server_tags(&self.id, None).await.unwrap()
    }

    async fn fetch(&self, name: &str) -> owo_git_engine::Result<()> {
        let names = [name.to_owned()];
        self.workspace
            .fetch_tags(&self.id, &names, None, None)
            .await
    }
}

fn names(found: &ServerTags) -> Vec<&str> {
    found.tags.iter().map(|it| it.tag.name.as_str()).collect()
}

#[tokio::test]
async fn without_a_remote_nobody_is_asked() {
    let world = World::of(TestRepo::new()).await;
    world.repo.git(&["tag", "v1"]);
    assert_eq!(world.ask().await, ServerTags::default());
    assert_eq!(world.fetch("v1").await.unwrap_err().code, "git_no_remote");
}

#[tokio::test]
async fn says_which_commit_a_tag_on_the_server_marks() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    let world = World::of(repo).await;
    let repo = &world.repo;
    let head = repo.head();
    repo.git(&["tag", "light"]);
    repo.git(&["tag", "-m", "First", "release/v1"]);
    repo.git(&["push", "-q", "origin", "light", "release/v1"]);
    // Somebody else publishes a commit that is not here, and marks it.
    repo.colleague_pushes(&remote, "b.txt", "b\n", "feat: theirs");
    let there = remote.to_str().unwrap();
    // The computer that runs this may sign every tag.
    let plain = ["-c", "tag.gpgSign=false", "--git-dir", there];
    repo.git(&[&plain[..], &["tag", "v2", "main"]].concat());

    let found = world.ask().await;
    assert_eq!(found.remote.as_deref(), Some("origin"));
    assert!(found.checked_at.is_some() && found.problem.is_none());
    assert_eq!(names(&found), ["light", "release/v1", "v2"]);
    let [light, first, second] = &found.tags[..] else {
        panic!("{found:?}");
    };
    assert_eq!((&light.tag.id, &light.tag.commit), (&head, &head));
    // Its own object, which stands in front of the commit.
    assert_eq!(first.tag.id, repo.git(&["rev-parse", "release/v1"]));
    assert_eq!(first.tag.commit, head);
    assert_eq!(first.subject.as_deref(), Some("base"));
    assert_eq!(second.subject, None);

    repo.git(&["fetch", "-q", "origin", "refs/tags/light"]);
    let note = repo.read(".git/FETCH_HEAD");
    world.fetch("v2").await.unwrap();
    assert_eq!(
        world.ask().await.tags[2].subject.as_deref(),
        Some("feat: theirs")
    );
    // Neither the branch nor the note of the last fetch moved.
    assert_eq!(repo.read(".git/FETCH_HEAD"), note);
    assert_eq!(repo.head(), head);
    assert!(
        !repo
            .git(&["log", "--format=%s", "origin/main"])
            .contains("theirs")
    );
}

#[tokio::test]
async fn a_tag_that_is_here_is_never_replaced() {
    let repo = TestRepo::new();
    repo.with_remote();
    let world = World::of(repo).await;
    let repo = &world.repo;
    repo.git(&["tag", "-m", "First", "v1"]);
    repo.git(&["push", "-q", "origin", "v1"]);
    let published = repo.git(&["rev-parse", "v1"]);
    repo.git(&["tag", "-d", "v1"]);
    repo.write("a.txt", "again\n");
    repo.commit("feat: again");
    repo.git(&["tag", "v1"]);
    let own = repo.git(&["rev-parse", "v1"]);

    assert!(world.fetch("v1").await.is_err());
    assert_eq!(repo.git(&["rev-parse", "v1"]), own);
    // The way out that the interface describes.
    repo.git(&["tag", "-d", "v1"]);
    world.fetch("v1").await.unwrap();
    assert_eq!(repo.git(&["rev-parse", "v1"]), published);
    for bad in ["--upload-pack=x", "a..b", "v1:refs/heads/main"] {
        assert_eq!(
            world.fetch(bad).await.unwrap_err().code,
            "git_bad_name",
            "{bad}"
        );
    }
    let none = world.workspace.fetch_tags(&world.id, &[], None, None).await;
    assert_eq!(none.unwrap_err().code, "bad_request");
}

#[tokio::test]
async fn without_an_answer_the_last_one_is_shown_with_its_time() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    let away = remote.with_extension("away");
    let world = World::of(repo).await;
    let repo = &world.repo;
    repo.git(&["tag", "v1"]);
    repo.git(&["push", "-q", "origin", "v1"]);

    std::fs::rename(&remote, &away).unwrap();
    let never = world.ask().await;
    assert_eq!(never.remote.as_deref(), Some("origin"));
    assert!(never.tags.is_empty() && never.checked_at.is_none());
    assert!(never.problem.is_some());

    std::fs::rename(&away, &remote).unwrap();
    let answer = world.ask().await;
    std::fs::rename(&remote, &away).unwrap();
    let last = world.ask().await;
    assert_eq!(
        (&last.tags, &last.checked_at),
        (&answer.tags, &answer.checked_at)
    );
    assert_eq!(names(&last), ["v1"]);
    assert!(last.problem.is_some());

    // Another server never gave this answer.
    repo.git(&["remote", "set-url", "origin", "/nowhere/at/all.git"]);
    let other = world.ask().await;
    assert!(other.tags.is_empty() && other.checked_at.is_none());

    // A damaged file is no answer either, and stops nothing.
    let file = world
        .home
        .path()
        .join("tags")
        .join(format!("{}.json", world.id));
    let kept = std::fs::read_to_string(&file).unwrap();
    assert!(kept.contains("v1"));
    std::fs::write(&file, "{").unwrap();
    assert!(world.ask().await.checked_at.is_none());
}

/// None of them is called `origin`, so nobody can guess which one is meant.
#[tokio::test]
async fn one_of_several_remotes_can_be_chosen() {
    let repo = TestRepo::new();
    let mine = repo.with_remote();
    repo.git(&["config", "tag.gpgSign", "false"]);
    repo.git(&["tag", "v1"]);
    let theirs = repo.path.with_file_name("theirs.git");
    let (from, to) = (mine.to_str().unwrap(), theirs.to_str().unwrap());
    repo.git(&["clone", "-q", "--bare", from, to]);
    repo.git(&["-c", "tag.gpgSign=false", "--git-dir", to, "tag", "v9"]);
    repo.git(&["remote", "rename", "origin", "mine"]);
    repo.git(&["remote", "add", "theirs", to]);
    let world = World::of(repo).await;
    assert_eq!(world.ask().await, ServerTags::default());

    let look = async |remote| world.workspace.server_tags(&world.id, Some(remote)).await;
    let found = look("theirs").await.unwrap();
    assert_eq!(found.remote.as_deref(), Some("theirs"));
    assert_eq!(names(&found), ["v9"]);
    assert!(look("mine").await.unwrap().tags.is_empty());
    assert_eq!(look("nobody").await.unwrap_err().code, "git_no_remote");

    let id = &world.id;
    let [own, other] = ["v1", "v9"].map(|name| [name.to_owned()]);
    let fetched = world.workspace.fetch_tags(id, &other, Some("theirs"), None);
    fetched.await.unwrap();
    let pushed = world
        .workspace
        .push_tags(id, &own, Some("theirs"), true, &[], None);
    pushed.await.unwrap();
    assert_eq!(names(&look("theirs").await.unwrap()), ["v1", "v9"]);
    assert!(look("mine").await.unwrap().tags.is_empty());
}

/// Nobody has to wait for the server to commit something meanwhile.
#[tokio::test]
async fn asking_the_server_leaves_the_project_free() {
    let repo = TestRepo::new();
    repo.with_remote();
    repo.git(&["config", "tag.gpgSign", "false"]);
    repo.git(&["tag", "v1"]);
    repo.git(&["push", "-q", "origin", "v1"]);
    repo.git(&["tag", "-d", "v1"]);
    let world = World::of(repo).await;
    let (_git, _busy) = world.workspace.git_exclusive(&world.id).await.unwrap();
    let at_once = Duration::from_secs(20);
    for plan in [
        json!({ "does": "prune", "name": "origin" }),
        json!({ "does": "fetch_tags", "names": ["v1"] }),
    ] {
        let name = plan.to_string();
        let plan = serde_json::from_value(plan).unwrap();
        let looked = world.workspace.forecast(&world.id, &plan);
        let looked = tokio::time::timeout(at_once, looked).await;
        assert!(matches!(looked, Ok(Ok(_))), "{name}: {looked:?}");
    }
    let fetched = tokio::time::timeout(at_once, world.fetch("v1")).await;
    assert!(matches!(fetched, Ok(Ok(()))), "{fetched:?}");
}

#[tokio::test]
async fn thousands_of_tags_take_a_few_commands() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    let all: Vec<String> = (0..1500).map(|at| format!("release/{at:04}")).collect();
    let head = repo.head();
    let lines: Vec<String> = all
        .iter()
        .map(|it| format!("{head} refs/tags/{it}"))
        .collect();
    let packed = format!(
        "# pack-refs with: peeled fully-peeled sorted \n{}\n",
        lines.join("\n")
    );
    std::fs::write(remote.join("packed-refs"), packed).unwrap();
    let world = World::of(repo).await;
    world
        .workspace
        .fetch_tags(&world.id, &all, None, None)
        .await
        .unwrap();
    assert_eq!(world.repo.engine().tags().await.unwrap().len(), all.len());

    let git = world.repo.engine();
    let commands = git.words_to_push_tags(&all, None).await.unwrap();
    assert!((2..10).contains(&commands.len()), "{}", commands.len());
    let longest = commands.iter().map(|words| words.concat().len()).max();
    assert!(longest < Some(20_000), "{longest:?}");
    std::fs::write(remote.join("packed-refs"), "").unwrap();
    let there = world.repo.git(&["ls-remote", "--tags", "origin"]);
    assert_eq!(there, "");
    let pushed = world
        .workspace
        .push_tags(&world.id, &all, None, true, &[], None);
    pushed.await.unwrap();
    assert_eq!(world.ask().await.tags.len(), all.len());
}

#[tokio::test]
async fn names_are_judged_as_git_does() {
    let repo = TestRepo::empty();
    for name in [
        "v1",
        "release/v1.2",
        "日本",
        "@",
        "a.lock.b",
        "a+b",
        "a..b",
        "a b",
        "a:b",
        "a^",
        "a~1",
        "a?",
        "a*",
        "[a",
        "a\\b",
        "a.",
        ".a",
        "a/.b",
        "a.lock",
        "a.lock/b",
        "a/",
        "a//b",
        "a@{1}",
        "a\u{7f}",
        "{a}",
        "a/b.lock/c",
        "ß|&;$",
    ] {
        let reference = format!("refs/tags/{name}");
        let (allowed, _) = repo.try_git(&["check-ref-format", &reference]);
        assert_eq!(is_tag_name(name), allowed, "{name}");
    }
}
