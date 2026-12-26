//! What Claude Code keeps beside a conversation. It goes along, unless another
//! conversation still points to it.

use std::path::{Path, PathBuf};

use super::super::{each_line, open};
use super::Removal;

/// In a folder with the name of the conversation. Anything else in there is not
/// ours to judge.
const ATTACHED: &[&str] = &["subagents", "tool-results", "mcp-tasks"];

/// Adds the attached files, unless another conversation still points to them,
/// and counts what goes.
pub(super) fn attach(plan: &mut [Removal], nearby: &[PathBuf]) {
    let going: Vec<PathBuf> = plan
        .iter()
        .filter(|removal| removal.refused.is_none())
        .flat_map(|removal| removal.files.iter().map(|file| file.path.clone()))
        .collect();
    let folders = |removal: &Removal| -> Vec<PathBuf> {
        let own = removal
            .files
            .iter()
            .map(|file| file.path.with_extension(""));
        own.filter(|folder| attached(folder).next().is_some())
            .collect()
    };
    let wanted: Vec<String> = plan
        .iter()
        .filter(|removal| removal.refused.is_none())
        .flat_map(folders)
        .map(|folder| name_of(&folder))
        .collect();
    let used = mentioned(&wanted, nearby, &going);
    for removal in plan.iter_mut() {
        removal.bytes = removal.files.iter().map(|file| file.size).sum();
        if removal.refused.is_some() {
            continue;
        }
        let (stay, go): (Vec<PathBuf>, Vec<PathBuf>) = folders(removal)
            .into_iter()
            .partition(|folder| used.contains(&name_of(folder)));
        removal.files_stay = !stay.is_empty();
        let sizes = go.iter().flat_map(|folder| attached(folder));
        removal.bytes += sizes.map(|folder| size_of(&folder)).sum::<u64>();
        removal.folders = go;
    }
}

/// The id of a conversation, from the folder of what is attached to it.
fn name_of(folder: &Path) -> String {
    let name = folder.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// The parts of the folder of a conversation that belong to it for sure.
pub(super) fn attached(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let is_folder = |path: &Path| std::fs::symlink_metadata(path).is_ok_and(|data| data.is_dir());
    let exists = is_folder(folder);
    let parts = ATTACHED.iter().map(move |name| (exists, name));
    let parts = parts.filter_map(|(exists, name)| exists.then_some(name));
    let folder = folder.to_path_buf();
    parts
        .map(move |name| folder.join(name))
        .filter(move |path| is_folder(path))
}

fn size_of(folder: &Path) -> u64 {
    let items = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let size = |item: std::fs::DirEntry| match item.metadata() {
        // `metadata` of an entry does not follow links.
        Ok(data) if data.is_dir() => size_of(&item.path()),
        Ok(data) => data.len(),
        Err(_) => 0,
    };
    items.map(size).sum()
}

/// Which of `talks` other conversations point to with a path. A copy names the
/// results of tools in the folder of the conversation it was made from.
fn mentioned(talks: &[String], nearby: &[PathBuf], going: &[PathBuf]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    if talks.is_empty() {
        return found;
    }
    let mut files = Vec::new();
    for folder in nearby {
        // Conversations, and those of their helpers in `<id>/subagents`.
        collect(folder, 3, &mut files);
    }
    let is_going = |file: &Path| {
        going
            .iter()
            .any(|own| file == own || file.starts_with(own.with_extension("")))
    };
    let paths: Vec<(&String, [String; 2])> = talks
        .iter()
        .map(|talk| (talk, [format!("{talk}/"), format!("{talk}\\")]))
        .collect();
    for file in files.iter().filter(|file| !is_going(file)) {
        let read = open(file).and_then(|file| {
            each_line(file, |line| {
                for (talk, paths) in &paths {
                    let is_new = !found.contains(talk);
                    if is_new && paths.iter().any(|path| line.contains(path)) {
                        found.push((*talk).clone());
                    }
                }
                found.len() < talks.len()
            })
        });
        // What cannot be read could need all of them.
        if read.is_err() {
            return talks.to_vec();
        }
    }
    found
}

fn collect(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let items = std::fs::read_dir(folder).into_iter().flatten().flatten();
    for item in items {
        let path = item.path();
        let Ok(kind) = item.file_type() else { continue };
        if kind.is_dir() && depth > 1 {
            collect(&path, depth - 1, found);
        } else if path.extension().is_some_and(|ending| ending == "jsonl") {
            found.push(path);
        }
    }
}
