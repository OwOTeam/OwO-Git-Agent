//! Puts the skill of this program into a folder, as a link or as a copy, and
//! tells what is in there already.

use std::path::{Path, PathBuf};

use owo_git_domain::skill_pack::{CopyState, PackFile, judge, seal, version};

use super::pack::{NAME, own};
use super::{list_files, read_text};
use crate::error::Result;
use crate::true_path::true_path;

pub struct Found {
    pub state: CopyState,
    /// A link to `source`.
    pub linked: bool,
    pub version: Option<String>,
}

pub fn look(path: &Path, source: &Path) -> Found {
    let Ok(info) = std::fs::symlink_metadata(path) else {
        return Found {
            state: CopyState::Missing,
            linked: false,
            version: None,
        };
    };
    let linked = info.is_symlink() && leads_to(path, source);
    let mut names = Vec::new();
    list_files(path, path, 0, &mut names);
    let hidden = |name: &String| name.split('/').any(|part| part.starts_with('.'));
    let found: Vec<PackFile> = names
        .into_iter()
        .filter(|name| !hidden(name))
        .map(|name| PackFile {
            text: read_text(&path.join(&name)).unwrap_or_default(),
            path: name,
        })
        .collect();
    let state = match judge(&found, &own()) {
        // The data folder was emptied. It comes back like a new version.
        CopyState::Missing if linked => CopyState::Older,
        // There is something, but no skill.
        CopyState::Missing => CopyState::Edited,
        // Somebody made this link on purpose. It is never replaced unasked.
        CopyState::Older | CopyState::Newer if info.is_symlink() && !linked => CopyState::Edited,
        state => state,
    };
    Found {
        state,
        linked,
        version: version(&found),
    }
}

fn leads_to(link: &Path, source: &Path) -> bool {
    let same = |one: PathBuf| true_path(source).is_ok_and(|other| one == other);
    std::fs::read_link(link).is_ok_and(|path| path == source) || true_path(link).is_ok_and(same)
}

pub enum Way {
    Copy,
    /// To this folder. Where that is not possible, it becomes a copy.
    Link(PathBuf),
}

/// Puts the skill to `target`, in place of what is there. Returns where a copy
/// with changes is from now on.
pub fn put(target: &Path, way: &Way, state: CopyState, kept: &Path) -> Result<Option<String>> {
    let folder = target.parent().unwrap_or(target);
    std::fs::create_dir_all(folder)?;
    // Prepared next to its place, so an incomplete skill is never seen.
    let prepared = tempfile::Builder::new()
        .prefix(".owo-new-")
        .tempdir_in(folder)?;
    let new = prepared.path().join(NAME);
    let linked = match way {
        Way::Copy => false,
        // Windows only allows it in developer mode, some disks not at all.
        Way::Link(source) => link(source, &new)
            .inspect_err(|error| tracing::info!(%error, "no link possible, so it is a copy"))
            .is_ok(),
    };
    if !linked {
        for file in seal(&own()) {
            let path = new.join(&file.path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(path, file.text)?;
        }
    }
    let moved = clear(target, state, kept)?;
    std::fs::rename(&new, target)?;
    Ok(moved)
}

#[cfg(unix)]
fn link(source: &Path, target: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(source, target)
}

#[cfg(windows)]
fn link(source: &Path, target: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_dir(source, target)
}

/// Makes room. Returns where a copy with changes is from now on.
pub fn clear(target: &Path, state: CopyState, kept: &Path) -> Result<Option<String>> {
    let Ok(info) = std::fs::symlink_metadata(target) else {
        return Ok(None);
    };
    if info.is_symlink() {
        // Only the link goes, not what it leads to. Windows has two kinds.
        std::fs::remove_file(target).or_else(|_| std::fs::remove_dir(target))?;
        return Ok(None);
    }
    let mut place = None;
    if state == CopyState::Edited {
        std::fs::create_dir_all(kept)?;
        let folder = tempfile::Builder::new()
            .prefix("skill-")
            .tempdir_in(kept)?
            .keep();
        // Copied and not moved: it can be on another disk.
        copy_all(target, &folder.join(NAME))?;
        place = Some(folder.join(NAME).display().to_string());
    }
    if info.is_dir() {
        std::fs::remove_dir_all(target)?;
    } else {
        std::fs::remove_file(target)?;
    }
    Ok(place)
}

fn copy_all(from: &Path, to: &Path) -> Result<()> {
    if !from.is_dir() {
        std::fs::copy(from, to)?;
        return Ok(());
    }
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        copy_all(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

/// Where a folder of the project really is, below the project. A link could
/// lead anywhere, also to the files of the user: then there is no answer.
pub fn place_below(project: &Path, folder: &Path) -> Option<PathBuf> {
    let project = true_path(project).ok()?;
    // What does not exist yet is created below its nearest parent.
    let existing = folder
        .ancestors()
        .find(|path| std::fs::symlink_metadata(path).is_ok())?;
    let new = folder.strip_prefix(existing).ok()?;
    let real = true_path(existing).ok()?.join(new);
    Some(real.strip_prefix(&project).ok()?.to_path_buf())
}
