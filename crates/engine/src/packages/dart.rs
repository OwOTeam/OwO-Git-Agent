//! `pubspec.yaml` and `pubspec.lock`, for Dart and Flutter.
//! See <https://dart.dev/tools/pub/dependencies>.

use std::collections::HashMap;

use owo_git_domain::packages::dart::{Locked, Manifest, Parts, Reason, list};
use owo_git_domain::packages::files::below;
use owo_git_domain::packages::package_json::is_part;
use owo_git_domain::packages::{Ask, Budget, Kind, Origin, Text, Trouble};

use super::allowance::Allowance;
use super::yaml::{self, MARKS, Yaml};
use super::{
    Draft, Found, Lock, MOST_IN_MANIFEST, Paper, Room, above, not_over, text_of, unreadable,
    unsupported,
};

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
    workspace: Option<Vec<Text>>,
    manifest: Result<Manifest, Trouble>,
    lock: Option<(String, Result<Vec<Locked>, Trouble>)>,
}

/// The parts of a workspace say so themselves, with `resolution: workspace`.
/// They belong to the nearest one further up. Every other manifest stands alone.
pub(super) fn drafts(parts: Vec<Part>, work: &mut Allowance) -> Vec<Draft> {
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
    let groups = groups.into_iter();
    groups
        .map(|(root, inner)| draft(root, inner, work))
        .collect()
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
    let mut part = Part {
        folder: found.folder,
        is_inner: false,
        workspace: None,
        manifest: Ok(Manifest::default()),
        path: found.manifest.path.clone(),
        lock,
    };
    let paper = &found.manifest;
    let text = text_of(paper, MARKS, MOST_IN_MANIFEST, budget);
    match text.and_then(|text| read_yaml(paper, text, MOST_IN_MANIFEST, budget)) {
        Ok(file) => {
            part.is_inner = file.get("resolution").is("workspace");
            let workspace = file.get("workspace");
            let folders = || workspace.texts().cloned().collect();
            part.workspace = (*workspace != Yaml::Nothing).then(folders);
            let manifest = manifest(&file, budget);
            part.manifest = not_over(&paper.path, budget).map(|()| manifest);
        }
        Err(trouble) => part.manifest = Err(trouble),
    }
    part
}

/// Whether every part that a workspace names was found. An inner part can have
/// parts of its own.
fn has_all(root: (&str, &[Text]), inner: &[(String, Vec<Text>)], budget: &Budget) -> bool {
    let others = inner
        .iter()
        .map(|(folder, patterns)| (folder.as_str(), patterns.as_slice()));
    let owners = std::iter::once(root).chain(others);
    let wanted =
        owners.flat_map(|(folder, patterns)| patterns.iter().map(move |one| (folder, one)));
    let wanted: Vec<(&str, &Text)> = wanted.take(MOST_PARTS + 1).collect();
    let is_there = |(folder, pattern): &(&str, &Text)| {
        budget.each(inner).any(|(inner, _)| {
            // As much of both as is the same is compared.
            budget.spend(folder.len().min(inner.len()));
            let place = below(folder, inner);
            place.is_some_and(|place| is_part(std::slice::from_ref(*pattern), place, budget))
        })
    };
    wanted.len() <= MOST_PARTS && budget.each(&wanted).all(is_there)
}

fn draft(root: Part, inner: Vec<Part>, work: &mut Allowance) -> Draft {
    let mut draft = Draft::new(Kind::Dart, root.folder, vec![root.path]);
    let is_alone = root.workspace.is_none() && inner.is_empty();
    let workspace = root.workspace.unwrap_or_default();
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
    let mut folders = Vec::new();
    for part in inner {
        draft.files.push(part.path);
        parts.push(part.manifest);
        folders.push((part.folder, part.workspace.unwrap_or_default()));
    }
    let all = parts.len();
    let mut manifests = Vec::new();
    for part in parts {
        match part {
            Ok(manifest) => manifests.push(manifest),
            Err(trouble) => draft.troubles.push(trouble),
        }
    }
    if readable {
        let folder = draft.folder.clone();
        draft.fill(work, |budget| {
            let parts = if is_alone {
                Parts::One
            } else {
                let has_all = has_all((&folder, &workspace), &folders, budget);
                Parts::Workspace {
                    complete: has_all && manifests.len() == all,
                }
            };
            list(&locked, &manifests, parts, budget)
        });
    }
    draft
}

/// The only document of a file. Empty files count as `Nothing`.
fn read_yaml(paper: &Paper, text: &str, marks: usize, budget: &Budget) -> Result<Yaml, Trouble> {
    let mut documents = yaml::read(paper, text, marks, budget)?;
    match (documents.pop(), documents.len()) {
        (None, _) => Ok(Yaml::Nothing),
        (Some(file @ (Yaml::Map(_) | Yaml::Nothing)), 0) => Ok(file),
        _ => Err(unreadable(&paper.path, 1)),
    }
}

fn manifest(file: &Yaml, budget: &Budget) -> Manifest {
    let mut asks = Vec::new();
    for (field, dev) in [("dependencies", false), ("dev_dependencies", true)] {
        let wanted = file.get(field).entries().iter();
        asks.extend(wanted.map(|(name, about)| ask(name, about, dev, budget)));
    }
    Manifest {
        name: file.get("name").text().map(|name| budget.text(name)),
        asks,
    }
}

/// `http: ^1.6.0`, or a table that says where the package is.
fn ask(name: &str, about: &Yaml, dev: bool, budget: &Budget) -> Ask {
    let wanted = about.text().or_else(|| about.get("version").text());
    // An address does not belong here. It could hold a password.
    let wanted = wanted.filter(|wanted| !wanted.is_empty() && !wanted.contains([':', '/']));
    Ask {
        key: budget.text(name),
        wanted: wanted.map(|wanted| budget.text(wanted)),
        dev,
        own: *about.get("path") != Yaml::Nothing,
        sdk: *about.get("sdk") != Yaml::Nothing,
        ..Ask::default()
    }
}

fn read_lock(paper: &Paper, room: &mut Room, budget: &Budget) -> Result<Vec<Locked>, Trouble> {
    let text = room.text_of(paper, MARKS, MOST_MARKS, budget)?;
    let file = read_yaml(paper, text, MOST_MARKS, budget)?;
    let packages = file.get("packages").entries().iter();
    let locked = budget.each(packages).map(|(name, about)| {
        let source = about.get("source").text().map(Text::as_str);
        // Dart writes 0.0.0 for what comes with it.
        let version = about.get("version").text();
        let version = version.filter(|_| source != Some("sdk"));
        Locked {
            name: budget.text(name),
            version: version.map(|version| budget.text(version)),
            reason: about
                .get("dependency")
                .text()
                .and_then(|text| Reason::parse(text)),
            origin: match source {
                Some("hosted") => Some(Origin::Registry),
                Some("git") => Some(Origin::Git),
                Some("sdk") => Some(Origin::Sdk),
                _ => None,
            },
            own: source == Some("path"),
        }
    });
    let locked = locked.collect();
    not_over(&paper.path, budget)?;
    Ok(locked)
}
