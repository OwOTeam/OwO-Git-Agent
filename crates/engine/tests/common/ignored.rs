//! Repositories in which a file of the user, that Git ignores, is in the way.

use super::TestRepo;

pub const REPLACES: &str = "git_would_replace_ignored";
pub const DELETES: &str = "git_would_delete_ignored";
pub const MINE: &str = "KEY=mine\n";

pub fn drop_env(repo: &TestRepo, subject: &str) {
    repo.git(&["rm", "-q", "--cached", ".env"]);
    repo.git(&["commit", "-q", "-m", subject]);
}

pub fn add_env(repo: &TestRepo, subject: &str) {
    repo.write(".env", "KEY=theirs\n");
    repo.git(&["add", "--force", ".env"]);
    repo.git(&["commit", "-q", "-m", subject]);
}

pub fn gone(repo: &TestRepo) {
    let _ = std::fs::remove_file(repo.path.join(".env"));
}

/// `main` ignores `.env`. `other` has it, and one more commit.
pub fn start() -> TestRepo {
    let repo = TestRepo::new();
    repo.write(".gitignore", ".env\n*.log\nout/\nnode_modules/\n");
    repo.commit("rules");
    repo.git(&["switch", "-q", "-c", "other"]);
    add_env(&repo, "add env");
    repo.git(&["tag", "--no-sign", "added"]);
    repo.write("b.txt", "b\n");
    repo.commit("b");
    repo.git(&["switch", "-q", "main"]);
    gone(&repo);
    repo
}

/// The same, and `main` has a commit of its own.
pub fn diverged() -> TestRepo {
    let repo = start();
    repo.write("c.txt", "c\n");
    repo.commit("c");
    repo
}

/// `main` had it. `HEAD` does not have it any more.
pub fn dropped() -> TestRepo {
    let repo = start();
    repo.git(&["merge", "-q", "--ff-only", "added"]);
    drop_env(&repo, "drop env");
    repo
}

/// `topic` has dropped it, `main` still has it, and both went on.
pub fn dropped_on_topic() -> TestRepo {
    let repo = start();
    repo.git(&["merge", "-q", "--ff-only", "added"]);
    repo.git(&["switch", "-q", "-c", "topic"]);
    drop_env(&repo, "drop env");
    repo.git(&["switch", "-q", "main"]);
    repo.write("c.txt", "c\n");
    repo.commit("c");
    repo.git(&["switch", "-q", "topic"]);
    gone(&repo);
    repo
}

/// Our commits add it and take it away again.
pub fn came_and_went() -> TestRepo {
    let repo = start();
    repo.git(&["switch", "-q", "-c", "topic", "added"]);
    drop_env(&repo, "drop env");
    repo.git(&["switch", "-q", "main"]);
    repo.write("c.txt", "c\n");
    repo.commit("c");
    repo.git(&["switch", "-q", "topic"]);
    gone(&repo);
    repo
}

pub fn with_upstream(repo: TestRepo, upstream: &str) -> TestRepo {
    repo.with_remote();
    repo.git(&["fetch", "-q"]);
    let upstream = format!("--set-upstream-to={upstream}");
    repo.git(&["branch", "-q", &upstream]);
    repo
}

/// What is stashed has it, although it is ignored.
pub fn stashed() -> TestRepo {
    let repo = start();
    repo.write(".env", "KEY=theirs\n");
    repo.git(&["add", "--force", ".env"]);
    repo.git(&["stash", "-q"]);
    gone(&repo);
    repo
}

/// A merge that waits, and in which the other side has dropped it.
pub fn waiting() -> TestRepo {
    let repo = start();
    repo.git(&["merge", "-q", "--ff-only", "added"]);
    repo.git(&["switch", "-q", "-c", "topic"]);
    repo.write("file.txt", "topic\n");
    repo.commit("topic");
    repo.git(&["switch", "-q", "main"]);
    drop_env(&repo, "drop env");
    repo.write("file.txt", "main\n");
    repo.commit("main");
    gone(&repo);
    repo.git(&["switch", "-q", "topic"]);
    assert!(!repo.try_git(&["merge", "main"]).0);
    repo
}
