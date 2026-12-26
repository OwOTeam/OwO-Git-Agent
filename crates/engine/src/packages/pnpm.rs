//! `pnpm-lock.yaml`. Version 9 of the format is written by pnpm 9 to 12, and
//! version 6 by pnpm 8. See <https://pnpm.io/lockfile-format>.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use owo_git_domain::packages::files::follow;
use owo_git_domain::packages::package_json::{Manifest, ask, origin};
use owo_git_domain::packages::pnpm::{About, Importer, Locked, Wish, list, take_apart};
use owo_git_domain::packages::{Ask, Budget, List, Origin, Systems, Text, Trouble};

use super::package_json::{Locks, ReadLock};
use super::yaml::{self, MARKS, Yaml};
use super::{Paper, Room, not_over, unreadable, unsupported};

/// A project with 10,000 packages has about 150,000.
const MOST_MARKS: usize = 1_000_000;
/// pnpm still reads files with number 12, which look like number 9.
const FORMATS: [u32; 3] = [6, 9, 12];

#[derive(Default)]
struct Pnpm {
    locked: Vec<Locked>,
    importers: Vec<Importer>,
}

impl Locks for Pnpm {
    fn parts(&self) -> Option<HashSet<Text>> {
        let folders = self.importers.iter().map(|one| one.folder.clone());
        Some(folders.collect())
    }

    fn list(&self, manifests: &[Manifest], budget: &Budget) -> List {
        list(&self.locked, &self.importers, manifests, budget)
    }
}

pub(super) fn read_lock(paper: &Paper, room: &mut Room, budget: &Budget) -> ReadLock {
    Ok(Box::new(parse(paper, room, budget)?))
}

fn parse(paper: &Paper, room: &mut Room, budget: &Budget) -> Result<Pnpm, Trouble> {
    let text = room.text_of(paper, MARKS, MOST_MARKS, budget)?;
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
    let documents = yaml::read(paper, text, MOST_MARKS, budget)?;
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
        budget,
        found: Pnpm::default(),
    };
    reader.project(project);
    if let Some(before) = before {
        reader.settings(before);
    }
    not_over(&paper.path, budget)?;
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

/// What the parts of a project agreed on: lists by their name, and in each the
/// wishes by the name of the package. `catalog:` leads there. The names are not
/// put together to one key, as a very long one would be read for each package.
type Catalogs<'a> = HashMap<&'a str, HashMap<&'a str, Ask>>;

/// Both parts of the wish `name: wanted`, and the wish itself.
fn wish(name: &Text, about: &Yaml, dev: bool, budget: &Budget) -> Ask {
    let wanted = about.get("specifier").text();
    let wanted = wanted.map(Text::as_str).unwrap_or_default();
    budget.keeps(name.len() + wanted.len());
    ask(name, wanted, dev)
}

struct Reader<'a> {
    /// Version 6 writes `/react@19.2.0`.
    with_slash: bool,
    budget: &'a Budget,
    found: Pnpm,
}

impl Reader<'_> {
    fn key(&self, key: &Text) -> Text {
        match key.strip_prefix('/') {
            Some(rest) if self.with_slash => self.budget.whole(rest),
            _ => key.clone(),
        }
    }

    fn catalogs<'a>(&self, document: &'a Yaml) -> Catalogs<'a> {
        let lists = document.get("catalogs").entries().iter();
        let lists = lists.map(|(catalog, wishes)| {
            let wishes = wishes.entries().iter();
            let wishes = wishes.map(|(name, about)| {
                let wish = wish(name, about, false, self.budget);
                (name.as_str(), wish)
            });
            (catalog.as_str(), wishes.collect())
        });
        lists.collect()
    }

    /// As seen from the lock file. One outside of the project keeps its name,
    /// which nothing else has.
    fn folder(&self, folder: &Text) -> Text {
        match follow("", folder) {
            Some(inside) => self.budget.whole(&inside),
            None => folder.clone(),
        }
    }

    fn project(&mut self, document: &Yaml) {
        let importers = document.get("importers").entries();
        let catalogs = self.catalogs(document);
        for (folder, wishes) in importers {
            let folder = self.folder(folder);
            let wishes = self.wishes(wishes, &catalogs);
            self.found.importers.push(Importer { folder, wishes });
        }
        // Version 6 does without them if the project has only one part.
        if importers.is_empty() {
            let wishes = self.wishes(document, &catalogs);
            let folder = Text::default();
            self.found.importers.push(Importer { folder, wishes });
        }
        self.entries(document, false);
    }

    /// Packages with settings for pnpm. The project asks for them as well, but
    /// not in a manifest.
    fn settings(&mut self, document: &Yaml) {
        let mut wishes = Vec::new();
        let catalogs = self.catalogs(document);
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
                folder: Text::default(),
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
            let catalog = about.get("specifier").text();
            let catalog = catalog.and_then(|wanted| wanted.strip_prefix("catalog:"));
            let shared = catalog.and_then(|catalog| match catalog {
                "" => catalogs.get("default")?.get(name.as_str()),
                other => catalogs.get(other)?.get(name.as_str()),
            });
            // A copy of what is shared takes no more memory than a few pointers.
            let ask = match shared {
                Some(shared) => Ask {
                    dev,
                    ..shared.clone()
                },
                None => wish(name, about, dev, self.budget),
            };
            wishes.push(Wish {
                ask,
                chosen: self.key(chosen),
                in_settings: false,
            });
        }
    }

    /// Since version 9, what a package needs is apart from what it is, because
    /// it can differ from one place to the other.
    fn entries(&mut self, document: &Yaml, aside: bool) {
        let packages = document.get("packages").entries();
        let mut abouts: HashMap<Text, Arc<About>> = HashMap::new();
        for (key, entry) in packages {
            let key = self.key(key);
            let about = Arc::new(self.about(&key, entry));
            abouts.insert(key, about);
        }
        // What the project uses itself is not only there for pnpm.
        let mut known: HashSet<Text> = HashSet::new();
        if aside {
            known.extend(self.found.locked.iter().map(|one| one.key.clone()));
        }
        let mut snapshots = document.get("snapshots").entries();
        if snapshots.is_empty() {
            snapshots = packages;
        }
        for (key, snapshot) in snapshots {
            let key = self.key(key);
            if known.contains(&key) {
                continue;
            }
            self.budget.keeps(size_of::<Locked>() + size_of::<About>());
            let short = key.split('(').next().unwrap_or(&key);
            let found = abouts.get(&key).or_else(|| abouts.get(short)).cloned();
            let locked = Locked {
                about: found.unwrap_or_else(|| Arc::new(self.about(&key, snapshot))),
                needs: self.needs(snapshot),
                aside,
                key,
            };
            self.found.locked.push(locked);
        }
    }

    fn needs(&self, snapshot: &Yaml) -> Vec<(Text, Text)> {
        let mut needs = Vec::new();
        for field in ["dependencies", "optionalDependencies"] {
            for (name, chosen) in snapshot.get(field).entries() {
                if let Some(chosen) = chosen.text() {
                    needs.push((name.clone(), self.key(chosen)));
                }
            }
        }
        needs
    }

    fn about(&self, key: &str, entry: &Yaml) -> About {
        let (name, version) = take_apart(key);
        let written = |field: &str| entry.get(field).text().map(Text::as_str);
        let resolution = entry.get("resolution");
        let systems = entry.get("os").texts().map(Text::as_str);
        let folder = resolution.get("directory").text();
        About {
            name: self.budget.text(written("name").unwrap_or(name)),
            version: written("version")
                .or(version)
                .map(|version| self.budget.text(version)),
            origin: origin_of(resolution),
            // Version 9 does not say it any more.
            script: entry.get("requiresBuild").is("true").then_some(true),
            systems: Systems::of_npm(systems).shared(),
            // For the copy of a folder that is on this computer.
            folder: folder.map(|folder| self.folder(folder)),
        }
    }
}

fn origin_of(resolution: &Yaml) -> Option<Origin> {
    if resolution.get("type").is("git") || resolution.get("gitHosted").is("true") {
        return Some(Origin::Git);
    }
    match resolution.get("tarball").text() {
        Some(address) => origin(address),
        // Only the usual place needs no address.
        None => resolution.get("integrity").text().map(|_| Origin::Registry),
    }
}

#[cfg(test)]
mod tests;
