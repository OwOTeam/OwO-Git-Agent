//! `Cargo.toml` and `Cargo.lock`. Versions 1 to 4 of the lock file list the
//! packages in the same way.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use owo_git_domain::packages::cargo::{Locked, Manifest, Need, by_key, inherit, list};
use owo_git_domain::packages::{Ask, Budget, Kind, Systems, Text, Trouble};
use toml_edit::{Document, Item, TableLike, TomlError};

use super::allowance::Allowance;
use super::depth::is_tangled;
use super::{
    Draft, Found, Lock, MOST_IN_MANIFEST, Paper, Room, above, line_at, not_over, tangled, text_of,
    unreadable, unsupported,
};

/// Commas, brackets and equals signs. A project with 5,000 packages has about
/// 60,000.
const MARKS: &[u8] = b",[{=";
const MOST_MARKS: usize = 300_000;
/// A real one with 5,000 packages has about 2 MB.
const LARGEST_TOML: usize = 4_000_000;
const NEWEST_FORMAT: i64 = 4;

/// One manifest and, if it is beside it, the lock file.
pub(super) struct Part {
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

pub(super) fn drafts(mut parts: Vec<Part>, work: &mut Allowance) -> Vec<Draft> {
    let is_over = work.spend(|budget| {
        share(&mut parts, budget);
        budget.is_over()
    });
    let groups = groups(parts).into_iter();
    groups
        .map(|(root, inner)| draft(root, inner, is_over, work))
        .collect()
}

/// A manifest without a lock file belongs to the nearest one further up that
/// knows it, or to the nearest workspace. Otherwise it stands alone.
fn groups(parts: Vec<Part>) -> Vec<(Part, Vec<Part>)> {
    let (roots, others): (Vec<Part>, Vec<Part>) = parts.into_iter().partition(Part::is_root);
    let places = roots.iter().enumerate();
    let places: HashMap<String, usize> =
        places.map(|(at, root)| (root.folder.clone(), at)).collect();
    let known: Vec<Option<HashSet<Text>>> = roots.iter().map(parts_in_lock).collect();
    let mut groups: Vec<(Part, Vec<Part>)> =
        roots.into_iter().map(|root| (root, Vec::new())).collect();
    for part in others {
        let root = above(&part.folder, |folder| places.contains_key(folder));
        let at = root.and_then(|folder| places.get(folder).copied());
        let manifest = part.manifest.as_ref().ok();
        let name = manifest.and_then(|manifest| manifest.package.as_ref());
        let belongs = at.filter(|at| match (&known[*at], name) {
            (Some(known), Some(name)) => known.contains(name),
            // Nobody can tell, so the place decides.
            _ => true,
        });
        match belongs {
            Some(at) => groups[at].1.push(part),
            None => groups.push((part, Vec::new())),
        }
    }
    groups
}

/// Gives every part what it takes from its workspace.
fn share(parts: &mut [Part], budget: &Budget) {
    let shared: HashMap<String, Vec<Ask>> = parts
        .iter()
        .filter_map(|part| Some((part.folder.clone(), part.shared.clone()?)))
        .collect();
    let shared: HashMap<&str, HashMap<&str, &Ask>> = shared
        .iter()
        .map(|(folder, asks)| (folder.as_str(), by_key(asks, budget)))
        .collect();
    for part in parts {
        let own = shared
            .contains_key(part.folder.as_str())
            .then_some(part.folder.as_str());
        let from = own.or_else(|| above(&part.folder, |folder| shared.contains_key(folder)));
        let from = from.and_then(|folder| shared.get(folder));
        if let (Ok(manifest), Some(from)) = (&mut part.manifest, from) {
            inherit(&mut manifest.asks, from, budget);
        }
    }
}

/// The names of the parts of the project that a lock file has.
fn parts_in_lock(root: &Part) -> Option<HashSet<Text>> {
    let (_, locked) = root.lock.as_ref()?;
    let own = locked
        .as_ref()
        .ok()?
        .iter()
        .filter(|one| one.source.is_none());
    Some(own.map(|one| one.name.clone()).collect())
}

pub(super) fn read(found: Found, room: &mut Room, budget: &Budget) -> Part {
    let lock = found.locks.into_iter().next().map(|lock| match lock {
        Lock::Paper(_, paper) => {
            let locked = read_lock(&paper, room, budget);
            (paper.path, locked)
        }
        Lock::Other { path, manager } => {
            let trouble = unsupported(&path, manager);
            (path, Err(trouble))
        }
    });
    let (manifest, shared) = match read_manifest(&found.manifest, budget) {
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

fn draft(root: Part, inner: Vec<Part>, is_over: bool, work: &mut Allowance) -> Draft {
    let mut draft = Draft::new(Kind::Cargo, root.folder, vec![root.path]);
    if is_over {
        draft.troubles.push(tangled(&draft.files[0]));
    }
    let mut locked = Vec::new();
    if let Some((path, lock)) = root.lock {
        draft.has_lock = true;
        draft.files.push(path);
        match lock {
            Ok(found) => locked = found,
            Err(trouble) => draft.troubles.push(trouble),
        }
    }
    // Without this one, nobody knows what the project asks for itself.
    let readable = root.manifest.is_ok();
    let mut parts = vec![root.manifest];
    for part in inner {
        draft.files.push(part.path);
        parts.push(part.manifest);
    }
    let all = parts.len();
    let mut manifests = Vec::new();
    for part in parts {
        match part {
            Ok(manifest) => manifests.push(manifest),
            Err(trouble) => draft.troubles.push(trouble),
        }
    }
    let complete = manifests.len() == all;
    if readable {
        draft.fill(work, |budget| list(&locked, &manifests, complete, budget));
    }
    draft
}

fn parse<'a>(paper: &Paper, text: &'a str) -> Result<Document<&'a str>, Trouble> {
    if text.len() > LARGEST_TOML || is_tangled(text) {
        return Err(tangled(&paper.path));
    }
    Document::parse(text).map_err(|error: TomlError| {
        let place = error.span().map_or(0, |span| span.start);
        unreadable(&paper.path, line_at(text.as_bytes(), place))
    })
}

fn read_manifest(paper: &Paper, budget: &Budget) -> Result<(Manifest, Option<Vec<Ask>>), Trouble> {
    let document = parse(paper, text_of(paper, MARKS, MOST_IN_MANIFEST, budget)?)?;
    let file = document.as_table();
    let mut asks = Vec::new();
    let everywhere = Systems::default().shared();
    read_asks(file, &everywhere, &mut asks, budget);
    if let Some(targets) = table(file.get("target")) {
        for (condition, target) in targets.iter() {
            if let Some(target) = target.as_table_like() {
                // One condition can be about thousands of packages.
                let systems = Systems::of_cargo(condition).shared();
                read_asks(target, &systems, &mut asks, budget);
            }
        }
    }
    let package = table(file.get("package")).and_then(|about| text_in(about, "name"));
    let package = package.map(|name| budget.text(name));
    let shared = table(file.get("workspace")).map(|workspace| {
        let mut asks = Vec::new();
        read_asks(workspace, &everywhere, &mut asks, budget);
        asks
    });
    not_over(&paper.path, budget)?;
    Ok((Manifest { package, asks }, shared))
}

/// The tables of one manifest, or of one condition in it.
fn read_asks(from: &dyn TableLike, systems: &Arc<Systems>, asks: &mut Vec<Ask>, budget: &Budget) {
    let text = |from: &str| budget.text(from);
    for (field, dev) in [
        ("dependencies", false),
        ("build-dependencies", false),
        ("build_dependencies", false),
        ("dev-dependencies", true),
        ("dev_dependencies", true),
    ] {
        let wishes = table(from.get(field)).into_iter();
        for (key, item) in budget.each(wishes.flat_map(|table| table.iter())) {
            let mut ask = Ask {
                key: text(key),
                wanted: item.as_str().map(text),
                dev,
                systems: Arc::clone(systems),
                ..Ask::default()
            };
            if let Some(more) = item.as_table_like() {
                ask.wanted = text_in(more, "version").map(text);
                ask.package = text_in(more, "package").map(text);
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

fn text_in<'a>(table: &'a dyn TableLike, key: &str) -> Option<&'a str> {
    table.get(key).and_then(Item::as_str)
}

fn read_lock(paper: &Paper, room: &mut Room, budget: &Budget) -> Result<Vec<Locked>, Trouble> {
    let text = room.text_of(paper, MARKS, MOST_MARKS, budget)?;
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
    for entry in budget.each(entries) {
        // Without a name there is nothing to show, so the file is damaged.
        let line = entry.span().map_or(0, |span| span.start);
        let missing = || unreadable(&paper.path, line_at(text.as_bytes(), line));
        let needs = entry.get("dependencies").and_then(Item::as_array);
        let needs = needs.iter().flat_map(|needs| needs.iter());
        let version = text_in(entry, "version").ok_or_else(missing)?;
        locked.push(Locked {
            name: budget.text(text_in(entry, "name").ok_or_else(missing)?),
            version: budget.text(version),
            source: text_in(entry, "source").map(|source| budget.text(source)),
            needs: budget
                .each(needs.filter_map(|need| need.as_str()))
                .map(|need| Need::parse(need, budget))
                .collect(),
        });
    }
    not_over(&paper.path, budget)?;
    Ok(locked)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// One long text can stand for thousands of packages. With a copy for each
    /// of them, a file of one megabyte would take many gigabytes.
    #[test]
    fn long_texts_are_cut_and_shared() {
        let long = "x".repeat(5000);
        let manifest = format!(
            "[workspace.dependencies]\na = {{ version = \"{long}\", package = \"{long}\" }}\n\
             [target.'cfg(target_os = \"{long}\")'.dependencies]\n\
             a.workspace = true\nb = \"1\"\n"
        );
        let paper = Paper {
            path: "Cargo.toml".into(),
            bytes: Ok(manifest.into_bytes()),
        };
        let budget = Budget::default();
        let (mut manifest, shared) = read_manifest(&paper, &budget).unwrap();
        let shared = shared.unwrap();
        inherit(&mut manifest.asks, &by_key(&shared, &budget), &budget);
        let [a, b] = &manifest.asks[..] else {
            panic!("{manifest:?}");
        };
        assert!(Arc::ptr_eq(&a.systems, &b.systems));
        assert!(a.systems.only.iter().all(|name| name.len() < 100));
        for (one, other) in [
            (&a.wanted, &shared[0].wanted),
            (&a.package, &shared[0].package),
        ] {
            let (one, other) = (one.as_ref().unwrap(), other.as_ref().unwrap());
            assert!(one.is_shared_with(other) && one.len() < 400);
        }
    }
}
