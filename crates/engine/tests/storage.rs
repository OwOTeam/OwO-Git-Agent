//! What takes up the space of a project, counted from real folders.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_domain::storage::Kind;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{StorageView, Workspace};

struct World {
    repo: TestRepo,
    workspace: Workspace,
    id: String,
    _home: tempfile::TempDir,
}

async fn world(repo: TestRepo) -> World {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    World {
        repo,
        workspace,
        id,
        _home: home,
    }
}

impl World {
    async fn count(&self) -> StorageView {
        self.workspace.storage(&self.id).await.unwrap()
    }
}

/// Not only zeros, which some disks do not store.
fn noise(size: usize) -> String {
    let mut state = 7_u64;
    let next = |_| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        char::from(b'a' + (state >> 33) as u8 % 26)
    };
    (0..size).map(next).collect()
}

#[tokio::test]
async fn tells_what_can_be_made_again_from_what_cannot() {
    let repo = TestRepo::new();
    repo.write(".gitignore", "target/\n");
    repo.write("src/main.rs", &noise(40_000));
    repo.commit("add a program");
    repo.write("target/debug/app", &noise(900_000));
    repo.write("target/debug/deps/lib", &noise(300_000));
    repo.write("draft.txt", &noise(90_000));
    let world = world(repo).await;
    let found = world.count().await;

    assert!(
        (1_200_000..1_300_000).contains(&found.space.ignored),
        "{found:?}"
    );
    assert!((90_000..110_000).contains(&found.space.new), "{found:?}");
    assert!((40_000..90_000).contains(&found.space.tracked), "{found:?}");
    assert!(found.space.history > 0);
    assert_eq!(found.size, found.space.total());
    assert_eq!(found.top.size, found.size);
    assert_eq!(found.top.entries[0].name, "target");
    assert_eq!(found.largest[0].path, "target/debug/app");
    assert_eq!(found.largest[0].kind, Kind::Ignored);
    assert_eq!((found.skipped, found.history_elsewhere), (0, false));
    let disk = found.disk.unwrap();
    assert!(disk.size > found.size && disk.free < disk.size);

    let look = |path: &'static str| world.workspace.storage_folder(&world.id, path);
    let debug = look("target/debug").await.unwrap();
    let names: Vec<_> = debug
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(names, ["app", "deps"]);
    assert_eq!(look("target/none").await.unwrap_err().code, "file_missing");
    assert_eq!(look("../..").await.unwrap_err().code, "file_missing");

    // The folders stay as they were counted until somebody counts again.
    std::fs::remove_dir_all(world.repo.path.join("target")).unwrap();
    assert_eq!(look("target/debug").await.unwrap(), debug);
    assert_eq!(world.count().await.space.ignored, 0);
}

#[tokio::test]
async fn counts_further_folders_of_the_repository_apart() {
    let repo = TestRepo::new();
    repo.write(".gitignore", "build/\n.trees/\n");
    repo.commit("ignore what is built");
    let beside = repo.path.with_file_name("beside");
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "one",
        beside.to_str().unwrap(),
    ]);
    repo.git(&["worktree", "add", "-q", "-b", "two", ".trees/two"]);
    std::fs::create_dir(beside.join("build")).unwrap();
    std::fs::write(beside.join("build/app"), noise(500_000)).unwrap();
    let world = world(repo).await;
    let found = world.count().await;

    // The one inside is part of the project already.
    assert_eq!(found.worktrees.len(), 1);
    assert!(found.worktrees[0].path.ends_with("beside"));
    assert!((500_000..520_000).contains(&found.worktrees[0].ignored));
    assert!(found.size < 500_000);
    assert!(found.top.entries.iter().any(|entry| entry.name == ".trees"));
}

#[cfg(unix)]
#[tokio::test]
async fn counts_files_once_and_does_not_follow_links() {
    let repo = TestRepo::new();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("huge"), noise(2_000_000)).unwrap();
    std::os::unix::fs::symlink(outside.path(), repo.path.join("link")).unwrap();
    repo.write("a", &noise(400_000));
    std::fs::hard_link(repo.path.join("a"), repo.path.join("b")).unwrap();
    // A file with holes takes up less than it says.
    let holes = std::fs::File::create(repo.path.join("holes")).unwrap();
    holes.set_len(50_000_000).unwrap();
    let found = world(repo).await.count().await;
    assert!((400_000..600_000).contains(&found.size), "{found:?}");
    assert_eq!(found.largest[0].path, "a");
    assert!(found.largest.iter().all(|file| file.path != "b"));
}
