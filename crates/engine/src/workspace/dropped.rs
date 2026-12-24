//! Something was dropped on the window: where is it, and is it a repository?

use std::path::PathBuf;

use serde::Serialize;

use super::Workspace;
use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::store::{Dropped, locate};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Place {
    pub path: String,
    /// Top folder of the repository that contains it.
    pub repository: Option<String>,
}

impl Workspace {
    /// Usually one place. None if it lies somewhere nobody would look.
    pub async fn find_dropped(&self, dropped: Dropped) -> Result<Vec<Place>> {
        let roots = self.likely_folders();
        // Reading many folders would hold up other requests.
        let found = tokio::task::spawn_blocking(move || locate(&dropped, &roots))
            .await
            .map_err(|error| EngineError::new("io_failed", error.to_string()))?;
        let mut places = Vec::new();
        for path in found {
            let folder = if path.is_dir() {
                Some(path.as_path())
            } else {
                path.parent()
            };
            let repository = match folder {
                Some(folder) => Git::new(folder).root().await.ok(),
                None => None,
            };
            places.push(Place {
                path: path.display().to_string(),
                repository: repository.map(|root| root.display().to_string()),
            });
        }
        Ok(places)
    }

    /// Next to the projects that are known, and in the folder of the user.
    fn likely_folders(&self) -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = Vec::new();
        let repos = self.repos();
        let mut add = |folder: Option<&std::path::Path>| {
            // The root of the system and folders like `/home` are too wide.
            if let Some(folder) = folder.filter(|folder| folder.components().count() > 2)
                && !folders.iter().any(|known| known == folder)
            {
                folders.push(folder.to_path_buf());
            }
        };
        let paths: Vec<PathBuf> = repos.iter().map(|repo| PathBuf::from(&repo.path)).collect();
        for path in &paths {
            add(path.parent());
        }
        for path in &paths {
            add(path.parent().and_then(|parent| parent.parent()));
        }
        let user = directories::BaseDirs::new().filter(|_| !self.home.isolated);
        if let Some(user) = &user {
            add(Some(user.home_dir()));
        }
        folders
    }
}
