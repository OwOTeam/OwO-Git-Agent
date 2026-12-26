//! Where Cargo puts what it builds, and who else builds there.
//!
//! Two work trees of one project must not share such a folder. Cargo sees that
//! something has changed only by the time of the files, and not from which
//! folder they come. So it can run the code of the other one, and say "passed".

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use super::place::Work;
use super::{Line, Request, program};
use crate::error::Result;
use crate::hidden::hide;
use crate::store::{read_json, write_json};
use crate::true_path::true_path;

/// Folders for the results of the compiler.
#[derive(Default)]
pub(super) struct Built {
    /// Cargo writes there for this work tree and for no other.
    pub own: Vec<PathBuf>,
    /// Somebody has chosen them, so others may build there, too.
    pub chosen: Vec<PathBuf>,
}

/// Asks Cargo, because the folder can come from a variable, from an option or
/// from one of several files. Nothing without Cargo.
pub(super) fn of(folder: &Path, words: &[OsString]) -> Built {
    if !folder.ancestors().any(|at| at.join("Cargo.toml").is_file()) {
        return Built::default();
    }
    let mut cargo = Command::new(program("cargo".as_ref()));
    hide(&mut cargo)
        .args(["metadata", "--offline", "--no-deps"])
        .args(["--format-version", "1"])
        // A version that is not there is not worth a download now.
        .env("RUSTUP_AUTO_INSTALL", "0")
        .current_dir(folder)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    if let Some(target) = target_of(words) {
        cargo.env("CARGO_TARGET_DIR", target);
    }
    let output = cargo.output().map(|output| output.stdout);
    let facts: serde_json::Value =
        serde_json::from_slice(&output.unwrap_or_default()).unwrap_or_default();
    // The folder for results may not be there yet.
    let place = |name: &str| {
        let path = PathBuf::from(facts[name].as_str()?);
        Some(true_path(&path).unwrap_or(path))
    };
    let Some(root) = place("workspace_root") else {
        return Built::default();
    };
    let folders = ["target_directory", "build_directory"];
    let mut all: Vec<PathBuf> = folders.into_iter().filter_map(place).collect();
    all.dedup();
    let is_own = |built: &PathBuf| built.starts_with(&root) || is_for_one(built);
    let (own, chosen) = all.into_iter().partition(is_own);
    Built { own, chosen }
}

/// `--target-dir there` or `--target-dir=there`.
fn target_of(words: &[OsString]) -> Option<OsString> {
    let option = "--target-dir";
    let mut words = words.iter();
    while let Some(word) = words.next() {
        if word == option {
            return words.next().cloned();
        }
        let text = word.to_str().and_then(|word| word.strip_prefix(option));
        if let Some(target) = text.and_then(|rest| rest.strip_prefix('=')) {
            return Some(target.into());
        }
    }
    None
}

/// Cargo can put its files elsewhere, under a name it makes from the path of
/// the work tree: `a1/ecd0ae38a79266`.
fn is_for_one(folder: &Path) -> bool {
    let is_part = |name: Option<&std::ffi::OsStr>, length: usize| {
        let name = name.and_then(|name| name.to_str()).unwrap_or_default();
        name.len() == length && name.bytes().all(|byte| byte.is_ascii_hexdigit())
    };
    let above = folder.parent().and_then(Path::file_name);
    is_part(folder.file_name(), 14) && is_part(above, 2)
}

/// A work tree that has built in a folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Builder {
    repository: PathBuf,
    folder: PathBuf,
}

type Builders = BTreeMap<PathBuf, Vec<Builder>>;

impl Line {
    /// Writes down that this work tree builds there from now on. Returns a
    /// folder in which another work tree of the same project has built, too.
    ///
    /// If that cannot be written, the command runs without the warning.
    pub(super) async fn shares(&self, request: &Request, work: &Work) -> Option<PathBuf> {
        let (folder, words) = (request.folder.clone(), request.words.clone());
        let built = tokio::task::spawn_blocking(move || of(&folder, &words));
        let chosen = built.await.ok()?.chosen;
        if chosen.is_empty() {
            return None;
        }
        let own = Builder {
            repository: work.repository.clone(),
            folder: work.root.clone(),
        };
        self.note_builder(&chosen, &own).ok()?
    }

    fn note_builder(&self, chosen: &[PathBuf], own: &Builder) -> Result<Option<PathBuf>> {
        let path = self.folder.join("builds.json");
        self.change(|_| {
            let before: Builders = read_json(&path)?.unwrap_or_default();
            let mut all = before.clone();
            // Whoever deletes the folder starts anew.
            all.retain(|folder, _| folder.is_dir());
            let mut shared = None;
            for folder in chosen {
                let builders = all.entry(folder.clone()).or_default();
                if !builders.contains(own) {
                    builders.push(own.clone());
                }
                // Other projects have other names, so nothing is mixed up.
                let same = |one: &&Builder| one.repository == own.repository;
                if builders.iter().filter(same).count() > 1 {
                    shared = Some(folder.clone());
                }
            }
            if all != before {
                write_json(&path, &all)?;
            }
            Ok(shared)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_somebody_has_named_is_not_ours() {
        assert!(is_for_one(Path::new("/tmp/cargo-build/a1/ecd0ae38a79266")));
        assert!(!is_for_one(Path::new("/tmp/cargo-build/shared-lines")));
        assert!(!is_for_one(Path::new("/tmp/ecd0ae38a79266")));
        assert!(!is_for_one(Path::new("/")));
    }

    #[test]
    fn an_option_names_the_folder_too() {
        let target = |words: &[&str]| {
            let words: Vec<OsString> = words.iter().map(OsString::from).collect();
            target_of(&words)
        };
        assert_eq!(target(&["cargo", "test"]), None);
        assert_eq!(target(&["cargo", "--target-dir"]), None);
        for words in [["--target-dir", "there"], ["--target-dir=there", "x"]] {
            assert_eq!(target(&words), Some("there".into()));
        }
    }

    #[test]
    fn notices_a_second_work_tree_until_the_folder_is_deleted() {
        let folder = tempfile::tempdir().unwrap();
        let line = Line {
            folder: folder.path().join("queue"),
            patience: Default::default(),
        };
        let built = folder.path().join("built");
        std::fs::create_dir(&built).unwrap();
        let note = |repository: &str, tree: &str| {
            let own = Builder {
                repository: repository.into(),
                folder: tree.into(),
            };
            line.note_builder(std::slice::from_ref(&built), &own)
                .unwrap()
        };
        assert_eq!(note("/shop/.git", "/shop"), None);
        assert_eq!(note("/shop/.git", "/shop"), None);
        assert_eq!(note("/blog/.git", "/blog"), None);
        assert_eq!(note("/shop/.git", "/other"), Some(built.clone()));
        assert_eq!(note("/shop/.git", "/shop"), Some(built.clone()));
        std::fs::remove_dir(&built).unwrap();
        assert_eq!(note("/shop/.git", "/shop"), None);
    }
}
