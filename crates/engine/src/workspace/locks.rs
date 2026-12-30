//! Two commands never change the same repository at once. Its folders share the
//! history and the branches, so they share the locks too.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use tokio::sync::OwnedMutexGuard;

use super::{Workspace, lock};
use crate::error::Result;
use crate::git::{Git, shared_storage};

#[derive(Default)]
pub(super) struct Locks {
    pub chats: Mutex<()>,
    changes: Named,
    /// For contact with a remote. A server that does not answer must not keep
    /// the user from committing.
    remotes: Named,
}

/// Locks by name.
#[derive(Default)]
pub(super) struct Named(Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>);

impl Named {
    pub async fn wait(&self, name: impl Into<String>) -> OwnedMutexGuard<()> {
        let lock = lock(&self.0).entry(name.into()).or_default().clone();
        lock.lock_owned().await
    }
}

impl Workspace {
    /// For commands that change something. Keep the guard until they finish.
    pub async fn git_exclusive(&self, id: &str) -> Result<(Git, OwnedMutexGuard<()>)> {
        Ok((self.git(id)?, self.lock_changes(id).await))
    }

    /// For contact with a remote that changes nothing in the folder.
    pub async fn git_with_remote(&self, id: &str) -> Result<(Git, OwnedMutexGuard<()>)> {
        Ok((self.git(id)?, self.lock_remote(id).await))
    }

    /// `key` is the id of a project, or a name for what is no project. Whoever
    /// needs both locks takes the one for the remote first.
    pub(super) async fn lock_changes(&self, key: &str) -> OwnedMutexGuard<()> {
        self.locks.changes.wait(self.lock_name(key)).await
    }

    pub(super) async fn lock_remote(&self, key: &str) -> OwnedMutexGuard<()> {
        self.locks.remotes.wait(self.lock_name(key)).await
    }

    /// The same for a repository inside of a project. It has a history of its
    /// own. Whoever needs both locks for changes takes the project's first.
    pub(super) async fn lock_changes_in(&self, folder: &Path) -> OwnedMutexGuard<()> {
        self.locks.changes.wait(name_in(folder)).await
    }

    pub(super) async fn lock_remote_in(&self, folder: &Path) -> OwnedMutexGuard<()> {
        self.locks.remotes.wait(name_in(folder)).await
    }

    fn lock_name(&self, key: &str) -> String {
        let shared = self.repo(key).ok();
        let shared = shared.and_then(|repo| shared_storage(Path::new(&repo.path)));
        shared.map_or_else(|| key.to_owned(), |path| path.display().to_string())
    }
}

fn name_in(folder: &Path) -> String {
    let place = shared_storage(folder).unwrap_or_else(|| folder.to_owned());
    place.display().to_string()
}

/// Only one service works with the data folder.
pub(super) struct ServiceLock(pub std::fs::File);

impl Drop for ServiceLock {
    fn drop(&mut self) {
        // A child forked on another thread can still hold the descriptor until
        // exec closes it. Release the lock without waiting for that child.
        let _ = self.0.unlock();
    }
}
