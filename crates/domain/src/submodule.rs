//! Submodules: other repositories that belong into a project.

use serde::{Deserialize, Serialize};

/// What goes away together with the folder of a submodule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loss {
    /// Its folder in the project. Its name, if there is no folder any more.
    pub path: String,
    /// Commits that no server has, as far as this computer knows.
    pub commits: u32,
    /// Files with changes, and new ones.
    pub files: usize,
    /// Backups that this program made of it, with something no server has.
    pub backups: usize,
    /// What Git ignores there: the first names.
    pub ignored: Vec<String>,
    pub more_ignored: bool,
    /// Identifies what was seen. The numbers can stay the same without it.
    pub state: String,
}

impl Loss {
    /// Only what Git ignores, such as packages that were installed. Nobody can
    /// push it.
    pub fn is_ignored_only(&self) -> bool {
        self.commits == 0 && self.files == 0 && self.backups == 0
    }
}
