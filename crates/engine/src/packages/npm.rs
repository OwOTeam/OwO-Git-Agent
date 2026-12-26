//! `package-lock.json`, in versions 2 and 3 of its format.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};

use owo_git_domain::packages::npm::{Locked, list};
use owo_git_domain::packages::package_json::{Manifest, origin};
use owo_git_domain::packages::{Budget, List, Systems, Text};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use serde_json::value::RawValue;

use super::package_json::{Locks, MARKS, MOST_MARKS, ReadLock};
use super::{Paper, Room, line_at, not_over, unreadable, unsupported};

/// The fields that are needed. Everything else in the file is passed over.
#[derive(Deserialize)]
struct LockFile<'a> {
    #[serde(rename = "lockfileVersion", default, deserialize_with = "loose")]
    version: Option<u64>,
    /// The entries as they are written. Only one of them at a time is taken
    /// apart, as a file can have a million.
    #[serde(borrow)]
    packages: Option<BTreeMap<Cow<'a, str>, &'a RawValue>>,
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
    fn parts(&self) -> Option<HashSet<Text>> {
        let places = self.0.iter().map(|one| &one.place);
        let own = places.filter(|place| !place.contains("node_modules/"));
        Some(own.cloned().collect())
    }

    fn list(&self, manifests: &[Manifest], budget: &Budget) -> List {
        list(&self.0, manifests, budget)
    }
}

pub(super) fn read_lock(paper: &Paper, room: &mut Room, budget: &Budget) -> ReadLock {
    let text = room.text_of(paper, MARKS, MOST_MARKS, budget)?;
    let file: LockFile =
        serde_json::from_str(text).map_err(|error| unreadable(&paper.path, error.line()))?;
    // The first format had no number at the beginning.
    let version = file.version.unwrap_or(1);
    if !(2..=3).contains(&version) {
        let written_by = format!("npm, lockfileVersion {version}");
        return Err(unsupported(&paper.path, &written_by));
    }
    let packages = file.packages.ok_or_else(|| unreadable(&paper.path, 1))?;
    let shown = |text: Option<String>| text.map(|text| budget.text(&text));
    let mut locked = Vec::new();
    for (place, entry) in budget.each(packages) {
        let written = entry.get();
        let entry: Entry = serde_json::from_str(written).map_err(|_| {
            // It is a piece of the text, so this is how far it is from the start.
            let start = written.as_ptr() as usize - text.as_ptr() as usize;
            unreadable(&paper.path, line_at(text.as_bytes(), start))
        })?;
        budget.keeps(size_of::<Locked>());
        let systems = entry.os.iter().flatten().map(String::as_str);
        locked.push(Locked {
            place: budget.whole(&place),
            name: shown(entry.name),
            version: shown(entry.version),
            licence: shown(entry.license),
            link: entry.link == Some(true),
            dev: entry.dev == Some(true),
            script: entry.has_install_script == Some(true),
            origin: entry.resolved.as_deref().and_then(origin),
            systems: Systems::of_npm(systems).shared(),
        });
    }
    not_over(&paper.path, budget)?;
    Ok(Box::new(Npm(locked)))
}
