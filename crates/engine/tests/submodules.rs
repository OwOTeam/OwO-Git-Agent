//! Shows submodules and brings them to the commit that the project notes.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::os::unix::fs::PermissionsExt;

use common::TestRepo;
use common::submodules::{PLACE, World, as_shown, declare, note, world};
use owo_git_domain::submodule::{Standing, read_address, resolve};
use owo_git_domain::transfer::Kind;
use owo_git_engine::workspace::TransferOutcome;

#[tokio::test]
async fn an_empty_folder_is_downloaded_after_the_address_was_seen() {
    let world = world(1).await;
    let view = world.look().await;
    assert_eq!(view.path, PLACE);
    assert_eq!(view.standing, Standing::Missing);
    assert_eq!(view.noted.as_ref(), Some(&world.commits[1]));
    let address = view.address.clone().unwrap();
    assert_eq!(address.url, world.server.address("lib"));
    assert_eq!(
        (address.host.as_str(), address.encrypted),
        ("127.0.0.1", false)
    );
    assert!(view.contact && !view.elsewhere);
    assert_eq!(
        (view.problem, view.written, view.offered),
        (None, None, None)
    );

    // Another address or commit than the one that was shown.
    let seen = as_shown(&world.look().await);
    let mut other = seen.clone();
    other.url = Some(world.server.address("other"));
    let mut none = seen.clone();
    none.url = None;
    let mut late = seen.clone();
    late.commit = world.commits[0].clone();
    for wanted in [other, none, late] {
        let refused = world.try_update(vec![wanted]).await;
        assert_eq!(refused.unwrap_err(), "git_state_changed");
    }
    assert_eq!(world.server.contacts(), 0);

    let done = world.update().await;
    assert_eq!((done.error, done.kept, done.inner), (None, false, 0));
    assert_eq!(world.server.contacts(), 1);
    assert_eq!(world.inside().read("icon.txt"), "version 2\n");
    let view = world.look().await;
    assert_eq!(view.standing, Standing::Same);
    assert!(!view.contact);
    assert_eq!(world.repo.git(&["status", "--porcelain"]), "");
}

#[tokio::test]
async fn follows_the_project_without_a_server_if_the_commit_is_here() {
    let world = World::downloaded(0).await;
    let before = world.server.contacts();
    note(&world.repo, PLACE, &world.commits[2]);
    world.repo.git(&["commit", "-q", "-m", "newer icons"]);
    let view = world.look().await;
    assert_eq!(view.standing, Standing::Older { by: 2 });
    assert!(!view.contact);
    assert_eq!(world.update().await.error, None);
    assert_eq!(world.inside().read("icon.txt"), "version 3\n");
    // And back, as after opening an older branch.
    note(&world.repo, PLACE, &world.commits[1]);
    assert_eq!(world.look().await.standing, Standing::Newer { by: 1 });
    assert_eq!(world.update().await.error, None);
    assert_eq!(world.look().await.standing, Standing::Same);
    assert_eq!(world.server.contacts(), before);
}

#[tokio::test]
async fn asks_the_server_for_a_commit_that_is_missing() {
    let world = World::downloaded(2).await;
    let bare = TestRepo::at(world.server.folder.join("ann/lib.git"));
    world.library.write("icon.txt", "version 4\n");
    world.library.commit("version 4");
    let push = ["push", "-q", bare.path.to_str().unwrap(), "main"];
    world.library.git(&push);
    note(&world.repo, PLACE, &world.library.head());
    let view = world.look().await;
    assert_eq!((view.standing, view.contact), (Standing::Unknown, true));
    assert_eq!(world.update().await.error, None);
    assert_eq!(world.inside().read("icon.txt"), "version 4\n");

    // A colleague forgot to push the submodule.
    let nowhere = "1234567890123456789012345678901234567890";
    note(&world.repo, PLACE, nowhere);
    assert_eq!(world.update().await.error, Some("submodule_commit_missing"));
    assert_eq!(world.inside().read("icon.txt"), "version 4\n");
    let fresh = common::submodules::world(0).await;
    note(&fresh.repo, PLACE, nowhere);
    assert_eq!(fresh.update().await.error, Some("submodule_commit_missing"));
}

#[tokio::test]
async fn changes_in_it_are_never_touched() {
    let world = World::downloaded(0).await;
    note(&world.repo, PLACE, &world.commits[2]);
    let inside = world.inside();
    inside.write("icon.txt", "mine\n");
    inside.write("新 file.txt", "new\n");
    let view = world.look().await;
    assert_eq!((view.changed, view.untracked), (1, 1));
    assert_eq!(view.changes, ["icon.txt"]);
    let done = world.update().await;
    assert_eq!(done.error, Some("submodule_has_changes"));
    assert_eq!(done.detail, "icon.txt");
    assert_eq!(inside.read("icon.txt"), "mine\n");
    assert_eq!(inside.head(), world.commits[0]);

    // New files are no obstacle, and they stay.
    inside.git(&["restore", "."]);
    assert_eq!(world.update().await.error, None);
    assert_eq!(inside.read("新 file.txt"), "new\n");

    inside.git(&["switch", "-q", "-c", "one"]);
    inside.write("icon.txt", "one\n");
    inside.commit("one");
    inside.git(&["switch", "-q", "-c", "two", &world.commits[0]]);
    inside.write("icon.txt", "two\n");
    inside.commit("two");
    assert!(!inside.try_git(&["merge", "one"]).0);
    inside.git(&["checkout", "-q", "--ours", "icon.txt"]);
    let error = world.update().await.error;
    assert_eq!(error, Some("operation_running"));
}

#[tokio::test]
async fn commits_on_no_branch_go_into_a_backup_first() {
    let world = World::downloaded(0).await;
    let inside = world.inside();
    inside.write("icon.txt", "hours of work\n");
    inside.commit("hours of work");
    let lonely = inside.head();
    note(&world.repo, PLACE, &world.commits[2]);
    let apart = Standing::Apart {
        missing: 2,
        extra: 1,
    };
    assert_eq!(world.look().await.standing, apart);
    let done = world.update().await;
    assert_eq!((done.error, done.kept), (None, true));
    assert_eq!(inside.head(), world.commits[2]);
    let backup = inside.engine().backups().await.unwrap().remove(0);
    assert_eq!(backup.commit, lonely);
    inside.engine().restore_backup(&backup.id).await.unwrap();
    // The folder has a space in its name, which no branch can have.
    let named = inside.git(&["branch", "--contains", &lonely]);
    assert!(named.contains("from-folder"), "{named}");

    // On a branch, they are safe already.
    inside.git(&["switch", "-q", "-c", "mine", &lonely]);
    let done = world.update().await;
    assert_eq!((done.error, done.kept), (None, false));
}

#[tokio::test]
async fn a_deleted_folder_comes_back_from_its_history() {
    let world = World::downloaded(0).await;
    let inside = world.inside();
    inside.write("icon.txt", "hours of work\n");
    inside.commit("hours of work");
    let lonely = inside.head();
    std::fs::remove_dir_all(&inside.path).unwrap();
    let before = world.server.contacts();
    let view = world.look().await;
    assert_eq!((view.standing, view.contact), (Standing::Missing, false));
    let done = world.update().await;
    assert_eq!((done.error, done.kept), (None, true));
    assert_eq!(world.inside().read("icon.txt"), "version 1\n");
    let backup = world.inside().engine().backups().await.unwrap().remove(0);
    assert_eq!(backup.commit, lonely);
    assert_eq!(world.server.contacts(), before);
}

/// The table in the domain comes from one version of Git. This is the one here.
#[tokio::test]
async fn completes_addresses_like_the_installed_git() {
    let repo = TestRepo::new();
    let commit = repo.head();
    note(&repo, "lib", &commit);
    repo.git(&["remote", "add", "origin", "x"]);
    for remote in [
        "https://h.test/a/b.git",
        "https://h.test/a/b.git/",
        "git@h.test:a/b.git",
        "ssh://u@h.test:22/a/b.git",
    ] {
        repo.git(&["remote", "set-url", "origin", remote]);
        for url in [
            "../lib.git",
            "../../lib.git",
            "../../../lib.git",
            "./lib.git",
            "../lib.git/",
            ".././lib.git",
            "https://x.test/y",
        ] {
            declare(&repo, "lib", "lib", url);
            let (ok, _) = repo.try_git(&["submodule", "--quiet", "init"]);
            let whole = resolve(url, Some(remote));
            if ok {
                let git = repo.git(&["config", "submodule.lib.url"]);
                match whole {
                    Ok(whole) => assert_eq!(whole, git, "{remote} {url}"),
                    // With too many `../`, Git goes on and makes something odd.
                    Err(_) => assert!(read_address(&git).is_err(), "{remote} {url}: {git}"),
                }
                repo.git(&["config", "--remove-section", "submodule.lib"]);
            } else {
                assert!(whole.is_err(), "{remote} {url}");
            }
        }
    }
}

#[tokio::test]
async fn one_that_fails_does_not_stop_the_others() {
    let world = world(1).await;
    declare(&world.repo, "gone", "gone", "../gone.git");
    note(&world.repo, "gone", &world.commits[0]);
    // Nobody can write into this folder.
    declare(&world.repo, "shut", "shut/lib", "../lib.git");
    note(&world.repo, "shut/lib", &world.commits[0]);
    let shut = world.repo.path.join("shut");
    std::fs::create_dir(&shut).unwrap();
    let allow = |mode| std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(mode));
    allow(0o555).unwrap();
    let wanted: Vec<_> = world.all().await.iter().map(as_shown).collect();
    let done = world.try_update(wanted).await.unwrap();
    allow(0o755).unwrap();
    let ok: Vec<_> = done
        .iter()
        .map(|one| (one.path.as_str(), one.error.is_none()))
        .collect();
    assert_eq!(ok, [("gone", false), (PLACE, true), ("shut/lib", false)]);
    let transfer = world.workspace.transfers().pop().unwrap();
    assert_eq!(transfer.kind, Kind::Submodule);
    let item = transfer.item.unwrap();
    assert_eq!((item.number, item.count), (3, 3));
    assert!(!transfer.can_stop);
    let end = transfer.end.unwrap();
    assert_eq!(end.outcome, TransferOutcome::Failed);
    assert_eq!(end.error, done[0].error);
    assert_eq!(end.updated, 1);
    assert_eq!(world.inside().read("icon.txt"), "version 2\n");
}

#[tokio::test]
async fn tells_what_is_inside_but_does_not_download_it() {
    let world = world(0).await;
    let bare = TestRepo::at(world.server.folder.join("ann/lib.git"));
    declare(&world.library, "deep", "deep", "../deep.git");
    note(&world.library, "deep", &world.commits[0]);
    world.library.git(&["commit", "-q", "-m", "one more"]);
    let push = ["push", "-q", bare.path.to_str().unwrap(), "main"];
    world.library.git(&push);
    note(&world.repo, PLACE, &world.library.head());
    let done = world.update().await;
    assert_eq!((done.error, done.inner), (None, 1));
    assert_eq!(world.server.contacts(), 1);
    assert_eq!(world.look().await.inner, 1);
}

/// Git only empties the folder and forgets the address. Then it passes over the
/// submodule and says that all went well.
#[tokio::test]
async fn one_that_was_given_up_in_a_terminal_can_come_back() {
    let world = World::downloaded(1).await;
    let asked = world.server.contacts();
    for (how, folder_too) in [("--all", false), ("--all", true)] {
        world
            .repo
            .git(&["submodule", "--quiet", "deinit", "--force", how]);
        if folder_too {
            std::fs::remove_dir_all(world.repo.path.join("libs")).unwrap();
        }
        let look = world.look().await;
        assert_eq!((look.standing, look.contact), (Standing::Missing, false));
        assert_eq!(world.update().await.error, None);
        assert_eq!(world.look().await.standing, Standing::Same);
        let url = world.repo.git(&["config", "submodule.icons.url"]);
        assert_eq!(url, world.server.address("lib"));
    }
    assert_eq!(world.server.contacts(), asked);
}
