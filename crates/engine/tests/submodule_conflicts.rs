//! Both sides moved a submodule. The choice has to be what is noted.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_domain::status::ConflictKind;
use owo_git_engine::git::{OperationStep, WholeFile};

const PLACE: &str = "libs/图 标";

fn note(repo: &TestRepo, commit: &str) {
    let entry = format!("160000,{commit},{PLACE}");
    repo.git(&["update-index", "--add", "--cacheinfo", &entry]);
}

fn noted(repo: &TestRepo) -> String {
    let entry = repo.git(&["ls-files", "--stage", "--", PLACE]);
    entry.split(' ').nth(1).unwrap_or_default().to_owned()
}

/// In the repository that is in the folder of the submodule.
fn inside(repo: &TestRepo, args: &[&str]) -> String {
    repo.git(&[&["-C", PLACE], args].concat())
}

struct World {
    repo: TestRepo,
    ours: String,
    theirs: String,
}

/// A merge that stopped. Our commit is open in the folder. The other side has
/// another one, or has removed the submodule.
fn world(with_theirs: bool) -> World {
    let repo = TestRepo::new();
    std::fs::create_dir_all(repo.path.join(PLACE)).unwrap();
    inside(&repo, &["init", "-q", "-b", "main"]);
    let save = |file: &str| {
        repo.write(&format!("{PLACE}/{file}"), file);
        inside(&repo, &["add", "."]);
        let who = ["-c", "user.name=Test", "-c", "user.email=test@example.com"];
        let what = ["-c", "commit.gpgsign=false", "commit", "-q", "-m", file];
        inside(&repo, &[&who[..], &what].concat());
        inside(&repo, &["rev-parse", "HEAD"])
    };
    let start = save("icon.txt");
    inside(&repo, &["checkout", "-q", "-b", "side"]);
    let theirs = save("side.txt");
    inside(&repo, &["checkout", "-q", "main"]);
    let ours = save("ours.txt");

    note(&repo, &start);
    repo.git(&["commit", "-q", "-m", "icons"]);
    repo.git(&["branch", "other"]);
    note(&repo, &ours);
    repo.git(&["commit", "-q", "-m", "our icons"]);
    repo.git(&["symbolic-ref", "HEAD", "refs/heads/other"]);
    if with_theirs {
        note(&repo, &theirs);
    } else {
        repo.git(&["update-index", "--force-remove", PLACE]);
    }
    repo.git(&["commit", "-q", "-m", "their icons"]);
    repo.git(&["symbolic-ref", "HEAD", "refs/heads/main"]);
    repo.git(&["reset", "-q"]);
    let (done, said) = repo.try_git(&["merge", "other"]);
    assert!(!done, "{said}");
    World { repo, ours, theirs }
}

#[tokio::test]
async fn the_commit_of_the_chosen_side_is_noted() {
    let world = world(true);
    let git = world.repo.engine();
    let file = git.conflict_file(PLACE).await.unwrap();
    assert_eq!((file.kind, file.opaque), (ConflictKind::BothModified, true));
    for (choice, commit) in [
        (WholeFile::Theirs, &world.theirs),
        (WholeFile::Ours, &world.ours),
        (WholeFile::AsIs, &world.ours),
    ] {
        git.resolve_whole(PLACE, choice, None).await.unwrap();
        assert!(git.conflicts().await.unwrap().files.is_empty());
        assert_eq!(&noted(&world.repo), commit, "{choice:?}");
        // The files in it are not touched.
        assert_eq!(inside(&world.repo, &["rev-parse", "HEAD"]), world.ours);
        // A second try is possible until the merge is finished.
        git.reopen_conflict(PLACE).await.unwrap();
        assert_eq!(git.conflicts().await.unwrap().files.len(), 1);
    }
    git.resolve_whole(PLACE, WholeFile::Theirs, None)
        .await
        .unwrap();
    let next = OperationStep::Continue;
    git.step_operation(next).await.unwrap();
    let place = format!("HEAD:{PLACE}");
    assert_eq!(world.repo.git(&["rev-parse", &place]), world.theirs);
}

#[tokio::test]
async fn work_in_a_submodule_that_goes_away_stays_on_the_disk() {
    let world = world(false);
    let git = world.repo.engine();
    let conflict = git.conflict_file(PLACE).await.unwrap();
    assert_eq!(conflict.kind, ConflictKind::DeletedByThem);
    let file = format!("{PLACE}/icon.txt");
    world.repo.write(&file, "not committed\n");
    git.resolve_whole(PLACE, WholeFile::Theirs, None)
        .await
        .unwrap();
    assert_eq!(noted(&world.repo), "");
    assert_eq!(world.repo.read(&file), "not committed\n");
    assert_eq!(inside(&world.repo, &["rev-parse", "HEAD"]), world.ours);

    git.reopen_conflict(PLACE).await.unwrap();
    git.resolve_whole(PLACE, WholeFile::Ours, None)
        .await
        .unwrap();
    assert_eq!(noted(&world.repo), world.ours);
}

#[tokio::test]
async fn works_for_a_submodule_that_is_not_downloaded() {
    let world = world(true);
    std::fs::remove_dir_all(world.repo.path.join(PLACE)).unwrap();
    let git = world.repo.engine();
    git.resolve_whole(PLACE, WholeFile::Theirs, None)
        .await
        .unwrap();
    assert_eq!(noted(&world.repo), world.theirs);
    git.reopen_conflict(PLACE).await.unwrap();
    git.resolve_whole(PLACE, WholeFile::Ours, None)
        .await
        .unwrap();
    assert_eq!(noted(&world.repo), world.ours);
}
