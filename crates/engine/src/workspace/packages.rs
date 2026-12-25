//! Which packages of other people a project uses. Only reads files of the
//! project: Git lists them, no other program is started, nothing is sent
//! anywhere, and nothing is noted in the log.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use owo_git_domain::packages::files::{
    CARGO_LOCK, GO_SUM, GO_WORK, PACKAGE_JSON_LOCKS, PUBSPEC_LOCK, Paper as Known, Writer,
    folder_of, join, paper,
};
use owo_git_domain::packages::{Kind, Other, Overview};

use super::Workspace;
use crate::error::Result;
use crate::git::Git;
use crate::packages::{Found, Lock, Paper, groups};

/// Files with a known name. `cargo vendor` alone can bring thousands.
const MOST_FILES: usize = 20_000;
/// Manifests that are read, the ones further up first.
const MOST_MANIFESTS: usize = 500;
const MOST_NAMED: usize = 20;
/// Folders around a module of Go that are searched for its workspace.
const DEEPEST_MODULE: usize = 40;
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
/// The largest real ones have about 1 MB.
const LARGEST_GO_SUM: u64 = 8_000_000;
/// 500 packages have about 150 KB.
const LARGEST_PUBSPEC_LOCK: u64 = 4_000_000;
/// Of all files together.
const MOST_BYTES: u64 = 100_000_000;

impl Workspace {
    /// Reads all lists again, which takes well below a second.
    pub async fn packages(&self, id: &str) -> Result<Overview> {
        let git = self.git(id)?;
        // A project made to be large must not be read several times at once.
        let _turn = self.packages.lock().await;
        let is_known: fn(&str) -> bool = |path| paper(path).is_some();
        let (paths, more) = git.files_where("", MOST_FILES, is_known).await?;
        let (mut manifests, others) = sort_out(&paths);
        let cut = more || manifests.len() > MOST_MANIFESTS;
        manifests.truncate(MOST_MANIFESTS);
        let found = read_all(&git, &manifests).await;
        let work = tokio::task::spawn_blocking(move || groups(found));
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

/// Whether a file is in one of the folders, at any depth.
fn is_inside(path: &str, folders: &HashSet<&str>) -> bool {
    let mut folder = folder_of(path);
    while !folder.is_empty() {
        if folders.contains(folder) {
            return true;
        }
        folder = folder_of(folder);
    }
    false
}

/// Reads the manifests and what is beside them, also what Git ignores.
async fn read_all(git: &Git, manifests: &[(Kind, &str)]) -> Vec<Found> {
    let mut reader = Reader {
        git,
        left: MOST_BYTES,
        left_for_manifests: MOST_MANIFEST_BYTES,
    };
    let mut found = Vec::new();
    for (kind, path) in manifests {
        // It may just have been deleted.
        let Some(manifest) = reader.manifest(path).await else {
            continue;
        };
        let folder = folder_of(path).to_owned();
        let mut kind = *kind;
        let lock = match kind {
            Kind::Npm | Kind::Pnpm | Kind::Yarn => {
                let found = reader.package_json_lock(&folder).await;
                found.map(|(writer, lock)| {
                    kind = writer;
                    lock
                })
            }
            Kind::Cargo => reader.lock(&folder, CARGO_LOCK, LARGEST_CARGO_LOCK).await,
            Kind::Go => reader.lock(&folder, GO_SUM, LARGEST_GO_SUM).await,
            Kind::Dart => {
                let most = LARGEST_PUBSPEC_LOCK;
                reader.lock(&folder, PUBSPEC_LOCK, most).await
            }
        };
        found.push(Found {
            kind,
            folder,
            manifest,
            lock,
        });
    }
    for folder in folders_of_modules(manifests) {
        if let Some(manifest) = reader.manifest(&join(&folder, GO_WORK)).await {
            found.push(Found {
                kind: Kind::Go,
                folder,
                manifest,
                lock: None,
            });
        }
    }
    found
}

/// Where a `go.work` can be: beside a module or further up. Many tell Git to
/// ignore it, so Git does not list it.
fn folders_of_modules(manifests: &[(Kind, &str)]) -> BTreeSet<String> {
    let mut folders = BTreeSet::new();
    for (_, path) in manifests.iter().filter(|(kind, _)| *kind == Kind::Go) {
        let mut folder = folder_of(path);
        for _ in 0..DEEPEST_MODULE {
            if !folders.insert(folder.to_owned()) || folder.is_empty() {
                break;
            }
            folder = folder_of(folder);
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

    async fn lock(&mut self, folder: &str, name: &str, most: u64) -> Option<Lock> {
        self.read(join(folder, name), most).await.map(Lock::Paper)
    }

    /// The first lock file that is there, and who wrote it.
    async fn package_json_lock(&mut self, folder: &str) -> Option<(Kind, Lock)> {
        for (name, writer) in PACKAGE_JSON_LOCKS {
            let path = join(folder, name);
            match writer {
                Writer::Known(kind) => {
                    let most = match kind {
                        Kind::Npm => LARGEST_NPM_LOCK,
                        _ => LARGEST_OTHER_LOCK,
                    };
                    if let Some(paper) = self.read(path, most).await {
                        return Some((kind, Lock::Paper(paper)));
                    }
                }
                Writer::Other(manager) => {
                    if self.git.has_file(&path).await {
                        return Some((Kind::Npm, Lock::Other { path, manager }));
                    }
                }
            }
        }
        None
    }
}
