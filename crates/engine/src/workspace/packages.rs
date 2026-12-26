//! Which packages of other people a project uses. Only reads files of the
//! project: Git lists them, no other program is started, nothing is sent
//! anywhere, and nothing is noted in the log.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use owo_git_domain::packages::files::{
    CARGO_LOCK, GO_SUM, GO_WORK, PACKAGE_JSON_LOCKS, PUBSPEC_LOCK, Paper as Known, Writer, around,
    folder_of, join, paper,
};
use owo_git_domain::packages::{Kind, Other, Overview};
use tokio::sync::OwnedMutexGuard;

use super::Workspace;
use crate::error::Result;
use crate::git::Git;
use crate::packages::{Found, Lock, Paper, Reading, manager_of};

/// Files with a known name. `cargo vendor` alone can bring thousands.
const MOST_FILES: usize = 20_000;
/// Manifests that are read, the ones further up first.
const MOST_MANIFESTS: usize = 500;
const MOST_NAMED: usize = 20;
const MOST_PACKAGES: usize = 20_000;

const LARGEST_MANIFEST: u64 = 1_000_000;
/// Of all manifests together. A usual one has 2 KB, and every wish in it is
/// compared with the lock file.
const MOST_MANIFEST_BYTES: u64 = 4_000_000;
/// A project with 10,000 packages has about 5 MB.
const LARGEST_NPM_LOCK: u64 = 32_000_000;
/// The same project would have about 4 MB in the formats of pnpm and Yarn.
const LARGEST_OTHER_LOCK: u64 = 16_000_000;
/// And about 3 MB in this one, which takes more memory.
const LARGEST_CARGO_LOCK: u64 = 4_000_000;
/// Large real ones have about 400 KB.
const LARGEST_GO_SUM: u64 = 8_000_000;
/// 500 packages have about 120 KB.
const LARGEST_PUBSPEC_LOCK: u64 = 4_000_000;
/// Of all files together.
const MOST_BYTES: u64 = 100_000_000;

impl Workspace {
    /// Reads all lists again, which takes well below a second.
    pub async fn packages(&self, id: &str) -> Result<Overview> {
        let git = self.git(id)?;
        // A project made to be large must not be read several times at once, and
        // it must not hold up the others either.
        let turn = self.packages.wait(id).await;
        let is_known: fn(&str) -> bool = |path| paper(path).is_some();
        let (paths, more) = git.files_where("", MOST_FILES, is_known).await?;
        let (mut manifests, others) = sort_out(&paths);
        let cut = more || manifests.len() > MOST_MANIFESTS;
        manifests.truncate(MOST_MANIFESTS);
        let (reading, turn) = read_all(&git, &manifests, turn).await?;
        let work = tokio::task::spawn_blocking(move || {
            let _turn = turn;
            reading.groups()
        });
        let (groups, bare) = work.await.map_err(std::io::Error::other)?;
        let mut view = Overview {
            groups,
            others,
            bare,
            cut,
        };
        view.shorten(MOST_PACKAGES);
        Ok(view)
    }
}

/// The manifests of the project, and what cannot be read yet.
fn sort_out(paths: &[String]) -> (Vec<(Kind, &str)>, Vec<Other>) {
    let known: Vec<(&str, Known)> = paths
        .iter()
        .filter_map(|path| Some((path.as_str(), paper(path)?)))
        .collect();
    let vendored = known.iter().filter(|(_, paper)| *paper == Known::Vendored);
    let vendored: HashSet<&str> = vendored.map(|(path, _)| folder_of(path)).collect();
    let mut manifests = Vec::new();
    let mut others: BTreeMap<&'static str, Other> = BTreeMap::new();
    for (path, paper) in known {
        if is_inside(path, &vendored) {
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
    (manifests, others.into_values().collect())
}

/// Whether a file is in one of the folders, or further down.
fn is_inside(path: &str, folders: &HashSet<&str>) -> bool {
    around(path).any(|folder| !folder.is_empty() && folders.contains(folder))
}

/// What was read so far. The turn goes along: work in a thread of its own goes
/// on even if nobody waits for it any more, and until then it is not over.
type State = (Reading, OwnedMutexGuard<()>);

/// Reads the manifests and what is beside them, also what Git ignores. One
/// after the other, so that only one of them has to be in the memory.
async fn read_all(
    git: &Git,
    manifests: &[(Kind, &str)],
    turn: OwnedMutexGuard<()>,
) -> Result<State> {
    let mut reader = Reader {
        git,
        left: MOST_BYTES,
        left_for_manifests: MOST_MANIFEST_BYTES,
    };
    let mut state = (Reading::default(), turn);
    for (kind, path) in manifests {
        // It may just have been deleted.
        let Some(manifest) = reader.manifest(path).await else {
            continue;
        };
        let folder = folder_of(path);
        let locks = match kind {
            Kind::Npm | Kind::Pnpm | Kind::Yarn => {
                reader.package_json_locks(folder, &manifest).await
            }
            Kind::Cargo | Kind::Go | Kind::Dart => reader.only_lock(folder, *kind).await,
        };
        let found = Found {
            kind: *kind,
            folder: folder.to_owned(),
            manifest,
            locks,
        };
        state = take_apart(state, found).await?;
    }
    for folder in folders_of_modules(manifests) {
        if let Some(manifest) = reader.manifest(&join(&folder, GO_WORK)).await {
            let found = Found {
                kind: Kind::Go,
                folder,
                manifest,
                locks: Vec::new(),
            };
            state = take_apart(state, found).await?;
        }
    }
    Ok(state)
}

async fn take_apart(state: State, found: Found) -> Result<State> {
    let work = tokio::task::spawn_blocking(move || {
        let (mut reading, turn) = state;
        reading.add(found);
        (reading, turn)
    });
    Ok(work.await.map_err(std::io::Error::other)?)
}

/// Where a `go.work` can be: beside a module or further up. Many tell Git to
/// ignore it, so Git does not list it.
fn folders_of_modules(manifests: &[(Kind, &str)]) -> BTreeSet<String> {
    let mut folders = BTreeSet::new();
    for (_, path) in manifests.iter().filter(|(kind, _)| *kind == Kind::Go) {
        for folder in around(path) {
            if !folders.insert(folder.to_owned()) {
                break;
            }
        }
    }
    folders
}

struct Reader<'a> {
    git: &'a Git,
    /// Bytes that may still be read.
    left: u64,
    left_for_manifests: u64,
}

impl Reader<'_> {
    /// `None` if there is no such file. Why it could not be read is part of
    /// the answer, so that one bad file does not hide the others.
    async fn read(&mut self, path: String, most: u64) -> Option<Paper> {
        let bytes = match self.git.small_file(&path, most.min(self.left)).await {
            Ok(bytes) => Ok(bytes?),
            Err(error) => Err(error.code),
        };
        self.left -= bytes.as_ref().map_or(0, |bytes| bytes.len() as u64);
        Some(Paper { path, bytes })
    }

    async fn manifest(&mut self, path: &str) -> Option<Paper> {
        let most = LARGEST_MANIFEST.min(self.left_for_manifests);
        let paper = self.read(path.to_owned(), most).await?;
        let size = paper.bytes.as_ref().map_or(0, Vec::len);
        self.left_for_manifests -= size as u64;
        Some(paper)
    }

    /// Of the package managers with one kind of lock file.
    async fn only_lock(&mut self, folder: &str, kind: Kind) -> Vec<Lock> {
        let (name, most) = match kind {
            Kind::Cargo => (CARGO_LOCK, LARGEST_CARGO_LOCK),
            Kind::Go => (GO_SUM, LARGEST_GO_SUM),
            _ => (PUBSPEC_LOCK, LARGEST_PUBSPEC_LOCK),
        };
        let paper = self.read(join(folder, name), most).await;
        paper
            .map(|paper| Lock::Paper(kind, paper))
            .into_iter()
            .collect()
    }

    /// The one of the package manager that the manifest asks for. If it asks
    /// for none, or has no such file, all that are there: often an old one was
    /// left behind, and nobody can tell which.
    async fn package_json_locks(&mut self, folder: &str, manifest: &Paper) -> Vec<Lock> {
        if let Some(manager) = manager_of(manifest)
            && let Some(lock) = self.lock_of(folder, manager).await
        {
            return vec![lock];
        }
        let mut writers: Vec<Writer> = Vec::new();
        let mut locks = Vec::new();
        for (_, writer) in PACKAGE_JSON_LOCKS {
            if !writers.contains(&writer) {
                writers.push(writer);
                locks.extend(self.lock_of(folder, writer).await);
            }
        }
        locks
    }

    /// The first lock file of one package manager.
    async fn lock_of(&mut self, folder: &str, writer: Writer) -> Option<Lock> {
        for (name, _) in PACKAGE_JSON_LOCKS.iter().filter(|(_, by)| *by == writer) {
            let path = join(folder, name);
            match writer {
                Writer::Known(kind) => {
                    let most = match kind {
                        Kind::Npm => LARGEST_NPM_LOCK,
                        _ => LARGEST_OTHER_LOCK,
                    };
                    if let Some(paper) = self.read(path, most).await {
                        return Some(Lock::Paper(kind, paper));
                    }
                }
                Writer::Other(manager) => {
                    if self.git.has_file(&path).await {
                        return Some(Lock::Other { path, manager });
                    }
                }
            }
        }
        None
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::time::Duration;

    use tokio::time::timeout;

    use super::*;
    use crate::store::Home;

    #[tokio::test]
    async fn a_project_that_takes_long_holds_up_no_other() {
        let home = tempfile::tempdir().unwrap();
        let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
        let _turn = workspace.packages.wait("large").await;
        let other = timeout(Duration::from_secs(20), workspace.packages.wait("small"));
        assert!(other.await.is_ok());
        let same = timeout(Duration::from_millis(20), workspace.packages.wait("large"));
        assert!(same.await.is_err());
    }
}
