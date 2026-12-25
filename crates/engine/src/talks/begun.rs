//! Which conversations have just been written to. This is asked for all projects
//! at once and every few seconds, so it looks at the times of the files.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::PoisonError;
use std::time::SystemTime;

use owo_git_domain::board::Agent;

use super::{Library, Read, blocking, claude, codex};
use crate::error::Result;

impl Library {
    /// The folders of the conversations that were written to since a moment. Only
    /// the first lines of a file are read, and only once.
    pub async fn changed_since(
        &self,
        since: SystemTime,
        allowed: &[Agent],
    ) -> Result<Vec<PathBuf>> {
        let places = self.places.clone();
        let (claude, codex) = (
            allowed.contains(&Agent::Claude),
            allowed.contains(&Agent::Codex),
        );
        let known = self
            .begun
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let begun = blocking(move || {
            let claude = places.claude.filter(|_| claude);
            let codex = places.codex.filter(|_| codex);
            let mut entries = claude.map_or_else(Vec::new, |root| claude::all_files(&root));
            entries.extend(codex.map_or_else(Vec::new, |root| codex::files(&root)));
            entries.retain(|entry| entry.changed.is_some_and(|changed| changed >= since));
            let begun = entries.into_iter().filter_map(|entry| {
                let path = entry.path.clone();
                let folder = known.get(&path).cloned();
                // A reader of its own: those for the board go on where they are.
                let folder = folder.or_else(|| Some(Read::default().read(entry, &[])?.folder));
                Some((path, folder?))
            });
            begun.collect::<HashMap<_, _>>()
        })
        .await?;
        let folders = begun.values().cloned().collect();
        *self.begun.lock().unwrap_or_else(PoisonError::into_inner) = begun;
        Ok(folders)
    }
}
