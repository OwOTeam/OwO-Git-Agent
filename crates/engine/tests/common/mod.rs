//! Real repositories in temporary folders.
#![allow(dead_code, clippy::unwrap_used)]

pub mod asking;
pub mod follow;
#[cfg(unix)]
pub mod guarded;
pub mod hosted;
pub mod hub;
pub mod ignored;
pub mod lost;
pub mod pack;
pub mod rulesets;
pub mod server;
#[cfg(unix)]
pub mod slow;
#[cfg(unix)]
pub mod submodules;
pub mod talks;
#[cfg(unix)]
pub mod task_folder;
pub mod trees;
#[cfg(unix)]
pub mod underway;

use std::path::{Path, PathBuf};
use std::process::Command;

use owo_git_engine::git::Git;
use tempfile::TempDir;

pub struct TestRepo {
    /// Deleted when the test ends.
    _folder: TempDir,
    pub path: PathBuf,
}

/// Windows writes `\\?\` in front of such a path. Neither Git nor the agents
/// do, and Git cannot clone to it.
fn plain(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        Some(short) => short.into(),
        None => path,
    }
}

impl TestRepo {
    /// `main` with one commit: `file.txt` containing the lines a, b and c.
    pub fn new() -> Self {
        let repo = TestRepo::empty();
        repo.write("file.txt", "a\nb\nc\n");
        repo.commit("base");
        repo
    }

    /// A folder that is there already, such as a further one of a repository.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        TestRepo {
            _folder: tempfile::tempdir().unwrap(),
            path: path.into(),
        }
    }

    pub fn empty() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = plain(folder.path().canonicalize().unwrap()).join("repo");
        std::fs::create_dir(&path).unwrap();
        let repo = TestRepo {
            _folder: folder,
            path,
        };
        repo.git(&["init", "-q", "-b", "main"]);
        repo.configure();
        repo
    }

    fn configure(&self) {
        // Independent of the settings of whoever runs the tests.
        for (name, value) in [
            ("user.name", "Test"),
            ("user.email", "test@example.com"),
            ("commit.gpgsign", "false"),
            ("core.hooksPath", ".git/no-hooks"),
            ("core.autocrlf", "false"),
        ] {
            self.git(&["config", name, value]);
        }
    }

    /// A clone with this repository, turned into a bare one, as `origin`.
    pub fn with_remote(&self) -> PathBuf {
        let remote = self.path.with_file_name("remote.git");
        self.git(&["clone", "-q", "--bare", ".", remote.to_str().unwrap()]);
        self.git(&["remote", "add", "origin", remote.to_str().unwrap()]);
        self.git(&["fetch", "-q"]);
        self.git(&["branch", "-q", "--set-upstream-to=origin/main", "main"]);
        remote
    }

    /// Commits to the remote as if a colleague had pushed.
    pub fn colleague_pushes(&self, remote: &Path, file: &str, text: &str, subject: &str) {
        let other = self.path.with_file_name("colleague");
        if !other.exists() {
            // Git for Windows would change the ends of the lines in the clone.
            self.git(&[
                "clone",
                "-q",
                "--config=core.autocrlf=false",
                remote.to_str().unwrap(),
                other.to_str().unwrap(),
            ]);
        }
        let other = TestRepo::at(other);
        other.configure();
        other.git(&["pull", "-q", "--ff-only"]);
        other.write(file, text);
        other.commit(subject);
        other.git(&["push", "-q"]);
    }

    pub fn git(&self, args: &[&str]) -> String {
        let (ok, text) = self.try_git(args);
        assert!(ok, "git {args:?}: {text}");
        text
    }

    pub fn try_git(&self, args: &[&str]) -> (bool, String) {
        let output = Command::new("git")
            .args(args)
            .current_dir(&self.path)
            .env("LC_ALL", "C.UTF-8")
            .env("GIT_EDITOR", "true")
            .output()
            .unwrap();
        let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        (output.status.success(), text.trim().to_owned())
    }

    pub fn write(&self, file: &str, text: &str) {
        let file = self.path.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    pub fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.path.join(file)).unwrap()
    }

    pub fn commit(&self, subject: &str) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "-q", "-m", subject]);
    }

    pub fn head(&self) -> String {
        self.git(&["rev-parse", "HEAD"])
    }

    pub fn engine(&self) -> Git {
        Git::new(&self.path)
    }

    /// `topic` (current) and `main` both change line b. `topic` first has a
    /// commit without a conflict.
    pub fn diverged() -> Self {
        let repo = TestRepo::new();
        repo.git(&["switch", "-q", "-c", "topic"]);
        repo.write("other.txt", "x\n");
        repo.commit("topic: add other");
        repo.write("file.txt", "a\nTOPIC\nc\n");
        repo.commit("topic: change b");
        repo.git(&["switch", "-q", "main"]);
        repo.write("file.txt", "a\nMAIN\nc\n");
        repo.commit("main: change b");
        repo.git(&["switch", "-q", "topic"]);
        repo
    }
}
