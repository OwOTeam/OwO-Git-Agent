//! Finds a file or folder that was dropped on the window. A browser never tells
//! the path of it, only names, sizes and times. That is enough to recognise it.

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, UNIX_EPOCH};

use owo_git_domain::ignore::is_generated;
use serde::Deserialize;

/// Longer than this, nobody wants to wait after letting go of the mouse.
const TIME: Duration = Duration::from_secs(4);
const MOST_MATCHES: usize = 10;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dropped {
    pub name: String,
    pub folder: bool,
    /// Of files only.
    pub size: Option<u64>,
    /// Milliseconds since 1970, of files only.
    pub modified: Option<u64>,
    /// What lies directly in the folder, or a part of it.
    #[serde(default)]
    pub children: Vec<Dropped>,
}

/// Everything that fits. Two copies of a project differ in the times of their
/// files, so there is rarely more than one.
pub fn locate(dropped: &Dropped, roots: &[PathBuf]) -> Vec<PathBuf> {
    let end = Instant::now() + TIME;
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut waiting: VecDeque<PathBuf> = VecDeque::new();
    for root in roots {
        let own = root
            .file_name()
            .is_some_and(|name| name == dropped.name.as_str());
        if own && fits(root, dropped) && !found.contains(root) {
            found.push(root.clone());
        }
        waiting.push_back(root.clone());
    }
    // Level by level: what is meant is rarely deep down.
    while let Some(folder) = waiting.pop_front() {
        if Instant::now() > end || found.len() >= MOST_MATCHES {
            break;
        }
        if !seen.insert(folder.clone()) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let path = entry.path();
            if name == dropped.name.as_str() && fits(&path, dropped) && !found.contains(&path) {
                found.push(path.clone());
            }
            let name = name.to_string_lossy();
            // `file_type` does not follow links, which rules out loops.
            let folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if folder && !name.starts_with('.') && !is_generated(&name) {
                waiting.push_back(path);
            }
        }
    }
    found
}

fn fits(path: &Path, dropped: &Dropped) -> bool {
    let Ok(data) = std::fs::metadata(path) else {
        return false;
    };
    if data.is_dir() != dropped.folder {
        return false;
    }
    if dropped.folder {
        return dropped
            .children
            .iter()
            .all(|child| fits(&path.join(&child.name), child));
    }
    let changed = data
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    let changed = changed.map(|time| time.as_millis() as u64);
    let same_time = match (dropped.modified, changed) {
        // Browsers round.
        (Some(told), Some(changed)) => told.abs_diff(changed) <= 1,
        _ => true,
    };
    same_time && dropped.size.is_none_or(|size| size == data.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn describe(path: &Path) -> Dropped {
        let data = std::fs::metadata(path).unwrap();
        let children = std::fs::read_dir(path).into_iter().flatten().flatten();
        let time = data.modified().unwrap().duration_since(UNIX_EPOCH).unwrap();
        Dropped {
            name: path.file_name().unwrap().to_string_lossy().into_owned(),
            folder: data.is_dir(),
            size: data.is_file().then_some(data.len()),
            modified: data.is_file().then_some(time.as_millis() as u64),
            children: children.map(|entry| describe(&entry.path())).collect(),
        }
    }

    #[test]
    fn tells_two_copies_apart() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().to_path_buf();
        for (place, text) in [("old", "1"), ("new", "22")] {
            let copy = root.join(place).join("shop");
            std::fs::create_dir_all(copy.join(".git")).unwrap();
            std::fs::write(copy.join("a.txt"), text).unwrap();
        }
        let wanted = root.join("new/shop");
        let roots = [root];
        let only = |found: Vec<PathBuf>, path: &Path| {
            assert_eq!(
                found.iter().map(PathBuf::as_path).collect::<Vec<_>>(),
                [path]
            );
        };
        only(locate(&describe(&wanted), &roots), &wanted);
        // A single file leads to its place as well.
        let file = wanted.join("a.txt");
        only(locate(&describe(&file), &roots), &file);
        // The folder may be the one the search starts in.
        only(
            locate(&describe(&wanted), std::slice::from_ref(&wanted)),
            &wanted,
        );
    }

    #[test]
    fn says_when_several_fit_or_none() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().to_path_buf();
        for place in ["one", "two", "node_modules"] {
            std::fs::create_dir_all(root.join(place).join("empty")).unwrap();
        }
        let roots = [root.clone()];
        let empty = Dropped {
            name: "empty".into(),
            folder: true,
            ..Dropped::default()
        };
        let mut found = locate(&empty, &roots);
        found.sort();
        assert_eq!(found, [root.join("one/empty"), root.join("two/empty")]);
        let gone = Dropped {
            name: "gone".into(),
            folder: true,
            ..Dropped::default()
        };
        assert!(locate(&gone, &roots).is_empty());
    }
}
