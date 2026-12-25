//! `Cargo.toml` and `Cargo.lock`. Versions 1 to 4 of the lock file list the
//! packages in the same way.

use std::collections::{HashMap, HashSet};

use owo_git_domain::packages::cargo::{Locked, Manifest, Need, inherit, list};
use owo_git_domain::packages::{Ask, Kind, Systems, Trouble};
use toml_edit::{Document, Item, TableLike, TomlError};

use super::depth::is_too_deep;
use super::{Draft, Found, Lock, Paper, above, line_at, text_of, unreadable, unsupported};

/// Commas, brackets and equals signs. A project with 5,000 packages has about
/// 60,000.
const MARKS: &[u8] = b",[{=";
const MOST_MARKS: usize = 300_000;
const NEWEST_FORMAT: i64 = 4;

/// One manifest and, if it is beside it, the lock file.
struct Part {
    folder: String,
    path: String,
    manifest: Result<Manifest, Trouble>,
    /// What the parts of a workspace share. `None` for no workspace.
    shared: Option<Vec<Ask>>,
    lock: Option<(String, Result<Vec<Locked>, Trouble>)>,
}

impl Part {
    /// Others can belong to it.
    fn is_root(&self) -> bool {
        self.lock.is_some() || self.shared.is_some()
    }
}

/// A manifest without a lock file belongs to the nearest one further up that
/// knows it, or to the nearest workspace. Otherwise it stands alone.
pub(super) fn drafts(found: Vec<Found>) -> Vec<Draft> {
    let mut parts: Vec<Part> = found.into_iter().map(read).collect();
    share(&mut parts);
    let (roots, others): (Vec<Part>, Vec<Part>) = parts.into_iter().partition(Part::is_root);
    let places = roots.iter().enumerate();
    let places: HashMap<String, usize> =
        places.map(|(at, root)| (root.folder.clone(), at)).collect();
    let known: Vec<Option<HashSet<String>>> = roots.iter().map(parts_in_lock).collect();
    let mut inner: Vec<Vec<Part>> = roots.iter().map(|_| Vec::new()).collect();
    let mut alone = Vec::new();
    for part in others {
        let root = above(&part.folder, |folder| places.contains_key(folder));
        let at = root.and_then(|folder| places.get(folder).copied());
        let name = part
            .manifest
            .as_ref()
            .ok()
            .and_then(|one| one.package.as_ref());
        let belongs = at.filter(|at| match (&known[*at], name) {
            (Some(known), Some(name)) => known.contains(name),
            // Nobody can tell, so the place decides.
            _ => true,
        });
        match belongs {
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

/// Gives every part what it takes from its workspace.
fn share(parts: &mut [Part]) {
    let shared: HashMap<String, Vec<Ask>> = parts
        .iter()
        .filter_map(|part| Some((part.folder.clone(), part.shared.clone()?)))
        .collect();
    for part in parts {
        let own = shared
            .contains_key(&part.folder)
            .then_some(part.folder.as_str());
        let from = own.or_else(|| above(&part.folder, |folder| shared.contains_key(folder)));
        let from = from.and_then(|folder| shared.get(folder));
        if let (Ok(manifest), Some(from)) = (&mut part.manifest, from) {
            inherit(&mut manifest.asks, from);
        }
    }
}

/// The names of the parts of the project that a lock file has.
fn parts_in_lock(root: &Part) -> Option<HashSet<String>> {
    let (_, locked) = root.lock.as_ref()?;
    let own = locked
        .as_ref()
        .ok()?
        .iter()
        .filter(|one| one.source.is_none());
    Some(own.map(|one| one.name.clone()).collect())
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
    let (manifest, shared) = match read_manifest(&found.manifest) {
        Ok((manifest, shared)) => (Ok(manifest), shared),
        Err(trouble) => (Err(trouble), None),
    };
    Part {
        folder: found.folder,
        path: found.manifest.path,
        manifest,
        shared,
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
    let readable = root.manifest.is_ok();
    let mut parts = vec![root.manifest];
    for part in inner {
        files.push(part.path);
        parts.push(part.manifest);
    }
    let all = parts.len();
    for part in parts {
        match part {
            Ok(manifest) => manifests.push(manifest),
            Err(trouble) => troubles.push(trouble),
        }
    }
    let complete = manifests.len() == all;
    if !readable {
        locked.clear();
        manifests.clear();
    }
    Draft {
        kind: Kind::Cargo,
        folder: root.folder,
        files,
        has_lock,
        list: list(&locked, &manifests, complete),
        troubles,
    }
}

fn parse<'a>(paper: &Paper, text: &'a str) -> Result<Document<&'a str>, Trouble> {
    if is_too_deep(text) {
        return Err(unreadable(&paper.path, 1));
    }
    Document::parse(text).map_err(|error: TomlError| {
        let place = error.span().map_or(0, |span| span.start);
        unreadable(&paper.path, line_at(text.as_bytes(), place))
    })
}

fn read_manifest(paper: &Paper) -> Result<(Manifest, Option<Vec<Ask>>), Trouble> {
    let text = text_of(paper, MARKS, MOST_MARKS)?;
    let document = parse(paper, text)?;
    let file = document.as_table();
    let mut asks = Vec::new();
    read_asks(file, &Systems::default(), &mut asks);
    if let Some(targets) = table(file.get("target")) {
        for (condition, target) in targets.iter() {
            if let Some(target) = target.as_table_like() {
                read_asks(target, &Systems::of_cargo(condition), &mut asks);
            }
        }
    }
    let package = table(file.get("package")).and_then(|about| text_in(about, "name"));
    let shared = table(file.get("workspace")).map(|workspace| {
        let mut asks = Vec::new();
        read_asks(workspace, &Systems::default(), &mut asks);
        asks
    });
    Ok((Manifest { package, asks }, shared))
}

/// The tables of one manifest, or of one condition in it.
fn read_asks(from: &dyn TableLike, systems: &Systems, asks: &mut Vec<Ask>) {
    for (field, dev) in [
        ("dependencies", false),
        ("build-dependencies", false),
        ("build_dependencies", false),
        ("dev-dependencies", true),
        ("dev_dependencies", true),
    ] {
        for (key, item) in table(from.get(field)).iter().flat_map(|table| table.iter()) {
            let mut ask = Ask {
                key: key.to_owned(),
                wanted: item.as_str().map(str::to_owned),
                dev,
                systems: systems.clone(),
                ..Ask::default()
            };
            if let Some(more) = item.as_table_like() {
                ask.wanted = text_in(more, "version");
                ask.package = text_in(more, "package");
                ask.own = more.contains_key("path");
                ask.inherits = more.get("workspace").and_then(Item::as_bool) == Some(true);
            }
            asks.push(ask);
        }
    }
}

fn table(item: Option<&Item>) -> Option<&dyn TableLike> {
    item.and_then(Item::as_table_like)
}

fn text_in(table: &dyn TableLike, key: &str) -> Option<String> {
    table.get(key).and_then(Item::as_str).map(str::to_owned)
}

fn read_lock(paper: &Paper) -> Result<Vec<Locked>, Trouble> {
    let text = text_of(paper, MARKS, MOST_MARKS)?;
    let document = parse(paper, text)?;
    let version = document.get("version").and_then(Item::as_integer);
    if let Some(version) = version.filter(|version| *version > NEWEST_FORMAT) {
        let written_by = format!("Cargo, version {version}");
        return Err(unsupported(&paper.path, &written_by));
    }
    let Some(entries) = document.get("package") else {
        // A project without any package has an empty list.
        return Ok(Vec::new());
    };
    let entries = entries
        .as_array_of_tables()
        .ok_or_else(|| unreadable(&paper.path, 1))?;
    let mut locked = Vec::new();
    for entry in entries {
        // Without a name there is nothing to show, so the file is damaged.
        let line = entry.span().map_or(0, |span| span.start);
        let missing = || unreadable(&paper.path, line_at(text.as_bytes(), line));
        let needs = entry.get("dependencies").and_then(Item::as_array);
        let needs = needs.iter().flat_map(|needs| needs.iter());
        locked.push(Locked {
            name: text_in(entry, "name").ok_or_else(missing)?,
            version: text_in(entry, "version").ok_or_else(missing)?,
            source: text_in(entry, "source"),
            needs: needs
                .filter_map(|need| need.as_str())
                .map(Need::parse)
                .collect(),
        });
    }
    Ok(locked)
}
