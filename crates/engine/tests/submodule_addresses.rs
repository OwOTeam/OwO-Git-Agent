//! `.gitmodules` comes from whoever wrote the project. Nothing in it may start a
//! program, leave the project or lead to a server the user has not seen.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::submodules::{PLACE, World, as_shown, declare, note, world};
use owo_git_domain::submodule::{Problem, Standing};
use owo_git_engine::git::check_version;
use owo_git_engine::workspace::NewAddress;

#[tokio::test]
async fn hostile_entries_are_refused_and_nobody_is_contacted() {
    let world = world(0).await;
    // Even a user who has allowed it does not get it from here.
    for name in ["protocol.ext.allow", "protocol.file.allow"] {
        world.repo.git(&["config", name, "always"]);
    }
    let library = world.server.folder.join("ann/lib.git");
    let (local, file) = (library.display().to_string(), library.display());
    let run = |command: &str| format!("ext::sh -c \"touch% {command}\"");
    let marker = world.repo.path.with_file_name("marker");
    let evil = run(&marker.display().to_string());
    let encoded = format!("{}%0Ax", world.server.address("lib"));
    for (name, url, problem) in [
        ("icons", evil.as_str(), Problem::Program),
        ("icons", "-u./payload", Problem::Odd),
        ("icons", "ssh://-oProxyCommand=x/a", Problem::Program),
        ("icons", &local, Problem::Local),
        ("icons", &format!("file://{file}"), Problem::Local),
        ("icons", "ftp://127.0.0.1/a", Problem::Kind),
        ("icons", &encoded, Problem::Odd),
        ("icons", "../../../../lib.git", Problem::Incomplete),
        ("../../hooks", "../lib.git", Problem::Odd),
        ("-c", "../lib.git", Problem::Odd),
    ] {
        std::fs::remove_file(world.repo.path.join(".gitmodules")).unwrap();
        declare(&world.repo, name, PLACE, url);
        let view = world.look().await;
        assert_eq!(view.problem, Some(problem), "{name} {url}");
        assert_eq!(view.address, None);
        assert_eq!(world.update().await.error, Some("submodule_refused"));
    }
    // Somebody has written it into the settings of the project already.
    std::fs::remove_file(world.repo.path.join(".gitmodules")).unwrap();
    declare(&world.repo, "icons", PLACE, "../lib.git");
    world.repo.git(&["config", "submodule.icons.url", &evil]);
    assert_eq!(world.look().await.problem, Some(Problem::Program));
    assert_eq!(world.update().await.error, Some("submodule_refused"));
    assert_eq!(world.server.contacts(), 0);
    assert!(!marker.exists());
}

#[tokio::test]
async fn needs_exactly_one_entry_and_a_free_folder() {
    let world = world(0).await;
    declare(&world.repo, "again", PLACE, "../other.git");
    assert_eq!(world.look().await.problem, Some(Problem::Odd));

    std::fs::remove_file(world.repo.path.join(".gitmodules")).unwrap();
    assert_eq!(world.look().await.problem, Some(Problem::NoAddress));
    // A link could lead to any file.
    let elsewhere = world.repo.path.with_file_name("elsewhere");
    std::fs::write(&elsewhere, "[submodule \"icons\"]\n").unwrap();
    std::os::unix::fs::symlink(&elsewhere, world.repo.path.join(".gitmodules")).unwrap();
    assert!(!world.repo.engine().declares_submodules());
    assert_eq!(world.look().await.problem, Some(Problem::NoAddress));
    std::fs::remove_file(world.repo.path.join(".gitmodules")).unwrap();

    declare(&world.repo, "icons", PLACE, "../lib.git");
    assert_eq!(world.look().await.problem, None);
    world.repo.write(&format!("{PLACE}/note.txt"), "mine\n");
    assert_eq!(world.look().await.problem, Some(Problem::Taken));
    assert_eq!(world.update().await.error, Some("submodule_refused"));

    // Its folder leads out of the project.
    std::fs::remove_dir_all(world.repo.path.join("libs")).unwrap();
    let outside = world.repo.path.with_file_name("outside");
    std::fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, world.repo.path.join("libs")).unwrap();
    assert_eq!(world.look().await.problem, Some(Problem::Taken));
    assert_eq!(world.update().await.error, Some("submodule_refused"));
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);

    world.repo.git(&["remote", "remove", "origin"]);
    std::fs::remove_file(world.repo.path.join("libs")).unwrap();
    assert_eq!(world.look().await.problem, Some(Problem::NoRemote));
    assert_eq!(world.server.contacts(), 0);
}

#[tokio::test]
async fn a_command_in_the_settings_is_not_run() {
    let world = World::downloaded(0).await;
    let marker = world.repo.path.with_file_name("marker");
    let command = format!("!touch '{}'", marker.display());
    for how in [command.as_str(), "none"] {
        world.repo.git(&["config", "submodule.icons.update", how]);
        note(&world.repo, PLACE, &world.commits[2]);
        assert_eq!(world.update().await.error, None);
        assert_eq!(world.inside().head(), world.commits[2]);
        note(&world.repo, PLACE, &world.commits[0]);
        assert_eq!(world.update().await.error, None);
    }
    assert!(!marker.exists());
}

#[tokio::test]
async fn a_new_address_is_only_used_after_the_user_has_agreed() {
    let world = World::downloaded(0).await;
    let old = world.server.address("lib");
    let new = world.server.address("moved");
    let moved = world.server.folder.join("ann/moved.git");
    let clone = ["clone", "-q", "--bare", ".", moved.to_str().unwrap()];
    world.library.git(&clone);
    declare(&world.repo, "icons", PLACE, "../moved.git");
    let view = world.look().await;
    assert_eq!(view.address.unwrap().url, old);
    assert_eq!(view.offered.unwrap().url, new);
    // Without agreeing, it goes on with the old one.
    let inside = world.inside();
    let used = || inside.git(&["remote", "get-url", "origin"]);
    note(&world.repo, PLACE, &world.commits[1]);
    assert_eq!(world.update().await.error, None);
    assert_eq!(used(), old);

    let mut wanted = as_shown(&world.look().await);
    wanted.url = Some(new.clone());
    assert_eq!(world.try_update(vec![wanted]).await.unwrap()[0].error, None);
    assert_eq!(used(), new);
    let settings = world.repo.git(&["config", "submodule.icons.url"]);
    assert_eq!(settings, new);
    let view = world.look().await;
    assert_eq!((view.offered, view.written), (None, None));

    // Another remote of the same project is no reason to ask.
    let other = "https://h.test/bob/shop.git";
    world.repo.git(&["remote", "set-url", "origin", other]);
    world
        .repo
        .git(&["remote", "add", "first", &world.server.address("shop")]);
    assert_eq!(world.look().await.offered, None);
}

#[tokio::test]
async fn shows_the_server_that_is_contacted_in_the_end() {
    let world = World::downloaded(0).await;
    let inside = world.inside();
    let real = world.server.address("lib");
    inside.git(&[
        "remote",
        "set-url",
        "origin",
        "https://known.test/ann/lib.git",
    ]);
    let key = format!("url.{}/.insteadOf", world.server.url);
    inside.git(&["config", &key, "https://known.test/"]);
    declare(
        &world.repo,
        "icons",
        PLACE,
        "https://known.test/ann/lib.git",
    );
    let view = world.look().await;
    assert_eq!(view.address.unwrap().url, real);
    assert_eq!(
        view.written.as_deref(),
        Some("https://known.test/ann/lib.git")
    );
    assert_eq!(view.offered, None);

    // Git does not use the settings of the project for a first download.
    let fresh = common::submodules::world(0).await;
    fresh.repo.git(&["config", &key, "git://127.0.0.1:"]);
    let shown = fresh.look().await.address.unwrap().url;
    assert_eq!(shown, fresh.server.address("lib"));
    assert_eq!(fresh.update().await.error, None);
    assert_eq!(fresh.server.contacts(), 1);

    let away = common::submodules::world(0).await;
    let foreign = "https://ann:secret@h.test/lib.git";
    declare(&away.repo, "icons", PLACE, foreign);
    let view = away.look().await;
    assert!(view.elsewhere);
    assert_eq!(view.address.unwrap().url, "https://ann@h.test/lib.git");
}

#[tokio::test]
async fn an_inner_folder_without_a_repository_is_not_the_project() {
    let world = world(0).await;
    std::fs::create_dir_all(world.repo.path.join(PLACE).join(".git")).unwrap();
    let view = world.look().await;
    assert_eq!(view.standing, Standing::Missing);
    assert_eq!(view.problem, Some(Problem::Taken));
}

#[test]
fn one_version_of_git_is_not_safe() {
    assert_eq!(
        check_version("2.45.0").unwrap_err().code,
        "submodule_old_git"
    );
    for safe in ["2.45.1", "2.45.10", "2.56.1", "2.46.0"] {
        assert!(check_version(safe).is_ok(), "{safe}");
    }
}

/// Its history is still there and has to follow as well.
#[tokio::test]
async fn an_address_can_be_changed_without_the_folder() {
    let world = World::downloaded(1).await;
    let folder = world.repo.path.join("libs");
    std::fs::remove_dir_all(&folder).unwrap();
    let other = world.server.folder.join("ann/other.git");
    let from = world.server.folder.join("ann/lib.git");
    world.library.git(&[
        "clone",
        "-q",
        "--bare",
        from.to_str().unwrap(),
        other.to_str().unwrap(),
    ]);
    let look = world
        .workspace
        .offer_address(&world.id, "../other.git", Some(PLACE));
    let seen = look.await.unwrap().address.unwrap().url;
    assert_eq!(seen, world.server.address("other"));
    let new = NewAddress {
        path: PLACE.to_owned(),
        url: "../other.git".to_owned(),
        seen: seen.clone(),
    };
    world
        .workspace
        .change_address(&world.id, &new)
        .await
        .unwrap();
    let config = world.repo.path.join(".git/modules/icons/config");
    let config = config.to_str().unwrap();
    let used = world
        .repo
        .git(&["config", "--file", config, "remote.origin.url"]);
    assert_eq!(used, seen);
    assert!(!folder.exists());
    world.repo.git(&["commit", "-q", "-m", "another address"]);
    assert_eq!(world.update().await.error, None);
    assert_eq!(world.look().await.address.unwrap().url, seen);
}
