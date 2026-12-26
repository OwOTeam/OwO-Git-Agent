//! `pubspec.yaml` and `pubspec.lock`, for Dart and Flutter.
//! See <https://dart.dev/tools/pub/dependencies>.

use std::collections::HashMap;

use owo_git_domain::packages::dart::{Locked, Manifest, Parts, Reason, list};
use owo_git_domain::packages::files::below;
use owo_git_domain::packages::package_json::is_part;
use owo_git_domain::packages::{Ask, Kind, List, Origin, Trouble, text};

use super::yaml::{self, MARKS, Yaml};
use super::{Draft, Found, Lock, Paper, Room, above, text_of, unreadable, unsupported};

/// A project with 500 packages has about 4,000.
const MOST_MARKS: usize = 300_000;
/// Parts of a workspace that are looked for. More are never read.
const MOST_PARTS: usize = 500;

/// One manifest and, if it is beside it, the lock file.
pub(super) struct Part {
    folder: String,
    path: String,
    /// It shares the lock file of the workspace around it.
    is_inner: bool,
    /// The folders of the parts of its workspace, or patterns for them. `None`
    /// if no others can belong to it.
    workspace: Option<Vec<String>>,
    manifest: Result<Manifest, Trouble>,
    lock: Option<(String, Result<Vec<Locked>, Trouble>)>,
}

/// The parts of a workspace say so themselves, with `resolution: workspace`.
/// They belong to the nearest one further up. Every other manifest stands alone.
pub(super) fn drafts(parts: Vec<Part>) -> Vec<Draft> {
    let parts = parts.into_iter();
    let (inner, roots): (Vec<Part>, Vec<Part>) = parts.partition(|part| part.is_inner);
    let mut groups: Vec<(Part, Vec<Part>)> =
        roots.into_iter().map(|part| (part, Vec::new())).collect();
    let workspaces = groups.iter().enumerate();
    let workspaces = workspaces.filter(|(_, (root, _))| root.workspace.is_some());
    let workspaces: HashMap<String, usize> = workspaces
        .map(|(at, (root, _))| (root.folder.clone(), at))
        .collect();
    for part in inner {
        let root = above(&part.folder, |folder| workspaces.contains_key(folder));
        match root.and_then(|folder| workspaces.get(folder)) {
            Some(at) => groups[*at].1.push(part),
            None => groups.push((part, Vec::new())),
        }
    }
    let drafts = groups.into_iter().map(|(root, inner)| draft(root, inner));
    drafts.collect()
}

pub(super) fn read(found: Found, room: &mut Room) -> Part {
    let lock = found.locks.into_iter().next().map(|lock| match lock {
        Lock::Paper(_, paper) => {
            let locked = read_lock(&paper, room);
            (paper.path, locked)
        }
        Lock::Other { path, manager } => {
            let trouble = unsupported(&path, manager);
            (path, Err(trouble))
        }
    });
    let mut part = Part {
        folder: found.folder,
        is_inner: false,
        workspace: None,
        manifest: Ok(Manifest::default()),
        path: found.manifest.path.clone(),
        lock,
    };
    let text = text_of(&found.manifest, MARKS, MOST_MARKS);
    match text.and_then(|text| read_yaml(&found.manifest, text)) {
        Ok(file) => {
            part.is_inner = file.get("resolution").text() == Some("workspace");
            let workspace = file.get("workspace");
            part.workspace = (*workspace != Yaml::Nothing).then(|| workspace.texts());
            part.manifest = Ok(manifest(&file));
        }
        Err(trouble) => part.manifest = Err(trouble),
    }
    part
}

/// Whether every part that a workspace names was found. An inner part can have
/// parts of its own.
fn has_all(root: &Part, inner: &[Part]) -> bool {
    let owners = std::iter::once(root).chain(inner);
    let wanted = owners.flat_map(|owner| {
        let patterns = owner.workspace.iter().flatten();
        patterns.map(|pattern| (owner.folder.as_str(), pattern))
    });
    let wanted: Vec<(&str, &String)> = wanted.take(MOST_PARTS + 1).collect();
    let is_there = |(folder, pattern): &(&str, &String)| {
        inner.iter().any(|part| {
            let place = below(folder, &part.folder);
            place.is_some_and(|place| is_part(std::slice::from_ref(*pattern), place))
        })
    };
    wanted.len() <= MOST_PARTS && wanted.iter().all(is_there)
}

fn draft(root: Part, inner: Vec<Part>) -> Draft {
    let has_lock = root.lock.is_some();
    let is_alone = root.workspace.is_none() && inner.is_empty();
    let complete = has_all(&root, &inner);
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
    // Without this one, nobody knows what the project asks for itself.
    let readable = root.manifest.is_ok();
    let mut manifests = Vec::new();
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
    let parts = if is_alone {
        Parts::One
    } else {
        Parts::Workspace {
            complete: complete && manifests.len() == all,
        }
    };
    let list = if readable {
        list(&locked, &manifests, parts)
    } else {
        List::default()
    };
    Draft {
        kind: Kind::Dart,
        folder: root.folder,
        files,
        has_lock,
        list,
        troubles,
    }
}

/// The only document of a file. Empty files count as `Nothing`.
fn read_yaml(paper: &Paper, text: &str) -> Result<Yaml, Trouble> {
    let mut documents = yaml::read(paper, text, MOST_MARKS)?;
    match (documents.pop(), documents.len()) {
        (None, _) => Ok(Yaml::Nothing),
        (Some(file @ (Yaml::Map(_) | Yaml::Nothing)), 0) => Ok(file),
        _ => Err(unreadable(&paper.path, 1)),
    }
}

fn manifest(file: &Yaml) -> Manifest {
    let mut asks = Vec::new();
    for (field, dev) in [("dependencies", false), ("dev_dependencies", true)] {
        let wanted = file.get(field).entries().iter();
        asks.extend(wanted.map(|(name, about)| ask(name, about, dev)));
    }
    Manifest {
        name: file.get("name").text().map(str::to_owned),
        asks,
    }
}

/// `http: ^1.6.0`, or a table that says where the package is.
fn ask(name: &str, about: &Yaml, dev: bool) -> Ask {
    let wanted = about.text().or_else(|| about.get("version").text());
    // An address does not belong here. It could hold a password.
    let wanted = wanted.filter(|wanted| !wanted.is_empty() && !wanted.contains([':', '/']));
    Ask {
        key: text(name),
        wanted: wanted.map(text),
        dev,
        own: *about.get("path") != Yaml::Nothing,
        sdk: *about.get("sdk") != Yaml::Nothing,
        ..Ask::default()
    }
}

fn read_lock(paper: &Paper, room: &mut Room) -> Result<Vec<Locked>, Trouble> {
    let file = read_yaml(paper, room.text_of(paper, MARKS, MOST_MARKS)?)?;
    let packages = file.get("packages").entries().iter();
    let locked = packages.map(|(name, about)| {
        let source = about.get("source").text();
        // Dart writes 0.0.0 for what comes with it.
        let version = about.get("version").text();
        let version = version.filter(|_| source != Some("sdk"));
        Locked {
            name: name.clone(),
            version: version.map(str::to_owned),
            reason: about.get("dependency").text().and_then(Reason::parse),
            origin: match source {
                Some("hosted") => Some(Origin::Registry),
                Some("git") => Some(Origin::Git),
                Some("sdk") => Some(Origin::Sdk),
                _ => None,
            },
            own: source == Some("path"),
        }
    });
    Ok(locked.collect())
}
