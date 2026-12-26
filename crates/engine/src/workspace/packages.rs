//! Which packages of other people a project uses. Only reads files of the
//! project: Git lists them, no other program is started, nothing is sent
//! anywhere, and nothing is noted in the log.

mod lane;
mod reader;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use owo_git_domain::packages::files::{
    DEEPEST, GO_WORK, Paper as Known, around, folder_of, join, paper,
};
use owo_git_domain::packages::{Budget, Kind, Other, Overview};
use tokio::time::{Instant, timeout_at};

pub(super) use lane::Lane;
use reader::Reader;

use super::Workspace;
use crate::error::Result;
use crate::git::Git;
use crate::packages::{Found, Reading};

/// How long anybody waits for the answer, whatever is in the files. The work
/// has its own limits and is done before, so this is only for what they miss.
const PATIENCE: Duration = Duration::from_secs(6);

/// Files with a known name. `cargo vendor` alone can bring thousands.
const MOST_FILES: usize = 20_000;
/// Steps for asking the disk for one file. The clock is looked at after some.
const STEPS_FOR_FILE: usize = 1_000;
/// Manifests that are read, the ones further up first.
const MOST_MANIFESTS: usize = 500;
const MOST_NAMED: usize = 20;
/// The page shows the first few, and nobody goes through more than this.
const MOST_GROUPS: usize = 200;
const MOST_PACKAGES: usize = 20_000;
/// Of all texts in the answer. 20,000 usual packages have about 1 MB.
const MOST_LETTERS: usize = 10_000_000;

impl Workspace {
    /// Reads all lists again, which takes well below a second.
    pub async fn packages(&self, id: &str) -> Result<Overview> {
        let git = self.git(id)?;
        let until = Instant::now() + PATIENCE;
        let names = timeout_at(until, git.file_names("")).await;
        let names = names.map_err(|_| lane::too_long())??;
        let work = move |stop: &Arc<AtomicBool>| overview(&git, &names, stop);
        self.packages.run(until, work).await
    }
}

/// All of the work after Git has listed the files. It waits for the disk, so it
/// must not run in an async function.
fn overview(git: &Git, names: &[u8], stop: &Arc<AtomicBool>) -> Overview {
    let mut reading = Reading::new(stop);
    let (paths, more) = reading.find(|budget| {
        let is_known = |path: &str| {
            let is_known = budget.spend(1) && paper(path).is_some();
            is_known && budget.spend(STEPS_FOR_FILE)
        };
        let (paths, more) = git.still_there(names, MOST_FILES, is_known);
        (paths, more || budget.is_over())
    });
    let (mut manifests, others, left) = reading.find(|budget| {
        let (manifests, others, too_deep) = sort_out(&paths, budget);
        (manifests, others, too_deep || budget.is_over())
    });
    let mut cut = more || left || manifests.len() > MOST_MANIFESTS;
    manifests.truncate(MOST_MANIFESTS);
    cut |= !read_all(git, &manifests, &mut reading);
    let (groups, bare) = reading.groups();
    let mut view = Overview {
        groups,
        others,
        bare,
        cut,
        left_out: 0,
    };
    view.keep_groups(MOST_GROUPS);
    view.shorten(MOST_PACKAGES, MOST_LETTERS);
    view
}

/// The manifests of the project, what cannot be read yet, and whether there was
/// something in a folder that is too deep.
fn sort_out<'a>(paths: &'a [String], budget: &Budget) -> (Vec<(Kind, &'a str)>, Vec<Other>, bool) {
    let mut known: Vec<(&str, Known)> = budget
        .each(paths)
        .filter_map(|path| Some((path.as_str(), paper(path)?)))
        .collect();
    let all = known.len();
    // The last one is the project itself, unless that is too far away.
    known.retain(|(path, _)| around(path).last() == Some(""));
    let too_deep = known.len() < all;
    let vendored = known.iter().filter(|(_, paper)| *paper == Known::Vendored);
    let vendored: HashSet<&str> = vendored.map(|(path, _)| folder_of(path)).collect();
    let mut manifests = Vec::new();
    let mut others: BTreeMap<&'static str, Other> = BTreeMap::new();
    for (path, paper) in budget.each(known) {
        if is_inside(path, &vendored, budget) {
            continue;
        }
        match paper {
            Known::Manifest(kind) => manifests.push((kind, path)),
            Known::Other(name) => {
                let other = others.entry(name).or_insert_with(|| Other {
                    name,
                    files: Vec::new(),
                    count: 0,
                });
                other.count += 1;
                if other.files.len() < MOST_NAMED {
                    other.files.push(path.to_owned());
                }
            }
            Known::Vendored => {}
        }
    }
    // The ones of the whole project are the most important.
    manifests.sort_by_key(|(_, path)| path.matches('/').count());
    (manifests, others.into_values().collect(), too_deep)
}

/// Whether a file is in one of the folders, or further down.
fn is_inside(path: &str, folders: &HashSet<&str>, budget: &Budget) -> bool {
    let mut all = around(path).filter(|folder| !folder.is_empty());
    !folders.is_empty() && all.any(|folder| budget.spend(folder.len()) && folders.contains(folder))
}

/// Reads the manifests and what is beside them, also what Git ignores. One
/// after the other, so that only one of them has to be in the memory. `false`
/// if there was no time for all of them.
fn read_all(git: &Git, manifests: &[(Kind, &str)], reading: &mut Reading) -> bool {
    let mut reader = Reader::new(git);
    for (kind, path) in manifests {
        if reading.is_late() {
            return false;
        }
        // It may just have been deleted.
        if let Some(found) = reading.find(|_| reader.found(*kind, path)) {
            reading.add(found);
        }
    }
    for folder in folders_of_modules(manifests) {
        if reading.is_late() {
            return false;
        }
        let path = join(folder, GO_WORK);
        if let Some(manifest) = reading.find(|_| reader.manifest(&path)) {
            reading.add(Found::new(Kind::Go, folder, manifest));
        }
    }
    true
}

/// Where a `go.work` can be: beside a module or further up. Many tell Git to
/// ignore it, so Git does not list it.
fn folders_of_modules<'a>(manifests: &[(Kind, &'a str)]) -> BTreeSet<&'a str> {
    let mut folders = BTreeSet::new();
    for (_, path) in manifests.iter().filter(|(kind, _)| *kind == Kind::Go) {
        for folder in around(path) {
            // Every line in it would be followed from there.
            if folder.matches('/').count() >= DEEPEST {
                continue;
            }
            // All further up are in there as well.
            if !folders.insert(folder) {
                break;
            }
        }
    }
    folders
}
