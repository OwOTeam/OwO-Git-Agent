//! Where a command goes, as far as small files say it. Git itself is not asked:
//! this is for the time when nobody can answer, or when Git does not.

use std::path::{Path, PathBuf};

use owo_git_domain::git_command::{InLine, parts, places};
use owo_git_domain::model::RepoEntry;

use super::{folder, native};
use crate::git::{Git, shared_by, shared_storage};
use crate::true_path::true_path;

pub(crate) enum Spot {
    /// This folder of a repository, and what all of its folders share.
    At { top: PathBuf, storage: PathBuf },
    /// There is no repository.
    Nowhere,
    /// The folder is not there yet. It fails, unless something else in the line
    /// makes it.
    Missing,
    /// Only the shell knows.
    Unknown,
}

pub(crate) fn spot(start: &Path, command: &InLine) -> Spot {
    if command.lost {
        return Spot::Unknown;
    }
    let mut place = folder(start, command);
    let mut storage = None;
    let options = parts(&command.args).map_or(&[][..], |parts| parts.options);
    let mut words = places(options).into_iter();
    while let Some(word) = words.next() {
        let (option, value) = match word.split_once('=') {
            Some(both) => both,
            None => (word, words.next().unwrap_or_default()),
        };
        match option {
            "-C" => place.push(native(value)),
            "--git-dir" => storage = Some(native(value)),
            _ => {}
        }
    }
    match storage.map(|storage| place.join(storage)) {
        None => around(&place),
        Some(storage) => match shared_by(&storage) {
            Some(storage) => Spot::At {
                top: place,
                storage,
            },
            None => Spot::Nowhere,
        },
    }
}

/// The repository that a folder belongs to.
pub(crate) fn around(folder: &Path) -> Spot {
    let Some(real) = true_path(folder).ok().filter(|real| real.is_dir()) else {
        return Spot::Missing;
    };
    let found = real
        .ancestors()
        .find_map(|top| Some((top, shared_storage(top)?)));
    found.map_or(Spot::Nowhere, |(top, storage)| Spot::At {
        top: top.to_path_buf(),
        storage,
    })
}

impl Spot {
    /// The project it is about, and this folder of it.
    pub(crate) fn project(&self, repos: &[RepoEntry]) -> Option<(RepoEntry, Git)> {
        let Spot::At { top, storage } = self else {
            return None;
        };
        let is_it =
            |repo: &&RepoEntry| shared_storage(Path::new(&repo.path)).as_ref() == Some(storage);
        let repo = repos.iter().find(is_it)?;
        let is_main = true_path(&repo.path).ok() == true_path(top).ok();
        let git = match is_main {
            true => Git::new(&repo.path),
            false => Git::new(top),
        };
        Some((repo.clone(), git))
    }
}
