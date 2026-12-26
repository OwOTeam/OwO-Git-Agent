//! Projects with a `package.json`. npm, pnpm and Yarn share it, and each of
//! them has a lock file of its own.

use std::collections::{HashMap, HashSet};

use owo_git_domain::packages::files::{PACKAGE_JSON_LOCKS, Writer, below};
use owo_git_domain::packages::package_json::{Manifest, ask, is_part, split, unlocked};
use owo_git_domain::packages::yarn::Rules;
use owo_git_domain::packages::{Ask, Budget, Kind, List, Text, Trouble};
use serde::Deserialize;
use serde_json::Value;

use super::allowance::Allowance;
use super::{
    Draft, Found, Lock, MOST_IN_MANIFEST, Paper, Room, above, not_over, npm, pnpm, tangled,
    text_of, trouble, unreadable, unsupported, yarn,
};
use crate::error::EngineError;

/// Commas and brackets. A project with 10,000 packages has about 300,000 in the
/// lock file of npm.
pub(super) const MARKS: &[u8] = b",{[";
pub(super) const MOST_MARKS: usize = 2_000_000;

/// What a lock file for a `package.json` can tell. For Go readers: a trait is
/// an interface, and every package manager here has a type that satisfies it.
/// `Send` allows to hand it over to another thread.
pub(super) trait Locks: Send {
    /// The folders of the project that it names, relative to itself. `None` if
    /// it never does.
    fn parts(&self) -> Option<HashSet<Text>>;

    /// Everything that is locked, and what only a manifest names.
    fn list(&self, manifests: &[Manifest], budget: &Budget) -> List;
}

/// A lock file after it was read, or why that was not possible.
pub(super) type ReadLock = Result<Box<dyn Locks>, Trouble>;

/// What is needed from a manifest.
#[derive(Default)]
struct Wants {
    name: Option<Text>,
    asks: Vec<Ask>,
    /// Patterns for the folders of the other parts of the project.
    workspaces: Vec<Text>,
    /// What Yarn takes instead, and for what.
    resolutions: Vec<(Text, Text)>,
    /// Packages for which npm takes another version than the asks say.
    overrides: HashSet<Text>,
}

/// One manifest and, if it is beside it, the lock file.
pub(super) struct Part {
    folder: String,
    path: String,
    wants: Result<Wants, Trouble>,
    lock: Option<Beside>,
    /// About other files beside it.
    troubles: Vec<Trouble>,
}

/// A lock file and who wrote it.
struct Beside {
    kind: Kind,
    path: String,
    found: ReadLock,
}

impl Beside {
    /// Only `yarn.lock` needs the rules, and there is only one of them.
    fn read(lock: Lock, room: &mut Room, rules: &mut Rules, budget: &Budget) -> Beside {
        match lock {
            Lock::Paper(kind, paper) => Beside {
                kind,
                found: match kind {
                    Kind::Pnpm => pnpm::read_lock(&paper, room, budget),
                    Kind::Yarn => yarn::read_lock(&paper, room, std::mem::take(rules), budget),
                    _ => npm::read_lock(&paper, room, budget),
                },
                path: paper.path,
            },
            Lock::Other { path, manager } => Beside {
                kind: Kind::Npm,
                found: Err(unsupported(&path, manager)),
                path,
            },
        }
    }

    /// One that can be read is the best. If there is none, at least one that
    /// this program could read.
    fn rank(&self) -> usize {
        match &self.found {
            Ok(_) => 2,
            Err(_) if self.is_supported() => 1,
            Err(_) => 0,
        }
    }

    fn is_supported(&self) -> bool {
        !matches!(&self.found, Err(trouble) if trouble.code == "packages_unsupported")
    }
}

pub(super) fn drafts(parts: Vec<Part>, work: &mut Allowance) -> Vec<Draft> {
    let (groups, is_over) = work.spend(|budget| (groups(parts, budget), budget.is_over()));
    groups
        .into_iter()
        .map(|(root, inner)| draft(root, inner, is_over, work))
        .collect()
}

/// A manifest without a lock file belongs to the nearest one further up that
/// knows it. Otherwise it stands alone.
fn groups(parts: Vec<Part>, budget: &Budget) -> Vec<(Part, Vec<Part>)> {
    let (roots, others): (Vec<Part>, Vec<Part>) =
        parts.into_iter().partition(|part| part.lock.is_some());
    let places = roots.iter().enumerate();
    let places: HashMap<String, usize> =
        places.map(|(at, root)| (root.folder.clone(), at)).collect();
    let known: Vec<Known> = roots.iter().map(Known::of).collect();
    let mut groups: Vec<(Part, Vec<Part>)> =
        roots.into_iter().map(|root| (root, Vec::new())).collect();
    for part in others {
        let root = above(&part.folder, |folder| places.contains_key(folder));
        let at = root.and_then(|folder| {
            let at = *places.get(folder)?;
            let place = below(folder, &part.folder)?;
            known[at].has(place, budget).then_some(at)
        });
        match at {
            Some(at) => groups[at].1.push(part),
            None => groups.push((part, Vec::new())),
        }
    }
    groups
}

/// Which other parts of the project belong to a lock file.
enum Known {
    Folders(HashSet<Text>),
    /// From the manifest beside it, as the lock file does not name them.
    Patterns(Vec<Text>),
    /// It cannot be read, so nobody can tell.
    Nobody,
}

impl Known {
    fn of(root: &Part) -> Known {
        let Some(Beside {
            found: Ok(lock), ..
        }) = &root.lock
        else {
            return Known::Nobody;
        };
        match (lock.parts(), &root.wants) {
            (Some(folders), _) => Known::Folders(folders),
            (None, Ok(wants)) => Known::Patterns(wants.workspaces.clone()),
            (None, Err(_)) => Known::Nobody,
        }
    }

    fn has(&self, folder: &str, budget: &Budget) -> bool {
        match self {
            Known::Folders(folders) => folders.contains(folder),
            // If that was too much work, nobody can tell either.
            Known::Patterns(patterns) => is_part(patterns, folder, budget) || budget.is_over(),
            Known::Nobody => true,
        }
    }
}

pub(super) fn read(found: Found, room: &mut Room, budget: &Budget) -> Part {
    let wants = read_manifest(&found.manifest, budget);
    let mut troubles = Vec::new();
    let resolutions = wants.as_ref().map_or(&[][..], |wants| &wants.resolutions);
    let (mut rules, unread) = yarn::rules(resolutions, found.settings.as_ref(), budget);
    troubles.extend(unread);
    let mut unused = Vec::new();
    let mut lock: Option<Beside> = None;
    for next in found.locks {
        let Some(used) = &mut lock else {
            lock = Some(Beside::read(next, room, &mut rules, budget));
            continue;
        };
        if used.found.is_ok() {
            unused.push(next.path());
            continue;
        }
        let mut other = Beside::read(next, room, &mut rules, budget);
        if other.rank() > used.rank() {
            std::mem::swap(used, &mut other);
        }
        // Perhaps this is the one that somebody wants to repair.
        let is_supported = other.is_supported();
        troubles.extend(other.found.err().filter(|_| is_supported));
        unused.push(other.path);
    }
    if let Some(used) = &lock {
        // Otherwise the list comes from the manifest, and that is said already.
        if used.found.is_ok() {
            if let Some(writer) = found.missing {
                let error = EngineError::new("packages_lock_missing", writer.name());
                troubles.push(trouble(&found.manifest.path, error));
            }
            troubles.extend(unused.iter().map(|path| match found.missing {
                Some(_) => trouble(path, EngineError::new("packages_lock_beside", &used.path)),
                None => trouble(path, EngineError::new("packages_lock_unused", &used.path)),
            }));
            troubles.extend(
                found.unused.iter().map(|path| {
                    trouble(path, EngineError::new("packages_lock_beside", &used.path))
                }),
            );
        }
    }
    Part {
        folder: found.folder,
        wants,
        path: found.manifest.path,
        lock,
        troubles,
    }
}

/// The package manager that a `package.json` asks for, as in
/// `"packageManager": "pnpm@11.1.0"`, or in the newer field `devEngines` with a
/// name or several of them. See <https://nodejs.org/api/corepack.html> and
/// <https://docs.npmjs.com/cli/configuring-npm/package-json#devengines>.
pub fn manager_of(manifest: &Paper) -> Option<Writer> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Fields {
        package_manager: Option<Value>,
        dev_engines: Option<Value>,
    }
    let bytes = manifest.bytes.as_ref().ok()?;
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let fields: Fields = serde_json::from_slice(bytes).ok()?;
    let name = fields.package_manager.as_ref().and_then(Value::as_str);
    let name = name.and_then(|name| name.split('@').next());
    let newer = fields.dev_engines.as_ref();
    let newer = newer.and_then(|engines| engines.get("packageManager"));
    let newer = match newer {
        Some(Value::Array(several)) => several.as_slice(),
        Some(one) => std::slice::from_ref(one),
        None => &[],
    };
    let newer = newer.iter().filter_map(|one| one.get("name")?.as_str());
    name.into_iter().chain(newer).find_map(writer_of)
}

fn writer_of(name: &str) -> Option<Writer> {
    let mut known = PACKAGE_JSON_LOCKS.iter().map(|(_, writer)| *writer);
    known.find(|writer| writer.name().eq_ignore_ascii_case(name))
}

fn draft(root: Part, inner: Vec<Part>, is_over: bool, work: &mut Allowance) -> Draft {
    let mut draft = Draft::new(Kind::Npm, root.folder, vec![root.path]);
    if is_over {
        draft.troubles.push(tangled(&draft.files[0]));
    }
    draft.troubles.extend(root.troubles);
    let mut lock = None;
    if let Some(used) = root.lock {
        draft.has_lock = true;
        draft.kind = used.kind;
        draft.files.push(used.path);
        match used.found {
            Ok(read) => lock = Some(read),
            Err(trouble) => draft.troubles.push(trouble),
        }
    }
    // Without this one, nobody knows what the project asks for itself.
    let readable = root.wants.is_ok();
    let overrides = root.wants.as_ref().map(|wants| wants.overrides.clone());
    let overrides = overrides.unwrap_or_default();
    let mut parts = vec![(draft.folder.clone(), root.wants)];
    for part in inner {
        draft.files.push(part.path);
        parts.push((part.folder, part.wants));
    }
    let mut manifests = Vec::new();
    for (folder, wants) in parts {
        match wants {
            Ok(mut wants) => {
                for ask in &mut wants.asks {
                    let name = ask.package.as_ref().unwrap_or(&ask.key);
                    ask.replaced = overrides.contains(name);
                }
                manifests.push(Manifest {
                    folder: below(&draft.folder, &folder).unwrap_or_default().to_owned(),
                    name: wants.name,
                    asks: wants.asks,
                });
            }
            Err(trouble) => draft.troubles.push(trouble),
        }
    }
    if readable {
        draft.fill(work, |budget| match lock {
            Some(lock) => lock.list(&manifests, budget),
            None => unlocked(&manifests, budget),
        });
    }
    draft
}

fn read_manifest(paper: &Paper, budget: &Budget) -> Result<Wants, Trouble> {
    let text = text_of(paper, MARKS, MOST_IN_MANIFEST, budget)?;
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
    let name = value.get("name").and_then(Value::as_str);
    let mut wants = Wants {
        name: name.map(|name| budget.text(name)),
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
                budget.keeps(name.len() + version.len());
                wants.asks.push(Ask {
                    peer: field == "peerDependencies",
                    ..ask(name, version, dev)
                });
            }
        }
    }
    // The key can also say for which versions, as in `react@^18`.
    let overrides = value.get("overrides").and_then(Value::as_object);
    let overrides = overrides.into_iter().flatten();
    wants.overrides = overrides
        .map(|(key, _)| budget.text(split(key).0))
        .collect();
    // Either the patterns themselves, or a table that has them.
    let workspaces = value.get("workspaces");
    let patterns = workspaces.and_then(|field| field.get("packages").or(Some(field)));
    if let Some(patterns) = patterns.and_then(Value::as_array) {
        let patterns = patterns.iter().filter_map(Value::as_str);
        wants.workspaces = patterns.map(|pattern| budget.text(pattern)).collect();
    }
    let resolutions = value.get("resolutions").and_then(Value::as_object);
    for (pattern, wanted) in resolutions.into_iter().flatten() {
        if let Some(wanted) = wanted.as_str() {
            let resolution = (budget.whole(pattern), budget.whole(wanted));
            wants.resolutions.push(resolution);
        }
    }
    not_over(&paper.path, budget)?;
    Ok(wants)
}
