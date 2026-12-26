//! What is not committed in a submodule is in no backup of the project: that only
//! has the name of a commit. Git itself is the judge: each command runs for real
//! in the end.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::ignored::*;
use common::lost::*;
use owo_git_domain::git_command::Operation;

#[tokio::test]
async fn submodules_with_work_in_them() {
    let ignored = "lib/.env";
    let new = "lib/new.txt";
    for (file, line, code) in [
        // Git does not mind, even without `--force`.
        (ignored, "submodule deinit lib", Some(DELETES)),
        (ignored, "rm lib", Some(DELETES)),
        (new, "submodule deinit --force lib", Some(LOSES)),
        (new, "submodule --quiet deinit -f -- ./lib/", Some(LOSES)),
        (new, "submodule deinit -f --all", Some(LOSES)),
        (new, "submodule deinit -f l*", Some(LOSES)),
        (new, "rm -f lib", Some(LOSES)),
        (new, "rm -f --cached lib", None),
        (new, "rm -f file.txt", None),
        (new, "submodule sync lib", None),
    ] {
        let repo = with_library();
        assert_eq!(refused(&repo, line).await, None, "{line}: nothing is in it");
        repo.write(file, MINE);
        let found = refused(&repo, line).await;
        really(&repo, line);
        let kept = repo.path.join(file).is_file();
        assert_eq!(kept, code.is_none(), "{line}: this is what Git does");
        assert_eq!(found, code.map(|code| (code, file.to_owned())), "{line}");
    }
}

/// `other` has something else at the place of the submodule.
fn once_without(file: &str) -> TestRepo {
    let repo = TestRepo::new();
    repo.git(&["switch", "-q", "-c", "other"]);
    repo.write(file, "theirs\n");
    repo.commit("no library");
    repo.git(&["switch", "-q", "main"]);
    add_library(&repo, &start(), "lib");
    repo
}

#[tokio::test]
async fn something_else_in_the_place_of_a_submodule() {
    let folder = "lib/file.txt";
    for (before, file, line, name) in [
        ("lib", "lib/new.txt", "switch other", "lib/"),
        ("lib", "lib/.env", "switch other", "lib/"),
        (folder, folder, "reset --hard other", folder),
        (folder, folder, "checkout other -- lib", folder),
        (folder, folder, "restore --source=other lib", folder),
    ] {
        let repo = once_without(before);
        assert_eq!(refused(&repo, line).await, None, "{line}: nothing is in it");
        repo.write(file, MINE);
        let found = refused(&repo, line).await;
        really(&repo, line);
        let now = std::fs::read_to_string(repo.path.join(file));
        assert_ne!(
            now.ok().as_deref(),
            Some(MINE),
            "{line}: this is what Git does"
        );
        assert_eq!(found, Some((LOSES, name.to_owned())), "{line}");
    }
}

/// Its own changes do not matter to a command that leaves it alone.
#[tokio::test]
async fn a_submodule_that_is_not_in_the_way() {
    let repo = with_library();
    repo.write("b.txt", "b\n");
    repo.commit("b");
    repo.write("lib/new.txt", MINE);
    for line in [
        "reset --hard HEAD~1",
        "switch -c new",
        "clean -ffd",
        "stash -u",
    ] {
        assert_eq!(refused(&repo, line).await, None, "{line}");
        really(&repo, line);
        assert_eq!(repo.read("lib/new.txt"), MINE, "{line}");
    }
}

#[tokio::test]
async fn work_further_down_in_a_submodule() {
    for (file, name, code) in [
        ("lib/deep/.env", "lib/deep/.env", DELETES),
        ("lib/deep/new.txt", "lib/deep/", LOSES),
    ] {
        let (deep, library) = (start(), TestRepo::new());
        add_library(&library, &deep, "deep");
        let repo = TestRepo::new();
        add_library(&repo, &library, "lib");
        let allow = ["-c", "protocol.file.allow=always", "submodule", "--quiet"];
        repo.git(&[&allow[..], &["update", "--init", "--recursive"]].concat());
        let line = "submodule deinit --force lib";
        assert_eq!(refused(&repo, line).await, None, "nothing is in it");
        repo.write(file, MINE);
        let found = refused(&repo, line).await;
        really(&repo, line);
        assert!(!repo.path.join(file).exists(), "this is what Git does");
        assert_eq!(found, Some((code, name.to_owned())));
    }
    let repo = with_library();
    nest(&repo.path.join("lib/nested"));
    let found = refused(&repo, "submodule deinit --force lib").await;
    assert_eq!(found, Some((LOSES, "lib/nested/".to_owned())));
}

/// Each further folder has a history of its own for its submodules. It is with
/// what Git notes about the folder, and goes when Git forgets that.
#[tokio::test]
async fn the_history_of_a_submodule_in_a_folder_that_is_gone() {
    for line in [
        "worktree remove further",
        "worktree prune --expire=now",
        "worktree add --force --detach ../further",
    ] {
        for is_own in [false, true] {
            let (library, repo) = (start(), TestRepo::new());
            add_library(&repo, &library, "lib");
            let folder = repo.path.with_file_name("further");
            let place = folder.to_str().unwrap();
            repo.git(&["worktree", "add", "-q", "--detach", place]);
            let there = TestRepo::at(&folder);
            let allow = ["-c", "protocol.file.allow=always", "submodule", "--quiet"];
            there.git(&[&allow[..], &["update", "--init"]].concat());
            if is_own {
                let inside = TestRepo::at(folder.join("lib"));
                inside.git(&["config", "user.name", "Test"]);
                inside.git(&["config", "user.email", "test@example.com"]);
                inside.git(&["config", "commit.gpgsign", "false"]);
                inside.write("new.txt", "new\n");
                inside.commit("only here");
            }
            std::fs::remove_dir_all(&folder).unwrap();
            let found = refused(&repo, line).await;
            really(&repo, line);
            let history = repo.path.join(".git/worktrees/further/modules/lib");
            assert!(!history.exists(), "{line}: this is what Git does");
            let Some((code, name)) = found else {
                assert!(!is_own, "{line}");
                continue;
            };
            assert!(
                is_own && code == LOSES && name.contains("further"),
                "{line}: {name}"
            );
        }
    }
}

/// Between the question and the answer, somebody can go on working in there.
#[tokio::test]
async fn new_work_in_a_submodule_is_another_question() {
    let repo = with_library();
    let git = repo.engine();
    let args: Vec<String> = ["rm", "lib"].map(str::to_owned).to_vec();
    let before = git.basis(Operation::Files, &args).await.unwrap();
    assert_eq!(git.basis(Operation::Files, &args).await.unwrap(), before);
    repo.write("lib/.env", MINE);
    assert_ne!(git.basis(Operation::Files, &args).await.unwrap(), before);
}
