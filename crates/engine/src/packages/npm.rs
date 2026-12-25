//! `package-lock.json`, in versions 2 and 3 of its format.

use std::collections::{BTreeMap, HashSet};

use owo_git_domain::packages::npm::{Locked, list};
use owo_git_domain::packages::package_json::{Manifest, origin};
use owo_git_domain::packages::{List, Systems, Trouble};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use super::package_json::{Locks, MARKS, MOST_MARKS};
use super::{Paper, text_of, unreadable, unsupported};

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

struct Npm(Vec<Locked>);

impl Locks for Npm {
    fn parts(&self) -> Option<HashSet<String>> {
        let places = self.0.iter().map(|one| &one.place);
        let own = places.filter(|place| !place.contains("node_modules/"));
        Some(own.cloned().collect())
    }

    fn list(self: Box<Self>, manifests: &[Manifest]) -> List {
        list(self.0, manifests)
    }
}

pub(super) fn read_lock(paper: &Paper) -> Result<Box<dyn Locks>, Trouble> {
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
    Ok(Box::new(Npm(locked.collect())))
}
