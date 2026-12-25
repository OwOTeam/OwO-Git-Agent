//! Changing a file never costs what was in it, also if writing fails halfway.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::TestRepo;
use owo_git_engine::git::Git;

const FAILED: &str = "file_not_written";

fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}

/// Temporary files that were not removed.
fn left_behind(folder: &Path) -> usize {
    let names = std::fs::read_dir(folder).unwrap();
    let names = names.map(|entry| entry.unwrap().file_name());
    names
        .filter(|name| name.to_string_lossy().starts_with(".tmp"))
        .count()
}

async fn edit(git: &Git, path: &str, old: &str, new: &str) -> Result<(), &'static str> {
    let done = git.edit_lines(path, 1, &lines(old), &lines(new)).await;
    done.map_err(|error| error.code)
}

#[cfg(unix)]
mod unix {
    use std::collections::BTreeMap;
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    use std::process::Command;

    use owo_git_engine::git::{Resolution, RulePlace};

    use super::*;

    fn allow(place: &Path, mode: u32) {
        let rights = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(place, rights).unwrap();
    }

    /// All four ways to change a file that has content.
    async fn change_all(git: &Git, version: String) {
        assert_eq!(edit(git, "long.txt", "old", "new").await, Err(FAILED));
        let rules = std::fs::read_to_string(git.path().join(".gitignore")).unwrap();
        let more = format!("{rules}new\n");
        let saved = git.save_rules(RulePlace::Project, ".gitignore", &rules, &more);
        assert_eq!(saved.await.unwrap_err().code, FAILED);
        let hidden = git.hide(&["new".to_owned()], true).await;
        assert_eq!(hidden.unwrap_err().code, FAILED);
        let texts = BTreeMap::from([(0, "BOTH\n".to_owned())]);
        let resolution = Resolution { texts, version };
        let resolved = git.resolve_file("both.txt", &resolution);
        assert_eq!(resolved.await.unwrap_err().code, FAILED);
    }

    #[tokio::test]
    async fn a_full_disk_takes_nothing_away() {
        // Started again by the part below, where no file can get that long.
        if let Some(path) = std::env::var_os("OWO_TEST_FULL_DISK") {
            let version = std::env::var("OWO_TEST_VERSION").unwrap();
            return change_all(&Git::new(path), version).await;
        }
        let repo = TestRepo::new();
        let long = "old\n".repeat(100_000);
        for file in ["long.txt", ".gitignore", "both.txt", ".git/info/exclude"] {
            repo.write(file, &long);
        }
        repo.git(&["add", "--force", "--all"]);
        repo.git(&["commit", "-q", "-m", "long"]);
        repo.git(&["switch", "-q", "-c", "topic"]);
        repo.write("both.txt", &format!("TOPIC\n{long}"));
        repo.git(&["commit", "-q", "-a", "-m", "topic"]);
        repo.git(&["switch", "-q", "main"]);
        repo.write("both.txt", &format!("MAIN\n{long}"));
        repo.git(&["commit", "-q", "-a", "-m", "main"]);
        assert!(!repo.try_git(&["merge", "topic"]).0);
        let conflict = repo.engine().conflict_file("both.txt").await.unwrap();
        let files = ["long.txt", ".gitignore", "both.txt", ".git/info/exclude"];
        let state = || {
            let status = repo.git(&["status", "--porcelain", "--ignored"]);
            (status, files.map(|file| repo.read(file)))
        };
        let before = state();

        let again =
            "trap '' XFSZ; ulimit -f 100; exec \"$0\" --exact unix::a_full_disk_takes_nothing_away";
        let done = Command::new("bash")
            .args(["-c", again])
            .arg(std::env::current_exe().unwrap())
            .env("OWO_TEST_FULL_DISK", &repo.path)
            .env("OWO_TEST_VERSION", &conflict.version)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&done.stdout);
        assert!(done.status.success() && said.contains("1 passed"), "{said}");
        assert!(state() == before, "something was changed");
        assert_eq!(left_behind(&repo.path.join(".git")), 0);
    }

    #[tokio::test]
    async fn a_folder_that_must_not_be_changed_keeps_its_files() {
        let repo = TestRepo::new();
        repo.write("sub/file.txt", "old\nrest\n");
        repo.commit("sub");
        let sub = repo.path.join("sub");
        allow(&sub, 0o555);
        // The administrator may do everything, and then there is nothing to see.
        if std::fs::write(sub.join("probe"), "").is_ok() {
            return;
        }
        let git = repo.engine();
        assert_eq!(edit(&git, "sub/file.txt", "old", "new").await, Err(FAILED));
        assert_eq!(repo.read("sub/file.txt"), "old\nrest\n");
        assert_eq!(repo.git(&["status", "--porcelain"]), "");
        assert_eq!(left_behind(&repo.path.join(".git")), 0);
        allow(&sub, 0o755);
        assert_eq!(edit(&git, "sub/file.txt", "old", "new").await, Ok(()));
        assert_eq!(repo.read("sub/file.txt"), "new\nrest\n");
    }

    #[tokio::test]
    async fn rights_and_links_stay() {
        let repo = TestRepo::new();
        repo.write("run.sh", "old\n");
        let file = repo.path.join("run.sh");
        let git = repo.engine();
        for mode in [0o755, 0o640] {
            allow(&file, mode);
            assert_eq!(edit(&git, "run.sh", "old", "new").await, Ok(()));
            let info = std::fs::metadata(&file).unwrap();
            assert_eq!(info.permissions().mode() & 0o777, mode);
            assert_eq!(edit(&git, "run.sh", "new", "old").await, Ok(()));
            // Another file has taken its place.
            assert_ne!(std::fs::metadata(&file).unwrap().ino(), info.ino());
        }
        // Protected by the user.
        allow(&file, 0o444);
        assert_eq!(edit(&git, "run.sh", "old", "new").await, Err(FAILED));
        assert_eq!(repo.read("run.sh"), "old\n");

        let (link, target) = (repo.path.join(".git/info/exclude"), repo.path.join("rules"));
        std::fs::write(&target, "one\n").unwrap();
        let _ = std::fs::remove_file(&link);
        symlink(&target, &link).unwrap();
        git.hide(&["two".to_owned()], true).await.unwrap();
        assert!(link.is_symlink());
        assert_eq!(repo.read("rules"), "one\n/two\n");
    }
}

/// An editor there can keep others from writing while it has a file open.
#[cfg(windows)]
#[tokio::test]
async fn a_file_that_is_in_use_keeps_its_content() {
    use std::os::windows::fs::OpenOptionsExt;
    let repo = TestRepo::new();
    repo.write("file.txt", "old\n");
    let only_reading = 1;
    let open = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(only_reading)
        .open(repo.path.join("file.txt"))
        .unwrap();
    let git = repo.engine();
    assert_eq!(edit(&git, "file.txt", "old", "new").await, Err(FAILED));
    assert_eq!(repo.read("file.txt"), "old\n");
    assert_eq!(left_behind(&repo.path), 0);
    drop(open);
    assert_eq!(edit(&git, "file.txt", "old", "new").await, Ok(()));
}
