//! Adding, removing and redirecting submodules, and following their server.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::submodules::{PLACE, World, declare, note, world};
use owo_git_domain::submodule::{Problem, Standing};
use owo_git_engine::error::Result;
use owo_git_engine::workspace::{Advance, NewAddress, NewSubmodule};

type Said<T> = std::result::Result<T, (&'static str, String)>;

fn words<T>(done: Result<T>) -> Said<T> {
    done.map_err(|error| (error.code, error.detail))
}

fn no<T>(code: &'static str, detail: &str) -> Said<T> {
    Err((code, detail.to_owned()))
}

/// Looks where the address leads, as the interface does, and says yes.
async fn add(world: &World, url: &str, path: &str, branch: Option<&str>) -> Said<String> {
    let offer = world.workspace.offer_address(&world.id, url, None).await;
    let address = offer.unwrap().address;
    let new = NewSubmodule {
        url: url.to_owned(),
        seen: address.map(|address| address.url).unwrap_or_default(),
        path: path.to_owned(),
        branch: branch.map(str::to_owned),
    };
    words(world.workspace.add_submodule(&world.id, &new).await)
}

async fn drop(world: &World, path: &str) -> Said<()> {
    let parting = words(world.workspace.before_dropping(&world.id, path).await)?;
    let seen = Some(parting.seen.as_str());
    words(world.workspace.drop_submodule(&world.id, path, seen).await)
}

fn status(world: &World) -> String {
    let args = ["-c", "core.quotePath=false", "status", "--porcelain"];
    world.repo.git(&args)
}

#[tokio::test]
async fn a_new_one_is_downloaded_and_staged() {
    let world = world(0).await;
    let lib = world.server.folder.join("ann/lib.git");
    TestRepo::at(&lib).git(&["branch", "next/一", &world.commits[1]]);
    let made = add(&world, "../lib.git", "./parts/图 标/", Some("next/一")).await;
    assert_eq!(made.as_deref(), Ok("parts/图 标"));
    assert_eq!(status(&world), "M  .gitmodules\nA  \"parts/图 标\"");
    let all = world.all().await;
    let one = all.iter().find(|one| one.path == "parts/图 标").unwrap();
    assert_eq!((one.standing, one.problem), (Standing::Same, None));
    assert_eq!(one.noted.as_ref(), Some(&world.commits[1]));
    assert_eq!(one.declared.as_deref(), Some("../lib.git"));
    assert_eq!(one.offered, None);
    let file = world.repo.read(".gitmodules");
    assert!(file.contains("branch = next/一"), "{file}");
    // The history belongs to the project.
    assert!(world.repo.path.join("parts/图 标/.git").is_file());
    let stored = world.repo.path.join(".git/modules/parts/图 标/HEAD");
    assert!(stored.is_file());
    assert_eq!(world.server.contacts(), 1);
}

#[tokio::test]
async fn nothing_is_left_if_it_does_not_work() {
    let world = world(0).await;
    let bare = world.server.folder.join("ann/empty.git");
    std::fs::create_dir_all(&bare).unwrap();
    TestRepo::at(&bare).git(&["init", "-q", "--bare"]);
    TestRepo::at(world.server.folder.join("ann/lib.git")).git(&[
        "-c",
        "tag.gpgsign=false",
        "tag",
        "v1",
    ]);
    let before = world.repo.git(&["ls-files", "--stage"]);
    let empty = add(&world, "../empty.git", "parts/new", None).await;
    assert_eq!(empty, no("submodule_empty", ""));
    let tag = add(&world, "../lib.git", "parts/new", Some("v1")).await;
    assert_eq!(tag, no("submodule_branch_missing", "v1"));
    assert!(
        add(&world, "../nowhere.git", "parts/new", None)
            .await
            .is_err()
    );
    assert!(!world.repo.path.join("parts/new").exists());
    assert_eq!(world.repo.git(&["ls-files", "--stage"]), before);
    assert_eq!(status(&world), "");
    // The place is still free.
    let made = add(&world, "../lib.git", "parts/new", None).await;
    assert_eq!(made.as_deref(), Ok("parts/new"));
}

#[tokio::test]
async fn the_place_has_to_be_free_and_seen_by_git() {
    let world = world(0).await;
    world.repo.write(".gitignore", "deps/\n");
    world.repo.write("folder/mine.txt", "mine\n");
    std::os::unix::fs::symlink("/tmp", world.repo.path.join("link")).unwrap();
    let inside = format!("{PLACE}/inner");
    for path in [
        "file.txt",
        "file.txt/x",
        "folder",
        "link",
        "link/x",
        PLACE,
        &inside,
    ] {
        let done = add(&world, "../lib.git", path, None).await;
        assert_eq!(done, no("submodule_place_taken", path));
    }
    let ignored = add(&world, "../lib.git", "deps/x", None).await;
    assert_eq!(ignored, no("submodule_place_ignored", "deps/x"));
    for path in ["../x", "/tmp/x", ".git/x", ""] {
        let done = add(&world, "../lib.git", path, None).await;
        assert_eq!(done, no("bad_path", path));
    }
    let odd = add(&world, "../lib.git", "x", Some("--upload-pack=x")).await;
    assert_eq!(odd.unwrap_err().0, "git_bad_name");
    world.repo.write(".gitmodules", "# mine\n");
    let changed = add(&world, "../lib.git", "x", None).await;
    assert_eq!(changed, no("submodule_file_changed", ""));
    assert_eq!(world.server.contacts(), 0);
}

#[tokio::test]
async fn only_an_address_that_was_shown_is_contacted() {
    let world = world(0).await;
    let look = async |url: &str| {
        let offer = world.workspace.offer_address(&world.id, url, None).await;
        offer.unwrap().problem
    };
    for (url, problem) in [
        ("ext::sh -c x", Problem::Program),
        ("/srv/lib.git", Problem::Local),
        ("https://ann:secret@example.com/lib.git", Problem::Password),
        ("https://token@example.com/lib.git", Problem::Password),
        ("https://example.com", Problem::Incomplete),
        ("https://other.example?@example.com/x", Problem::Odd),
        ("ssh://other.example%2f@example.com/x", Problem::Odd),
        ("other.example#@example.com:lib.git", Problem::Odd),
        ("", Problem::Odd),
    ] {
        assert_eq!(look(url).await, Some(problem), "{url}");
        let done = add(&world, url, "x", None).await;
        assert_eq!(done.unwrap_err().0, "submodule_refused", "{url}");
    }
    let url = "https://example.com/lib.git";
    let offer = world.workspace.offer_address(&world.id, url, None).await;
    assert!(offer.unwrap().elsewhere);
    let new = NewSubmodule {
        url: url.to_owned(),
        seen: world.server.address("lib"),
        path: "x".to_owned(),
        branch: None,
    };
    let done = world.workspace.add_submodule(&world.id, &new).await;
    assert_eq!(done.unwrap_err().code, "git_state_changed");
    assert_eq!(world.server.contacts(), 0);
}

#[tokio::test]
async fn one_that_is_removed_can_come_back() {
    let world = World::downloaded(1).await;
    world.repo.write(".gitignore", "x\n");
    world.repo.commit("ignore");
    let inside = world.inside();
    inside.git(&["commit", "-q", "--allow-empty", "-m", "mine"]);
    let mine = inside.head();
    inside.write("icon.txt", "changed\n");
    inside.write("new.txt", "new\n");
    let info = world.repo.path.join(".git/modules/icons/info/exclude");
    std::fs::write(info, "*.log\n").unwrap();
    inside.write("a.log", "x\n");
    let parting = world.workspace.before_dropping(&world.id, PLACE).await;
    let parting = parting.unwrap();
    assert_eq!(parting.changes, ["icon.txt", "new.txt"]);
    assert_eq!(parting.ignored, ["a.log"]);
    assert_eq!((parting.unpushed, parting.more_ignored), (1, false));

    // More has come since then.
    inside.write("late.txt", "late\n");
    let seen = Some(parting.seen.as_str());
    let late = world.workspace.drop_submodule(&world.id, PLACE, seen).await;
    assert_eq!(late.unwrap_err().code, "git_state_changed");
    drop(&world, PLACE).await.unwrap();
    // Without any submodule, the file is of no use.
    assert_eq!(status(&world), format!("D  .gitmodules\nD  \"{PLACE}\""));
    assert!(!world.repo.path.join("libs").exists());
    assert!(world.all().await.is_empty());
    let kept = world
        .repo
        .git(&["config", "--get-regexp", "^core.bare|^submodule"]);
    assert!(!kept.contains("submodule"), "{kept}");

    // Undone in the project, everything is there again, without a server.
    let asked = world.server.contacts();
    world.repo.git(&["reset", "-q", "--hard"]);
    assert_eq!(world.look().await.standing, Standing::Missing);
    assert_eq!(world.update().await.error, None);
    assert_eq!(world.server.contacts(), asked);
    let backups = world.inside().engine().backups().await.unwrap();
    let kept: Vec<_> = backups.iter().map(|one| one.action.as_str()).collect();
    assert_eq!(kept, ["discard", "delete"]);
    assert_eq!(backups[1].commit, mine);
    let changed = format!("{}:icon.txt", backups[0].commit);
    assert_eq!(world.inside().git(&["show", &changed]), "changed");
}

#[tokio::test]
async fn a_name_that_git_passes_over_is_removed_as_well() {
    let world = world(0).await;
    let path = "libs/icons [new]";
    let made = add(&world, "../lib.git", path, None).await;
    assert_eq!(made.as_deref(), Ok(path));
    world.repo.git(&["commit", "-q", "-m", "one more"]);
    drop(&world, path).await.unwrap();
    let file = world.repo.read(".gitmodules");
    assert!(!file.contains("url = ../lib.git\n\turl"), "{file}");
    assert!(!file.contains(&format!("path = {path}")), "{file}");
    assert!(file.contains(PLACE));
    assert_eq!(world.all().await.len(), 1);
    // The old history could be of another repository.
    let again = add(&world, "../lib.git", path, None).await;
    assert_eq!(again.as_deref(), Ok(path));
    let file = world.repo.read(".gitmodules");
    assert!(
        file.contains("[submodule \"libs/icons [new]-2\"]"),
        "{file}"
    );
}

#[tokio::test]
async fn what_belongs_to_somebody_else_is_not_removed() {
    let world = World::downloaded(0).await;
    let inside = world.inside();
    let other = inside.path.join("tools");
    std::fs::create_dir_all(&other).unwrap();
    TestRepo::at(&other).git(&["init", "-q"]);
    let done = drop(&world, PLACE).await;
    assert_eq!(done, no("submodule_holds_repositories", "tools"));
    std::fs::remove_dir_all(&other).unwrap();

    // The folder of one that was never downloaded.
    note(&world.repo, "parts", &world.commits[0]);
    declare(&world.repo, "parts", "parts", "../lib.git");
    world.repo.git(&["commit", "-q", "-m", "parts"]);
    world.repo.write("parts/mine.txt", "mine\n");
    let done = drop(&world, "parts").await;
    assert_eq!(done, no("submodule_place_taken", "parts"));
    std::fs::remove_file(world.repo.path.join("parts/mine.txt")).unwrap();
    drop(&world, "parts").await.unwrap();
    assert_eq!(status(&world), "M  .gitmodules\nD  parts");
    assert_eq!(world.look().await.standing, Standing::Same);
}

#[tokio::test]
async fn a_new_address_is_for_everybody() {
    let world = World::downloaded(0).await;
    let moved = world.server.folder.join("ann/moved.git");
    world
        .library
        .git(&["clone", "-q", "--bare", ".", moved.to_str().unwrap()]);
    let asked = world.server.contacts();
    let new = |url: &str, seen: String| NewAddress {
        path: PLACE.to_owned(),
        url: url.to_owned(),
        seen,
    };
    let wrong = new("../moved.git", world.server.address("lib"));
    let done = world.workspace.change_address(&world.id, &wrong).await;
    assert_eq!(done.unwrap_err().code, "git_state_changed");
    let right = new("../moved.git", world.server.address("moved"));
    let done = world.workspace.change_address(&world.id, &right).await;
    done.unwrap();
    assert_eq!(status(&world), "M  .gitmodules");
    assert!(
        world
            .repo
            .read(".gitmodules")
            .contains("url = ../moved.git")
    );
    let origin = world.inside().git(&["remote", "get-url", "origin"]);
    assert_eq!(origin, world.server.address("moved"));
    let view = world.look().await;
    assert_eq!((view.offered, view.standing), (None, Standing::Same));
    assert_eq!(world.server.contacts(), asked);
}

#[tokio::test]
async fn follows_the_server_after_the_commits_were_shown() {
    let world = World::downloaded(0).await;
    let lib = TestRepo::at(world.server.folder.join("ann/lib.git"));
    lib.git(&["branch", "old", &world.commits[1]]);
    let url = world.server.address("lib");
    let ask = async || {
        let newest = world.workspace.newest_of(&world.id, PLACE, &url).await;
        words(newest)
    };
    let newest = ask().await.unwrap();
    assert_eq!(
        (newest.branch.as_str(), &newest.commit),
        ("main", &world.commits[2])
    );
    assert_eq!(
        (newest.standing, newest.more.len()),
        (Standing::Newer { by: 2 }, 2)
    );
    assert_eq!(
        world.look().await.standing,
        Standing::Same,
        "nothing moved yet"
    );

    let inside = world.inside();
    let go = async |from: &str, to: &str| {
        let wanted = Advance {
            path: PLACE.to_owned(),
            from: from.to_owned(),
            to: to.to_owned(),
        };
        words(world.workspace.advance_submodule(&world.id, &wanted).await)
    };
    let late = go(&world.commits[1], &newest.commit).await;
    assert_eq!(late, no("git_state_changed", ""));
    inside.write("icon.txt", "mine\n");
    let busy = go(&newest.open, &newest.commit).await;
    assert_eq!(busy, no("submodule_has_changes", "icon.txt"));
    inside.git(&["checkout", "-q", "--", "."]);
    assert_eq!(go(&newest.open, &newest.commit).await, Ok(false));
    assert_eq!(inside.read("icon.txt"), "version 3\n");
    assert_eq!(status(&world), format!("M  \"{PLACE}\""));
    assert_eq!(world.look().await.standing, Standing::Same);
    assert!(world.workspace.turns(&world.id).await.unwrap().is_empty());

    // The project can name another branch, or the same as its own.
    let key = "submodule.icons.branch";
    let follow = |branch: &str| {
        let args = ["config", "--file", ".gitmodules", key, branch];
        world.repo.git(&args)
    };
    follow("old");
    let newest = ask().await.unwrap();
    assert_eq!((newest.branch.as_str(), newest.gone.len()), ("old", 1));
    assert_eq!(newest.standing, Standing::Older { by: 1 });
    follow(".");
    assert_eq!(ask().await.unwrap().branch, "main");
    follow("none");
    assert_eq!(ask().await, no("submodule_branch_missing", "none"));
}
