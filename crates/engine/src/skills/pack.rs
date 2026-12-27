//! The skill that comes with this program: where agents get it, and how it
//! stays up to date. It is part of the program, so nothing is downloaded.
//!
//! There is one real copy, in the data folder. Every other place is a link to
//! it, so a new version has to be written only once.

use std::path::{Path, PathBuf};

use owo_git_domain::skill::read_skill;
use owo_git_domain::skill_pack::{CopyState, PackFile, seal, version};
use serde::{Deserialize, Serialize};

use super::Skills;
use super::agents::{AGENTS, Agent};
use super::pack_files::{Found, Way, clear, look, place_below, put};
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

const FILES: [(&str, &str); 4] = [
    file!("SKILL.md"),
    file!("references/board.md"),
    file!("references/git.md"),
    file!("references/quota.md"),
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
    /// Leads to the copy of this program. Otherwise it is a copy of its own:
    /// where links are not possible, or because somebody committed it.
    pub linked: bool,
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

/// The one real copy, below the data folder of the program.
pub(super) fn source(data: &Path) -> PathBuf {
    data.join("skills").join(NAME)
}

/// What the user had changed, before something else took its place.
fn kept(data: &Path) -> PathBuf {
    data.join("replaced")
}

pub(super) fn own() -> Vec<PackFile> {
    let file = |(path, text): &(&str, &str)| PackFile {
        path: (*path).to_owned(),
        text: (*text).to_owned(),
    };
    FILES.iter().map(file).collect()
}

impl Skills {
    /// `data` is the data folder of the program, here and below.
    pub fn pack(&self, data: &Path) -> Pack {
        let own = own();
        let source = source(data);
        Pack {
            name: NAME,
            version: version(&own).unwrap_or_default(),
            description: read_skill(&own[0].text, NAME).description,
            files: seal(&own),
            user: places(&self.home, &self.home, &source, false, |agent| {
                agent.user_folders
            }),
            project: self.project().map_or(Vec::new(), |project| {
                places(project, &self.home, &source, true, |agent| {
                    agent.project_folders
                })
            }),
        }
    }

    /// The places of the project if there is one, otherwise those of the user.
    fn scope(&self, data: &Path) -> Vec<PackPlace> {
        let pack = self.pack(data);
        match self.project {
            Some(_) => pack.project,
            None => pack.user,
        }
    }

    /// Links the skill into these folders, or into none if one is refused.
    /// What the user has changed is kept; the answer says where.
    pub fn install_pack(&self, order: &PackOrder, data: &Path) -> Result<Vec<String>> {
        let chosen = self.chosen(&order.folders, data)?;
        for (place, folder) in &chosen {
            if place.state == CopyState::Edited && !order.replace {
                let path = folder.join(NAME).display().to_string();
                return Err(EngineError::new("skill_exists", path));
            }
        }
        // Whoever only adds a link does not touch what is changed there.
        let renew = chosen.iter().any(|(place, _)| place.linked) && order.replace;
        let mut moved: Vec<String> = write_source(data, renew)?.into_iter().collect();
        for (place, folder) in chosen {
            if place.linked {
                continue;
            }
            if matches!(place.state, CopyState::Current | CopyState::Newer) {
                continue;
            }
            let target = folder.join(NAME);
            // Files may be a part of the project, and colleagues would lose
            // them. So they stay files.
            let way = if target.is_dir() && !target.is_symlink() {
                Way::Copy
            } else {
                Way::Link(source(data))
            };
            moved.extend(put(&target, &way, place.state, &kept(data))?);
        }
        Ok(moved)
    }

    /// Takes the skill out of these folders. The real copy stays, because
    /// other projects can use it.
    pub fn remove_pack(&self, folders: &[String], data: &Path) -> Result<Vec<String>> {
        let mut moved = Vec::new();
        for (place, folder) in self.chosen(folders, data)? {
            moved.extend(clear(&folder.join(NAME), place.state, &kept(data))?);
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
    pub fn refresh_pack(&self, data: &Path) -> Result<bool> {
        let old = |place: &PackPlace| place.state == CopyState::Older && !place.linked;
        let places = self.scope(data).into_iter().filter(old);
        let folders: Vec<String> = places.map(|place| place.folder.to_owned()).collect();
        if folders.is_empty() {
            return Ok(false);
        }
        let replace = false;
        self.install_pack(&PackOrder { folders, replace }, data)?;
        Ok(true)
    }

    /// Only folders that were offered, and only inside the project.
    fn chosen(&self, folders: &[String], data: &Path) -> Result<Vec<(PackPlace, PathBuf)>> {
        let places = self.scope(data);
        let mut chosen = Vec::new();
        for folder in folders {
            let mut offered = places.iter();
            let place = offered
                .find(|place| place.folder == folder)
                .ok_or_else(|| EngineError::new("bad_request", folder))?;
            let path = self.project().unwrap_or(&self.home).join(folder);
            if let Some(project) = self.project()
                && place_below(project, &path).is_none()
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

    /// Where the skill really is in the project, for the rules of Git. One
    /// folder for skills is often a link to another one.
    pub fn pack_paths(&self, folders: &[String]) -> Vec<String> {
        let Some(project) = self.project() else {
            return Vec::new();
        };
        let real = |folder: &String| place_below(project, &project.join(folder));
        let paths = folders.iter().filter_map(real);
        paths
            .map(|path| path.join(NAME).to_string_lossy().replace('\\', "/"))
            .collect()
    }
}

/// Brings the real copy up to date. One that the user has changed stays,
/// unless it is to be replaced.
pub fn write_source(data: &Path, replace: bool) -> Result<Option<String>> {
    let source = source(data);
    let state = look(&source, &source).state;
    match state {
        CopyState::Current | CopyState::Newer => Ok(None),
        CopyState::Edited if !replace => Ok(None),
        _ => put(&source, &Way::Copy, state, &kept(data)),
    }
}

/// One place for each folder that agents on this computer read.
fn places(
    root: &Path,
    home: &Path,
    source: &Path,
    is_project: bool,
    folders: fn(&Agent) -> &'static [&'static str],
) -> Vec<PackPlace> {
    let mut places: Vec<PackPlace> = Vec::new();
    let eligible = AGENTS.iter().filter(|agent| {
        agent.installed(home) && (!is_project || agent.follows_outside_project_links)
    });
    for agent in eligible {
        let Some(folder) = shared(folders(agent)) else {
            continue;
        };
        if let Some(place) = places.iter_mut().find(|place| place.folder == folder) {
            place.agents.push(agent.name);
            continue;
        }
        let Found {
            state,
            linked,
            version,
        } = look(&root.join(folder).join(NAME), source);
        places.push(PackPlace {
            folder,
            agents: vec![agent.name],
            state,
            linked,
            version,
        });
    }
    places
}

/// Most agents also read one common folder. With it, a project does not get
/// one entry for each of them.
fn shared(folders: &'static [&'static str]) -> Option<&'static str> {
    let common = folders.iter().find(|folder| **folder == ".agents/skills");
    common.or(folders.first()).copied()
}

#[cfg(test)]
mod tests {
    use super::super::list_files;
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
