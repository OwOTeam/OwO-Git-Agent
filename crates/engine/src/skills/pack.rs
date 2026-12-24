//! The skill that comes with this program: copies it for the agents, and keeps
//! the copies up to date. It is part of the program, so nothing is downloaded.

use std::path::{Path, PathBuf};

use owo_git_domain::skill::read_skill;
use owo_git_domain::skill_pack::{CopyState, PackFile, judge, seal, version};
use serde::{Deserialize, Serialize};

use super::agents::{AGENTS, Agent};
use super::{Skills, list_files, read_text};
use crate::error::{EngineError, Result};

/// The folder. Not the name of the skill for developers of this program.
pub const NAME: &str = "work-with-owo-git-agent";

macro_rules! file {
    ($path:literal) => {
        (
            $path,
            include_str!(concat!(
                "../../../../skills/work-with-owo-git-agent/",
                $path
            )),
        )
    };
}

const FILES: [(&str, &str); 3] = [
    file!("SKILL.md"),
    file!("references/board.md"),
    file!("references/git.md"),
];

/// What is offered, and where it is already.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pack {
    pub name: &'static str,
    pub version: String,
    pub description: String,
    /// Exactly what is written to the disk.
    pub files: Vec<PackFile>,
    /// For all projects of the user.
    pub user: Vec<PackPlace>,
    /// Empty without a project.
    pub project: Vec<PackPlace>,
}

/// A folder for skills. Several agents can read the same one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackPlace {
    /// Below the project or the home folder, such as `.agents/skills`.
    pub folder: &'static str,
    /// Names of the agents on this computer that read it.
    pub agents: Vec<&'static str>,
    pub state: CopyState,
    pub version: Option<String>,
}

impl PackPlace {
    pub fn has_copy(&self) -> bool {
        self.state != CopyState::Missing
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackOrder {
    /// From `PackPlace`.
    pub folders: Vec<String>,
    /// The user agreed that a copy with changes is replaced.
    #[serde(default)]
    pub replace: bool,
}

fn own() -> Vec<PackFile> {
    let file = |(path, text): &(&str, &str)| PackFile {
        path: (*path).to_owned(),
        text: (*text).to_owned(),
    };
    FILES.iter().map(file).collect()
}

impl Skills {
    pub fn pack(&self) -> Pack {
        let own = own();
        Pack {
            name: NAME,
            version: version(&own).unwrap_or_default(),
            description: read_skill(&own[0].text, NAME).description,
            files: seal(&own),
            user: places(&self.home, &self.home, |agent| agent.user_folders),
            project: self.project().map_or(Vec::new(), |project| {
                places(project, &self.home, |agent| agent.project_folders)
            }),
        }
    }

    /// The places of the project if there is one, otherwise those of the user.
    fn scope(&self) -> Vec<PackPlace> {
        let pack = self.pack();
        match self.project {
            Some(_) => pack.project,
            None => pack.user,
        }
    }

    fn root(&self) -> &Path {
        self.project().unwrap_or(&self.home)
    }

    /// Writes the skill into these folders, or none of them if one is refused.
    /// Copies with changes go to `kept`; the answer says where they are.
    pub fn install_pack(&self, order: &PackOrder, kept: &Path) -> Result<Vec<String>> {
        let mut targets = Vec::new();
        for (place, folder) in self.chosen(&order.folders)? {
            let target = folder.join(NAME);
            match place.state {
                CopyState::Current | CopyState::Newer => continue,
                CopyState::Edited if !order.replace => {
                    let path = target.display().to_string();
                    return Err(EngineError::new("skill_exists", path));
                }
                state => targets.push((folder, target, state)),
            }
        }
        let mut moved = Vec::new();
        for (folder, target, state) in targets {
            std::fs::create_dir_all(&folder)?;
            // Prepared next to its place, so an incomplete skill is never seen.
            let prepared = tempfile::Builder::new()
                .prefix(".owo-new-")
                .tempdir_in(&folder)?;
            for file in seal(&own()) {
                let path = prepared.path().join(&file.path);
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(path, file.text)?;
            }
            moved.extend(clear(&target, state, kept)?);
            std::fs::rename(prepared.keep(), &target)?;
        }
        Ok(moved)
    }

    /// Takes the skill out of these folders. Changes of the user go to `kept`.
    pub fn remove_pack(&self, folders: &[String], kept: &Path) -> Result<Vec<String>> {
        let mut moved = Vec::new();
        for (place, folder) in self.chosen(folders)? {
            moved.extend(clear(&folder.join(NAME), place.state, kept)?);
            if self.project.is_some() {
                // Only succeeds if nothing else is in there.
                let _ = std::fs::remove_dir(&folder);
                let _ = folder.parent().map(std::fs::remove_dir);
            }
        }
        Ok(moved)
    }

    /// Brings copies of older versions up to date that nobody has changed.
    /// Says whether there were any.
    pub fn refresh_pack(&self) -> Result<bool> {
        let old: Vec<String> = self
            .scope()
            .into_iter()
            .filter(|place| place.state == CopyState::Older)
            .map(|place| place.folder.to_owned())
            .collect();
        if old.is_empty() {
            return Ok(false);
        }
        let order = PackOrder {
            folders: old,
            replace: false,
        };
        // Nothing is kept: such a copy can be found in the older version.
        self.install_pack(&order, Path::new(""))?;
        Ok(true)
    }

    /// Only folders that were offered, and only inside the project.
    fn chosen(&self, folders: &[String]) -> Result<Vec<(PackPlace, PathBuf)>> {
        let places = self.scope();
        let mut chosen = Vec::new();
        for folder in folders {
            let mut offered = places.iter();
            let place = offered
                .find(|place| place.folder == folder)
                .ok_or_else(|| EngineError::new("bad_request", folder))?;
            let path = self.root().join(folder);
            if let Some(project) = self.project()
                && !stays_inside(project, &path)
            {
                return Err(EngineError::new("bad_path", folder));
            }
            chosen.push((place.clone(), path));
        }
        if chosen.is_empty() {
            return Err(EngineError::code("bad_request"));
        }
        Ok(chosen)
    }
}

/// One place for each folder that agents on this computer read.
fn places(
    root: &Path,
    home: &Path,
    folders: fn(&Agent) -> &'static [&'static str],
) -> Vec<PackPlace> {
    let mut places: Vec<PackPlace> = Vec::new();
    for agent in AGENTS.iter().filter(|agent| agent.installed(home)) {
        let Some(folder) = shared(folders(agent)) else {
            continue;
        };
        if let Some(place) = places.iter_mut().find(|place| place.folder == folder) {
            place.agents.push(agent.name);
            continue;
        }
        let (state, version) = look(&root.join(folder).join(NAME));
        places.push(PackPlace {
            folder,
            agents: vec![agent.name],
            state,
            version,
        });
    }
    places
}

/// Most agents also read one common folder. With it, a project does not get a
/// copy for each of them.
fn shared(folders: &'static [&'static str]) -> Option<&'static str> {
    let common = folders.iter().find(|folder| **folder == ".agents/skills");
    common.or(folders.first()).copied()
}

fn look(path: &Path) -> (CopyState, Option<String>) {
    let Ok(info) = std::fs::symlink_metadata(path) else {
        return (CopyState::Missing, None);
    };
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
        // There is something, but no skill.
        CopyState::Missing => CopyState::Edited,
        // Somebody made this link on purpose. It is never replaced unasked.
        CopyState::Older | CopyState::Newer if info.is_symlink() => CopyState::Edited,
        state => state,
    };
    (state, version(&found))
}

/// Makes room. Returns where a copy with changes is from now on.
fn clear(target: &Path, state: CopyState, kept: &Path) -> Result<Option<String>> {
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

/// A link in a project could lead anywhere, also to the files of the user.
fn stays_inside(project: &Path, folder: &Path) -> bool {
    let Ok(project) = project.canonicalize() else {
        return false;
    };
    // What does not exist yet is created below its nearest parent.
    let existing = folder
        .ancestors()
        .find(|path| std::fs::symlink_metadata(path).is_ok());
    let real = existing.and_then(|path| path.canonicalize().ok());
    real.is_some_and(|path| path.starts_with(&project))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::unwrap_used)]
    fn nothing_of_the_skill_is_left_out() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills");
        let mut files = Vec::new();
        list_files(&folder.join(NAME), &folder.join(NAME), 0, &mut files);
        files.sort();
        assert_eq!(files, FILES.map(|(path, _)| path));

        let text = FILES[0].1;
        let info = read_skill(text, "");
        assert_eq!(info.name, NAME);
        // Limits of the agents: longer ones are cut off or refused.
        assert!((1..=1024).contains(&info.description.chars().count()));
        assert!(text.lines().count() < 500);
        for (path, _) in &FILES[1..] {
            assert!(text.contains(path), "{path} is never mentioned");
        }
    }
}
