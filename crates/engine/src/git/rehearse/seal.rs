//! What decides which programs Git starts in the copy. If a command has
//! changed any of it, Git does not run there again.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::copy::is_harmless;
use crate::error::Result;
use crate::git::Git;
use crate::git::run::{base_command, success};

/// Beside the settings, these can lead Git somewhere else.
const FILES: [&str; 7] = [
    "commondir",
    "config.worktree",
    "gitdir",
    "info/attributes",
    "info/grafts",
    "objects/info/alternates",
    "objects/info/http-alternates",
];

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Seal {
    settings: BTreeSet<String>,
    files: BTreeMap<&'static str, Option<Vec<u8>>>,
    hooks: BTreeSet<std::ffi::OsString>,
}

impl Git {
    /// `None` if there is no folder of Git any more, or nobody can read its
    /// settings. This does not start Git in the copy.
    pub(super) async fn seal(&self) -> Result<Option<Seal>> {
        let folder = self.path().join(".git");
        if !std::fs::symlink_metadata(&folder).is_ok_and(|info| info.is_dir()) {
            return Ok(None);
        }
        let Some(settings) = settings(&folder).await else {
            return Ok(None);
        };
        let read = |name: &'static str| (name, std::fs::read(folder.join(name)).ok());
        let hooks = std::fs::read_dir(folder.join("hooks"));
        let hooks = hooks.into_iter().flatten().flatten();
        Ok(Some(Seal {
            settings,
            files: FILES.into_iter().map(read).collect(),
            hooks: hooks.map(|hook| hook.file_name()).collect(),
        }))
    }
}

/// Without those that a command may change: which branch follows which.
async fn settings(folder: &Path) -> Option<BTreeSet<String>> {
    let config = folder.join("config");
    if !std::fs::symlink_metadata(&config).is_ok_and(|info| info.is_file()) {
        return None;
    }
    // From a folder without a project, so that only this file is read.
    let mut command = base_command(Some(&std::env::temp_dir()));
    command.args(["config", "--no-includes", "--list", "-z", "--file"]);
    let output = success(command.arg(config).output().await.ok()?).ok()?;
    let entries = String::from_utf8_lossy(&output).into_owned();
    let may_change = |entry: &&str| {
        let name = entry.split('\n').next().unwrap_or_default();
        name.starts_with("branch.") && is_harmless(name)
    };
    let kept = entries.split('\0').filter(|entry| !may_change(entry));
    Some(kept.map(str::to_owned).collect())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    type Change = fn(&Path);

    async fn copy() -> (tempfile::TempDir, Git) {
        let folder = tempfile::tempdir().unwrap();
        let git = Git::cut_off(folder.path());
        git.run(&["init", "--quiet"]).await.unwrap();
        (folder, git)
    }

    #[tokio::test]
    async fn notices_everything_that_could_start_a_program() {
        let changes: [(&str, Change); 6] = [
            ("settings", |git| {
                let old = std::fs::read_to_string(git.join("config")).unwrap();
                std::fs::write(git.join("config"), old + "[core]\n\tpager = x\n").unwrap();
            }),
            ("not readable", |git| {
                std::fs::write(git.join("config"), "[").unwrap()
            }),
            ("a hook", |git| {
                std::fs::create_dir_all(git.join("hooks")).unwrap();
                std::fs::write(git.join("hooks/post-commit"), "x").unwrap();
            }),
            ("another place", |git| {
                std::fs::write(git.join("commondir"), "x").unwrap()
            }),
            ("settings of a work tree", |git| {
                std::fs::write(git.join("config.worktree"), "").unwrap();
            }),
            ("another folder", |git| {
                std::fs::rename(git, git.with_extension("old")).unwrap();
                std::fs::write(git, "gitdir: x").unwrap();
            }),
        ];
        for (what, change) in changes {
            let (folder, git) = copy().await;
            let before = git.seal().await.unwrap();
            assert!(before.is_some());
            assert_eq!(git.seal().await.unwrap(), before);
            change(&folder.path().join(".git"));
            assert_ne!(git.seal().await.unwrap(), before, "{what}");
        }
    }

    #[tokio::test]
    async fn a_branch_may_follow_another() {
        let (_folder, git) = copy().await;
        let before = git.seal().await.unwrap();
        git.run(&["config", "branch.a.merge", "refs/heads/b"])
            .await
            .unwrap();
        assert_eq!(git.seal().await.unwrap(), before);
        git.run(&["config", "branch.a.mergeOptions", "-s x"])
            .await
            .unwrap();
        assert_ne!(git.seal().await.unwrap(), before);
    }
}
