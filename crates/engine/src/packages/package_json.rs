//! Projects with a `package.json`. npm, pnpm and Yarn share it, and each of
//! them has a lock file of its own.

use std::collections::{HashMap, HashSet};

use owo_git_domain::packages::files::below;
use owo_git_domain::packages::package_json::{Manifest, ask, is_part, unlocked};
use owo_git_domain::packages::{Ask, Kind, List, Trouble};
use serde_json::Value;

use super::{Draft, Found, Lock, Paper, above, npm, pnpm, text_of, unreadable, unsupported, yarn};

/// Commas and brackets. A project with 10,000 packages has about 300,000 in the
/// lock file of npm.
pub(super) const MARKS: &[u8] = b",{[";
pub(super) const MOST_MARKS: usize = 2_000_000;

/// What a lock file for a `package.json` can tell. For Go readers: a trait is
/// an interface, and every package manager here has a type that satisfies it.
pub(super) trait Locks {
    /// The folders of the project that it names, relative to itself. `None` if
    /// it never does.
    fn parts(&self) -> Option<HashSet<String>>;

    /// Everything that is locked, and what only a manifest names.
    fn list(self: Box<Self>, manifests: &[Manifest]) -> List;
}

/// A lock file after it was read, or why that was not possible.
pub(super) type ReadLock = Result<Box<dyn Locks>, Trouble>;

/// What is needed from a manifest.
#[derive(Default)]
struct Wants {
    name: Option<String>,
    asks: Vec<Ask>,
    /// Patterns for the folders of the other parts of the project.
    workspaces: Vec<String>,
}

/// One manifest and, if it is beside it, the lock file.
struct Part {
    kind: Kind,
    folder: String,
    path: String,
    wants: Result<Wants, Trouble>,
    /// With its path.
    lock: Option<(String, ReadLock)>,
}

/// A manifest without a lock file belongs to the nearest one further up that
/// knows it. Otherwise it stands alone.
pub(super) fn drafts(found: Vec<Found>) -> Vec<Draft> {
    let (roots, others): (Vec<Part>, Vec<Part>) = found
        .into_iter()
        .map(read)
        .partition(|part| part.lock.is_some());
    let places = roots.iter().enumerate();
    let places: HashMap<String, usize> =
        places.map(|(at, root)| (root.folder.clone(), at)).collect();
    let known: Vec<Known> = roots.iter().map(Known::of).collect();
    let mut inner: Vec<Vec<Part>> = roots.iter().map(|_| Vec::new()).collect();
    let mut alone = Vec::new();
    for part in others {
        let root = above(&part.folder, |folder| places.contains_key(folder));
        let at = root.and_then(|folder| {
            let at = *places.get(folder)?;
            let place = below(folder, &part.folder)?;
            known[at].has(place).then_some(at)
        });
        match at {
            Some(at) => inner[at].push(part),
            None => alone.push(part),
        }
    }
    let groups = roots.into_iter().zip(inner);
    let alone = alone.into_iter().map(|part| (part, Vec::new()));
    groups
        .chain(alone)
        .map(|(root, inner)| draft(root, inner))
        .collect()
}

/// Which other parts of the project belong to a lock file.
enum Known {
    Folders(HashSet<String>),
    /// From the manifest beside it, as the lock file does not name them.
    Patterns(Vec<String>),
    /// It cannot be read, so nobody can tell.
    Nobody,
}

impl Known {
    fn of(root: &Part) -> Known {
        let Some((_, Ok(lock))) = &root.lock else {
            return Known::Nobody;
        };
        match (lock.parts(), &root.wants) {
            (Some(folders), _) => Known::Folders(folders),
            (None, Ok(wants)) => Known::Patterns(wants.workspaces.clone()),
            (None, Err(_)) => Known::Nobody,
        }
    }

    fn has(&self, folder: &str) -> bool {
        match self {
            Known::Folders(folders) => folders.contains(folder),
            Known::Patterns(patterns) => is_part(patterns, folder),
            Known::Nobody => true,
        }
    }
}

fn read(found: Found) -> Part {
    let lock = found.lock.map(|lock| match lock {
        Lock::Paper(paper) => {
            let locked = match found.kind {
                Kind::Pnpm => pnpm::read_lock(&paper),
                Kind::Yarn => yarn::read_lock(&paper),
                _ => npm::read_lock(&paper),
            };
            (paper.path, locked)
        }
        Lock::Other { path, manager } => {
            let trouble = unsupported(&path, manager);
            (path, Err(trouble))
        }
    });
    Part {
        kind: found.kind,
        folder: found.folder,
        wants: read_manifest(&found.manifest),
        path: found.manifest.path,
        lock,
    }
}

fn draft(root: Part, inner: Vec<Part>) -> Draft {
    let has_lock = root.lock.is_some();
    let mut files = vec![root.path];
    let mut troubles = Vec::new();
    let mut lock = None;
    if let Some((path, read)) = root.lock {
        files.push(path);
        match read {
            Ok(read) => lock = Some(read),
            Err(trouble) => troubles.push(trouble),
        }
    }
    // Without this one, nobody knows what the project asks for itself.
    let readable = root.wants.is_ok();
    let mut parts = vec![(root.folder.clone(), root.wants)];
    for part in inner {
        files.push(part.path);
        parts.push((part.folder, part.wants));
    }
    let mut manifests = Vec::new();
    for (folder, wants) in parts {
        match wants {
            Ok(wants) => manifests.push(Manifest {
                folder: below(&root.folder, &folder).unwrap_or_default().to_owned(),
                name: wants.name,
                asks: wants.asks,
            }),
            Err(trouble) => troubles.push(trouble),
        }
    }
    let list = match lock {
        _ if !readable => List::default(),
        Some(lock) => lock.list(&manifests),
        None => unlocked(&manifests),
    };
    Draft {
        kind: root.kind,
        folder: root.folder,
        files,
        has_lock,
        list,
        troubles,
    }
}

fn read_manifest(paper: &Paper) -> Result<Wants, Trouble> {
    let text = text_of(paper, MARKS, MOST_MARKS)?;
    let value: Value =
        serde_json::from_str(text).map_err(|error| unreadable(&paper.path, error.line()))?;
    if !value.is_object() {
        return Err(unreadable(&paper.path, 1));
    }
    // What another program has to bring, and may also leave out.
    let may_be_missing = |name: &str| {
        let about = value
            .get("peerDependenciesMeta")
            .and_then(|all| all.get(name));
        about.and_then(|about| about.get("optional")) == Some(&Value::Bool(true))
    };
    let mut wants = Wants {
        name: value.get("name").and_then(Value::as_str).map(str::to_owned),
        ..Wants::default()
    };
    for (field, dev) in [
        ("dependencies", false),
        ("optionalDependencies", false),
        ("peerDependencies", false),
        ("devDependencies", true),
    ] {
        let Some(wanted) = value.get(field).and_then(Value::as_object) else {
            continue;
        };
        for (name, version) in wanted {
            if field != "peerDependencies" || !may_be_missing(name) {
                let version = version.as_str().unwrap_or_default();
                wants.asks.push(ask(name, version, dev));
            }
        }
    }
    // Either the patterns themselves, or a table that has them.
    let workspaces = value.get("workspaces");
    let patterns = workspaces.and_then(|field| field.get("packages").or(Some(field)));
    if let Some(patterns) = patterns.and_then(Value::as_array) {
        let patterns = patterns.iter().filter_map(Value::as_str);
        wants.workspaces = patterns.map(str::to_owned).collect();
    }
    Ok(wants)
}
