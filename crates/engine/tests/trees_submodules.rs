//! The history of a submodule is kept with the further folder it was downloaded
//! to, and goes away with it. All of them are temporary.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::TestRepo;
use common::trees::{World, new_branch, world};
use owo_git_domain::model::RepoEntry;
use owo_git_domain::submodule::Loss;
use owo_git_engine::workspace::Farewell;

/// A further folder with a submodule at `parts/one`, of which all is pushed.
async fn with_part(world: &World) -> (RepoEntry, TestRepo, TestRepo) {
    let part = TestRepo::new();
    let address = part.path.to_str().unwrap();
    let entry = world.add("tree", new_branch("tree")).await;
    let there = TestRepo::at(&entry.path);
    let allowed = "protocol.file.allow=always";
    let add = [
        "-c",
        allowed,
        "submodule",
        "add",
        "-q",
        "--name",
        "one",
        address,
        "parts/one",
    ];
    there.git(&add);
    there.commit("add a part");
    let inside = TestRepo::at(there.path.join("parts/one"));
    for (name, value) in [
        ("user.name", "Test"),
        ("user.email", "test@example.com"),
        ("commit.gpgsign", "false"),
    ] {
        inside.git(&["config", name, value]);
    }
    (entry, inside, part)
}

fn save(inside: &TestRepo, text: &str) {
    inside.git(&["commit", "-q", "--allow-empty", "-m", text]);
}

/// Files that Git ignores in the submodule.
fn ignore(inside: &TestRepo, names: &str) {
    let place = inside.git(&["rev-parse", "--absolute-git-dir"]);
    let file = Path::new(&place).join("info/exclude");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, names).unwrap();
}

async fn look(world: &World, entry: &RepoEntry) -> Farewell {
    let look = world.workspace.before_removing(&world.id, &entry.id);
    look.await.unwrap()
}

fn numbers(losses: &[Loss]) -> Vec<(&str, u32, usize, usize)> {
    let short = |one: &'_ Loss| (one.commits, one.files, one.backups);
    let all = losses.iter().map(|one| (one.path.as_str(), short(one)));
    all.map(|(path, (commits, files, backups))| (path, commits, files, backups))
        .collect()
}

#[tokio::test]
async fn says_that_submodules_go_away() {
    let world = world().await;
    let (entry, inside, _part) = with_part(&world).await;
    // All of it can be downloaded again.
    assert_eq!(look(&world, &entry).await.submodules, []);
    inside.write("file.txt", "changed\n");
    let found = look(&world, &entry).await;
    assert_eq!(numbers(&found.submodules), [("parts/one", 0, 1, 0)]);
    assert!(found.repositories.is_empty());
    let done = world
        .workspace
        .remove_tree(&world.id, &entry.id, Some(&found.seen));
    done.await.unwrap();
    assert!(!Path::new(&entry.path).exists());
}

#[tokio::test]
async fn names_backups_and_ignored_files_of_a_submodule() {
    let world = world().await;
    let (entry, inside, _part) = with_part(&world).await;
    let before = inside.head();
    save(&inside, "given up");
    let own = inside.engine();
    own.keep_commits("main", &inside.head()).await.unwrap();
    inside.git(&["reset", "-q", "--hard", &before]);
    let found = look(&world, &entry).await.submodules;
    assert_eq!(numbers(&found), [("parts/one", 0, 0, 1)]);

    ignore(&inside, ".env\n");
    inside.write(".env", "KEY=1\n");
    let found = look(&world, &entry).await.submodules;
    assert_eq!(numbers(&found), [("parts/one", 0, 0, 1)]);
    assert_eq!(found[0].ignored, [".env"]);
    assert!(!found[0].more_ignored && !found[0].is_ignored_only());
}

#[tokio::test]
async fn asks_again_if_more_would_be_lost_than_shown() {
    let world = world().await;
    world.repo.write(".gitignore", "*.log\n");
    world.repo.commit("rules");
    let (entry, inside, _part) = with_part(&world).await;
    save(&inside, "one");
    ignore(&inside, "*.log\n");
    let late: [(&str, &dyn Fn()); 4] = [
        ("one more commit", &|| save(&inside, "two")),
        ("another commit in its place", &|| {
            inside.git(&["commit", "-q", "--amend", "--allow-empty", "-m", "three"]);
        }),
        ("an ignored file in the submodule", &|| {
            inside.write("a.log", "x\n");
        }),
        ("an ignored file next to it", &|| {
            std::fs::write(Path::new(&entry.path).join("b.log"), "x\n").unwrap();
        }),
    ];
    for (what, happens) in late {
        let seen = look(&world, &entry).await.seen;
        // As long as nothing happens, it stays the same.
        assert_eq!(look(&world, &entry).await.seen, seen, "{what}");
        happens();
        let old = world
            .workspace
            .remove_tree(&world.id, &entry.id, Some(&seen));
        assert_eq!(old.await.unwrap_err().code, "git_state_changed", "{what}");
        assert!(Path::new(&entry.path).is_dir(), "{what}");
    }
    let seen = look(&world, &entry).await.seen;
    let done = world
        .workspace
        .remove_tree(&world.id, &entry.id, Some(&seen));
    done.await.unwrap();
}

/// The folder was moved away. What it had committed in a submodule is in the
/// record of Git, and in no other place.
#[tokio::test]
async fn a_record_with_commits_of_a_submodule_is_not_forgotten_silently() {
    let world = world().await;
    let (entry, inside, _part) = with_part(&world).await;
    save(&inside, "nobody else has this");
    let commit = inside.head();
    std::fs::rename(&entry.path, world.beside("moved")).unwrap();
    let plain = world.add("plain", new_branch("plain")).await;
    std::fs::remove_dir_all(&plain.path).unwrap();
    let gone = [plain.id.clone(), entry.id.clone()];
    let forget = async |seen: Option<&str>| {
        let done = world.workspace.forget_trees(&world.id, &gone, seen);
        done.await.map_err(|error| error.code)
    };
    let look = world.workspace.before_forgetting(&world.id, &gone).await;
    let look = look.unwrap();
    assert_eq!(look.trees, gone);
    let path = Path::new(&entry.path).join("parts").join("one");
    let path = path.display().to_string();
    assert_eq!(numbers(&look.submodules), [(path.as_str(), 1, 0, 0)]);

    // Nobody was asked, or about something else. Then all of them stay.
    for seen in [None, Some("something else")] {
        assert_eq!(forget(seen).await, Err("git_state_changed"));
        for id in &gone {
            assert!(world.tree(id).await.unwrap().missing);
        }
    }
    let record = world.repo.engine().record_of(Path::new(&entry.path));
    let history = record.unwrap().join("modules/one");
    let place = format!("--git-dir={}", history.display());
    let kept = world
        .repo
        .git(&[&place, "--work-tree=.", "cat-file", "-t", &commit]);
    assert_eq!(kept, "commit");
    assert_eq!(forget(Some(&look.seen)).await, Ok(()));
    assert!(world.tree(&entry.id).await.is_none());
}
