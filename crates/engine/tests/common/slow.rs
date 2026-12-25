//! A server that is reached through a slow line, or that does not answer.

use std::path::{Path, PathBuf};

use super::TestRepo;

/// `origin` of `repo`, through the stand-in for `ssh` with these options.
pub fn behind(repo: &TestRepo, options: &str) -> PathBuf {
    let remote = repo.with_remote();
    let address = format!("ssh://server{}", remote.display());
    repo.git(&["remote", "set-url", "origin", &address]);
    line(repo, options);
    remote
}

/// Changes how the line behaves from now on.
pub fn line(repo: &TestRepo, options: &str) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/remotes/ssh");
    let command = format!("'{}' {options}", script.display());
    repo.git(&["config", "core.sshCommand", &command]);
    repo.git(&["config", "ssh.variant", "simple"]);
}

/// A commit with a file that cannot be made smaller.
pub fn commit_large(repo: &TestRepo, name: &str, bytes: usize) {
    let mut content = vec![0; bytes];
    getrandom::fill(&mut content).unwrap();
    std::fs::write(repo.path.join(name), content).unwrap();
    repo.commit(&format!("add {name}"));
}

/// The commit of `main` there.
pub fn has(remote: &Path) -> String {
    TestRepo::at(remote).git(&["rev-parse", "main"])
}

/// What Git runs at a certain time, here or on the server.
pub fn write_hook(path: &Path, lines: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\n{lines}\n")).unwrap();
    std::fs::set_permissions(path, PermissionsExt::from_mode(0o755)).unwrap();
}
