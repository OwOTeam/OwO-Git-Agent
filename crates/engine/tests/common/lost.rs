//! Commands that would take work along which no backup has.

use std::path::Path;

use owo_git_domain::git_command::{Effect, effect};
use owo_git_engine::git::Wish;

use super::TestRepo;
use super::ignored::start;

pub const LOSES: &str = "git_would_lose_work";

pub fn wish(folder: &Path, line: &str) -> Wish {
    Wish {
        args: line.split(' ').map(str::to_owned).collect(),
        folder: folder.to_owned(),
        input: Vec::new(),
        editor: false,
    }
}

/// Why a command is refused, and which names are given. It has to be the same
/// with and without a preview.
pub async fn refused(repo: &TestRepo, line: &str) -> Option<(&'static str, String)> {
    refused_in(repo, &repo.path, line).await
}

/// The same for a command that runs in `folder`.
pub async fn refused_in(
    repo: &TestRepo,
    folder: &Path,
    line: &str,
) -> Option<(&'static str, String)> {
    let (git, wish) = (repo.engine(), wish(folder, line));
    let shown = git.rehearse_wish(&wish).await.err();
    let plain = git.passes_unseen(&wish).await.err();
    assert_eq!(shown, plain, "{line}");
    shown.map(|error| (error.code, error.detail))
}

pub fn really(repo: &TestRepo, line: &str) {
    let words: Vec<&str> = line.split(' ').collect();
    let _ = repo.try_git(&words);
}

/// Saves what is promised, as before a command that the user has agreed to.
pub async fn keep(repo: &TestRepo, wish: &Wish) {
    let operation = match effect(&wish.args) {
        Effect::Does(operation) => operation,
        other => panic!("{:?}: {other:?}", wish.args),
    };
    let kept = repo.engine().keep_before(operation, &wish.words()).await;
    kept.unwrap();
}

pub fn nest(place: &Path) {
    std::fs::create_dir_all(place).unwrap();
    let inner = TestRepo::at(place);
    inner.git(&["init", "-q", "-b", "main"]);
    inner.git(&["config", "user.name", "Test"]);
    inner.git(&["config", "user.email", "test@example.com"]);
    inner.git(&["config", "commit.gpgsign", "false"]);
    inner.write("y.txt", "mine\n");
    inner.commit("inner");
}

/// Adds `library` as a submodule, and commits that.
pub fn add_library(repo: &TestRepo, library: &TestRepo, name: &str) {
    let from = library.path.to_str().unwrap();
    let allow = ["-c", "protocol.file.allow=always", "submodule", "--quiet"];
    repo.git(&[&allow[..], &["add", from, name]].concat());
    repo.commit("add a library");
}

/// A project with a submodule that has a rule for `.env`.
pub fn with_library() -> TestRepo {
    let repo = TestRepo::new();
    add_library(&repo, &start(), "lib");
    repo
}
