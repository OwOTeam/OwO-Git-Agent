//! Where the paths of a command lead, also through links, and whether
//! `git checkout name` means a file.

use std::path::{Component, Path, PathBuf};

use owo_git_domain::git_command::{Operation, Parts, lone_names, parts};
use owo_git_domain::git_folder::{is_git_folder, leads_there, names_repositories, paths};

use crate::error::Result;
use crate::git::Git;

const MOST_LINKS: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Project,
    /// The folder where Git keeps its own files, of this project or another.
    GitFolder,
    /// Only for `mv`, which writes where it is told to, also behind a link.
    Elsewhere,
}

impl Git {
    /// `folder` is where the command runs.
    pub async fn reach(&self, folder: &Path, args: &[String]) -> Result<Reach> {
        let Some(Parts { name, rest, .. }) = parts(args) else {
            return Ok(Reach::Project);
        };
        if names_repositories(name) {
            return Ok(Reach::Project);
        }
        let paths = paths(name, rest);
        if paths.iter().any(|path| leads_there(path)) {
            return Ok(Reach::GitFolder);
        }
        let top = self.path().canonicalize()?;
        let mut own = Vec::new();
        for which in ["--absolute-git-dir", "--git-common-dir"] {
            let place = self.line(&["rev-parse", which]).await?;
            own.push(self.path().join(place).canonicalize()?);
        }
        let is_git = |real: &Path| match real.strip_prefix(&top) {
            // The project itself may lie in such a folder.
            Ok(inside) => {
                let parts = inside.components();
                let mut names = parts.map(|part| part.as_os_str().to_string_lossy());
                let within = |place: &PathBuf| place.starts_with(&top) && real.starts_with(place);
                names.any(|name| is_git_folder(&name)) || own.iter().any(within)
            }
            Err(_) => {
                let mut names = real
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy());
                names.any(|name| is_git_folder(&name))
                    || own.iter().any(|own| real.starts_with(own))
            }
        };
        let last = paths.len().saturating_sub(1);
        for (at, path) in paths.iter().enumerate() {
            let (real, linked) = follow(folder, path, name == "mv" && at < last);
            if is_git(&real) {
                return Ok(Reach::GitFolder);
            }
            if name == "mv" && (linked || !real.starts_with(&top)) {
                return Ok(Reach::Elsewhere);
            }
        }
        Ok(Reach::Project)
    }

    /// `git checkout name` goes to a branch, or throws away what was changed in
    /// a file. The words alone do not say which.
    pub async fn operation_of(&self, args: &[String], guess: Operation) -> Operation {
        let names = match parts(args) {
            Some(Parts {
                name: "checkout",
                rest,
                ..
            }) => lone_names(rest),
            _ => None,
        };
        let (Operation::Switch, Some([name])) = (guess, names.as_deref()) else {
            return guess;
        };
        if *name == "-" {
            return guess;
        }
        let commit = format!("{name}^{{commit}}");
        let known = self
            .run(&["rev-parse", "--verify", "--quiet", &commit])
            .await;
        // Git makes a branch if a remote has one of this name.
        let theirs = format!("refs/remotes/*/{name}");
        let theirs = self
            .line(&["for-each-ref", "--count=1", "--format=x", &theirs])
            .await;
        if known.is_ok() || theirs.is_ok_and(|found| !found.is_empty()) {
            guess
        } else {
            Operation::Restore
        }
    }
}

/// The real place of a path, as the system finds it, and whether a link is on
/// the way. What is not there yet stays as it is written. `keep_last`: a link
/// at the end is meant itself.
fn follow(folder: &Path, path: &str, keep_last: bool) -> (PathBuf, bool) {
    let mut left: Vec<PathBuf> = vec![PathBuf::from(path)];
    let mut at = folder.canonicalize().unwrap_or_else(|_| folder.to_owned());
    let (mut linked, mut links) = (false, 0);
    let ends_open = path.ends_with(['/', '\\', '.']);
    while let Some(next) = left.pop() {
        let mut parts = next.components();
        let Some(part) = parts.next() else { continue };
        let rest = parts.as_path().to_owned();
        let is_last = rest.as_os_str().is_empty() && left.is_empty();
        if !rest.as_os_str().is_empty() {
            left.push(rest);
        }
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                at.pop();
            }
            Component::Prefix(_) | Component::RootDir => at = at.join(part.as_os_str()),
            Component::Normal(name) => {
                let place = at.join(name);
                let target = std::fs::read_link(&place).ok();
                match target {
                    Some(target) if links < MOST_LINKS && !(is_last && keep_last && !ends_open) => {
                        linked = true;
                        links += 1;
                        left.push(target);
                    }
                    // A short name on Windows, or other letters, where that is the same.
                    _ => at = real_name(&place).unwrap_or(place),
                }
            }
        }
    }
    (at, linked)
}

fn real_name(place: &Path) -> Option<PathBuf> {
    let is_link = std::fs::symlink_metadata(place).ok()?.is_symlink();
    if is_link {
        None
    } else {
        place.canonicalize().ok()
    }
}
