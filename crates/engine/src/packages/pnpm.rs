//! `pnpm-lock.yaml`. Version 9 of the format is written by pnpm 9 to 12, and
//! version 6 by pnpm 8. See <https://pnpm.io/lockfile-format>.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use owo_git_domain::packages::files::follow;
use owo_git_domain::packages::package_json::{Manifest, ask, origin};
use owo_git_domain::packages::pnpm::{About, Importer, Locked, Wish, list, take_apart};
use owo_git_domain::packages::{Ask, List, Origin, Systems, Trouble, cut};

use super::package_json::{Locks, ReadLock};
use super::yaml::{self, MARKS, Yaml};
use super::{Paper, Room, unreadable, unsupported};

/// A project with 10,000 packages has about 100,000.
const MOST_MARKS: usize = 600_000;
/// pnpm still reads files with number 12, which look like number 9.
const FORMATS: [u32; 3] = [6, 9, 12];

#[derive(Default)]
struct Pnpm {
    locked: Vec<Locked>,
    importers: Vec<Importer>,
}

impl Locks for Pnpm {
    fn parts(&self) -> Option<HashSet<String>> {
        let folders = self.importers.iter().map(|one| one.folder.clone());
        Some(folders.collect())
    }

    fn list(self: Box<Self>, manifests: &[Manifest]) -> List {
        list(&self.locked, &self.importers, manifests)
    }
}

pub(super) fn read_lock(paper: &Paper, room: &mut Room) -> ReadLock {
    Ok(Box::new(parse(paper, room)?))
}

fn parse(paper: &Paper, room: &mut Room) -> Result<Pnpm, Trouble> {
    let text = room.text_of(paper, MARKS, MOST_MARKS)?;
    let format = format_of(text);
    let major: Option<u32> = format
        .split('.')
        .next()
        .and_then(|number| number.parse().ok());
    // Looked at first, as newer formats may be no YAML of this kind.
    if major.is_some_and(|major| !FORMATS.contains(&major)) {
        let written_by = format!("pnpm, lockfileVersion {format}");
        return Err(unsupported(&paper.path, &written_by));
    }
    // The last document is about the project. pnpm 11 and 12 may put one about
    // themselves before it, but never more.
    let documents = yaml::read(paper, text, MOST_MARKS)?;
    let (before, project) = match &documents[..] {
        [] => return Ok(Pnpm::default()),
        [project] => (None, project),
        [before, project] => (Some(before), project),
        _ => return Err(unreadable(&paper.path, 1)),
    };
    if major.is_none() || project.entries().is_empty() {
        return Err(unreadable(&paper.path, 1));
    }
    let mut reader = Reader {
        with_slash: major == Some(6),
        ..Reader::default()
    };
    reader.project(project);
    if let Some(before) = before {
        reader.settings(before);
    }
    Ok(reader.found)
}

/// The number in the last document, such as `9.0`. Empty if there is none.
fn format_of(text: &str) -> String {
    let last = text.rfind("\n---").map_or(text, |at| &text[at..]);
    let Some((_, rest)) = last.split_once("lockfileVersion") else {
        return String::new();
    };
    let rest = rest.trim_start_matches(['"', '\'', ':', ' ']);
    let number = rest.chars().take(10);
    number
        .take_while(|sign| sign.is_ascii_digit() || *sign == '.')
        .collect()
}

/// What the parts of a project agreed on, by the name of the list that it is in
/// and the name of the package. `catalog:` leads there.
type Catalogs<'a> = HashMap<(&'a str, &'a str), Ask>;

fn catalogs(document: &Yaml) -> Catalogs<'_> {
    let mut catalogs = HashMap::new();
    for (catalog, wishes) in document.get("catalogs").entries() {
        for (name, about) in wishes.entries() {
            let wanted = about.get("specifier").text().unwrap_or_default();
            catalogs.insert((catalog.as_str(), name.as_str()), ask(name, wanted, false));
        }
    }
    catalogs
}

#[derive(Default)]
struct Reader {
    /// Version 6 writes `/react@19.2.0`.
    with_slash: bool,
    found: Pnpm,
}

impl Reader {
    fn key<'a>(&self, key: &'a str) -> &'a str {
        match key.strip_prefix('/') {
            Some(rest) if self.with_slash => rest,
            _ => key,
        }
    }

    fn project(&mut self, document: &Yaml) {
        let importers = document.get("importers").entries();
        let catalogs = catalogs(document);
        for (folder, wishes) in importers {
            // A folder outside of the project has a name that nothing else has.
            let folder = follow("", folder).unwrap_or_else(|| folder.clone());
            let wishes = self.wishes(wishes, &catalogs);
            self.found.importers.push(Importer { folder, wishes });
        }
        // Version 6 does without them if the project has only one part.
        if importers.is_empty() {
            let wishes = self.wishes(document, &catalogs);
            let folder = String::new();
            self.found.importers.push(Importer { folder, wishes });
        }
        self.entries(document, false);
    }

    /// Packages with settings for pnpm. The project asks for them as well, but
    /// not in a manifest.
    fn settings(&mut self, document: &Yaml) {
        let mut wishes = Vec::new();
        let catalogs = catalogs(document);
        for (_, importer) in document.get("importers").entries() {
            let from = importer.get("configDependencies");
            self.add_wishes(from, false, &catalogs, &mut wishes);
        }
        if wishes.is_empty() {
            return;
        }
        for wish in &mut wishes {
            wish.in_settings = true;
        }
        let root = self
            .found
            .importers
            .iter_mut()
            .find(|one| one.folder.is_empty());
        match root {
            Some(root) => root.wishes.extend(wishes),
            None => self.found.importers.push(Importer {
                folder: String::new(),
                wishes,
            }),
        }
        self.entries(document, true);
    }

    fn wishes(&self, from: &Yaml, catalogs: &Catalogs) -> Vec<Wish> {
        let mut wishes = Vec::new();
        for (field, dev) in [
            ("dependencies", false),
            ("optionalDependencies", false),
            ("devDependencies", true),
        ] {
            self.add_wishes(from.get(field), dev, catalogs, &mut wishes);
        }
        wishes
    }

    fn add_wishes(&self, from: &Yaml, dev: bool, catalogs: &Catalogs, wishes: &mut Vec<Wish>) {
        for (name, about) in from.entries() {
            let Some(chosen) = about.get("version").text() else {
                continue;
            };
            let wanted = about.get("specifier").text().unwrap_or_default();
            let shared = wanted.strip_prefix("catalog:").and_then(|catalog| {
                let catalog = if catalog.is_empty() {
                    "default"
                } else {
                    catalog
                };
                catalogs.get(&(catalog, name.as_str()))
            });
            // A copy of what is shared takes no more memory than a few pointers.
            let ask = match shared {
                Some(shared) => Ask {
                    dev,
                    ..shared.clone()
                },
                None => ask(name, wanted, dev),
            };
            wishes.push(Wish {
                ask,
                chosen: self.key(chosen).to_owned(),
                in_settings: false,
            });
        }
    }

    /// Since version 9, what a package needs is apart from what it is, because
    /// it can differ from one place to the other.
    fn entries(&mut self, document: &Yaml, aside: bool) {
        let packages = document.get("packages").entries();
        let mut abouts: HashMap<&str, Arc<About>> = HashMap::new();
        for (key, entry) in packages {
            let key = self.key(key);
            abouts.insert(key, Arc::new(about(key, entry)));
        }
        // What the project uses itself is not only there for pnpm.
        let mut known: HashSet<String> = HashSet::new();
        if aside {
            known.extend(self.found.locked.iter().map(|one| one.key.clone()));
        }
        let mut snapshots = document.get("snapshots").entries();
        if snapshots.is_empty() {
            snapshots = packages;
        }
        for (key, snapshot) in snapshots {
            let key = self.key(key);
            if known.contains(key) {
                continue;
            }
            let short = key.split('(').next().unwrap_or(key);
            let found = abouts.get(key).or_else(|| abouts.get(short)).cloned();
            let locked = Locked {
                key: key.to_owned(),
                about: found.unwrap_or_else(|| Arc::new(about(key, snapshot))),
                needs: self.needs(snapshot),
                aside,
            };
            self.found.locked.push(locked);
        }
    }

    fn needs(&self, snapshot: &Yaml) -> Vec<(String, String)> {
        let mut needs = Vec::new();
        for field in ["dependencies", "optionalDependencies"] {
            for (name, chosen) in snapshot.get(field).entries() {
                if let Some(chosen) = chosen.text() {
                    needs.push((name.clone(), self.key(chosen).to_owned()));
                }
            }
        }
        needs
    }
}

fn about(key: &str, entry: &Yaml) -> About {
    let (name, version) = take_apart(key);
    let name = entry.get("name").text().unwrap_or(name);
    let version = entry.get("version").text().or(version);
    let resolution = entry.get("resolution");
    About {
        name: cut(name).to_owned(),
        version: version.map(|version| cut(version).to_owned()),
        origin: origin_of(resolution),
        // Version 9 does not say it any more.
        script: (entry.get("requiresBuild").text() == Some("true")).then_some(true),
        systems: Systems::of_npm(&entry.get("os").texts()),
        folder: folder_of(resolution),
    }
}

fn origin_of(resolution: &Yaml) -> Option<Origin> {
    let is_git = resolution.get("type").text() == Some("git")
        || resolution.get("gitHosted").text() == Some("true");
    if is_git {
        return Some(Origin::Git);
    }
    match resolution.get("tarball").text() {
        Some(address) => origin(address),
        // Only the usual place needs no address.
        None => resolution.get("integrity").text().map(|_| Origin::Registry),
    }
}

/// For the copy of a folder that is on this computer.
fn folder_of(resolution: &Yaml) -> Option<String> {
    let folder = resolution.get("directory").text()?;
    let folder = follow("", folder).unwrap_or_else(|| folder.to_owned());
    Some(cut(&folder).to_owned())
}

#[cfg(test)]
mod tests;
