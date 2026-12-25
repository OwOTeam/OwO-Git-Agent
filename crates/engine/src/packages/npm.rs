//! `package.json` and `package-lock.json`, in versions 2 and 3 of its format.

use std::collections::{BTreeMap, HashMap, HashSet};

use owo_git_domain::packages::files::below;
use owo_git_domain::packages::npm::{Locked, Manifest, ask, list, origin};
use owo_git_domain::packages::{Ask, Kind, Systems, Trouble};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use super::{Draft, Found, Lock, Paper, above, text_of, unreadable, unsupported};

/// Commas and brackets. A project with 10,000 packages has about 300,000.
const MARKS: &[u8] = b",{[";
const MOST_MARKS: usize = 2_000_000;

/// The fields that are needed. Everything else in the file is passed over.
#[derive(Deserialize)]
struct LockFile {
    #[serde(rename = "lockfileVersion", default, deserialize_with = "loose")]
    version: Option<u64>,
    packages: Option<BTreeMap<String, Entry>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    #[serde(default, deserialize_with = "loose")]
    name: Option<String>,
    #[serde(default, deserialize_with = "loose")]
    version: Option<String>,
    #[serde(default, deserialize_with = "loose")]
    resolved: Option<String>,
    #[serde(default, deserialize_with = "loose")]
    license: Option<String>,
    #[serde(default, deserialize_with = "loose")]
    link: Option<bool>,
    #[serde(default, deserialize_with = "loose")]
    dev: Option<bool>,
    #[serde(default, deserialize_with = "loose")]
    has_install_script: Option<bool>,
    #[serde(default, deserialize_with = "loose")]
    os: Option<Vec<String>>,
}

/// A field with an unusual value counts as missing. npm copies some of them
/// from the packages as they are, and one odd licence must not hide the rest.
fn loose<'de, D, T>(from: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let value = Value::deserialize(from)?;
    Ok(serde_json::from_value(value).ok())
}

/// One manifest and, if it is beside it, the lock file.
struct Part {
    folder: String,
    path: String,
    asks: Result<Vec<Ask>, Trouble>,
    lock: Option<(String, Result<Vec<Locked>, Trouble>)>,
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
    let known: Vec<Option<HashSet<String>>> = roots.iter().map(parts_in_lock).collect();
    let mut inner: Vec<Vec<Part>> = roots.iter().map(|_| Vec::new()).collect();
    let mut alone = Vec::new();
    for part in others {
        let root = above(&part.folder, |folder| places.contains_key(folder));
        let at = root.and_then(|folder| {
            let at = *places.get(folder)?;
            let place = below(folder, &part.folder)?;
            // If the lock file cannot be read, nobody can tell.
            let belongs = known[at].as_ref().is_none_or(|known| known.contains(place));
            belongs.then_some(at)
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

/// The folders of the project that a lock file names.
fn parts_in_lock(root: &Part) -> Option<HashSet<String>> {
    let (_, locked) = root.lock.as_ref()?;
    let places = locked.as_ref().ok()?.iter().map(|one| &one.place);
    Some(
        places
            .filter(|place| !place.contains("node_modules/"))
            .cloned()
            .collect(),
    )
}

fn read(found: Found) -> Part {
    let lock = found.lock.map(|lock| match lock {
        Lock::Paper(paper) => {
            let locked = read_lock(&paper);
            (paper.path, locked)
        }
        Lock::Other { path, manager } => {
            let trouble = unsupported(&path, manager);
            (path, Err(trouble))
        }
    });
    Part {
        folder: found.folder,
        asks: read_manifest(&found.manifest),
        path: found.manifest.path,
        lock,
    }
}

fn draft(root: Part, inner: Vec<Part>) -> Draft {
    let has_lock = root.lock.is_some();
    let mut files = vec![root.path];
    let mut troubles = Vec::new();
    let mut locked = Vec::new();
    if let Some((path, lock)) = root.lock {
        files.push(path);
        match lock {
            Ok(found) => locked = found,
            Err(trouble) => troubles.push(trouble),
        }
    }
    let mut manifests = Vec::new();
    // Without this one, nobody knows what the project asks for itself.
    let readable = root.asks.is_ok();
    let first = (root.folder.clone(), root.asks);
    let mut parts = vec![first];
    for part in inner {
        files.push(part.path);
        parts.push((part.folder, part.asks));
    }
    for (folder, asks) in parts {
        match asks {
            Ok(asks) => manifests.push(Manifest {
                folder: below(&root.folder, &folder).unwrap_or_default().to_owned(),
                asks,
            }),
            Err(trouble) => troubles.push(trouble),
        }
    }
    if !readable {
        locked.clear();
        manifests.clear();
    }
    Draft {
        kind: Kind::Npm,
        folder: root.folder,
        files,
        has_lock,
        list: list(locked, &manifests),
        troubles,
    }
}

fn read_manifest(paper: &Paper) -> Result<Vec<Ask>, Trouble> {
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
    let mut asks = Vec::new();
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
                asks.push(ask(name, version.as_str().unwrap_or_default(), dev));
            }
        }
    }
    Ok(asks)
}

fn read_lock(paper: &Paper) -> Result<Vec<Locked>, Trouble> {
    let text = text_of(paper, MARKS, MOST_MARKS)?;
    let file: LockFile =
        serde_json::from_str(text).map_err(|error| unreadable(&paper.path, error.line()))?;
    // The first format had no number at the beginning.
    let version = file.version.unwrap_or(1);
    if !(2..=3).contains(&version) {
        let written_by = format!("npm, lockfileVersion {version}");
        return Err(unsupported(&paper.path, &written_by));
    }
    let packages = file.packages.ok_or_else(|| unreadable(&paper.path, 1))?;
    let locked = packages.into_iter().map(|(place, entry)| Locked {
        place,
        name: entry.name,
        version: entry.version,
        licence: entry.license,
        link: entry.link == Some(true),
        dev: entry.dev == Some(true),
        script: entry.has_install_script == Some(true),
        origin: entry.resolved.as_deref().and_then(origin),
        systems: Systems::of_npm(&entry.os.unwrap_or_default()),
    });
    Ok(locked.collect())
}
