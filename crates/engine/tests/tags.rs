//! Tags here compared with those on the server, and bringing them over.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{ServerTags, Workspace};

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
        self.workspace.server_tags(&self.id).await.unwrap()
    }

    async fn fetch(&self, name: &str) -> owo_git_engine::Result<()> {
        let names = [name.to_owned()];
        self.workspace.fetch_tags(&self.id, &names, None).await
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

    world.fetch("v2").await.unwrap();
    assert_eq!(
        world.ask().await.tags[2].subject.as_deref(),
        Some("feat: theirs")
    );
    // Neither the branch nor the note of the last fetch moved.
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
    let none = world.workspace.fetch_tags(&world.id, &[], None).await;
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
