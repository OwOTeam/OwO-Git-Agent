//! What the Claude desktop app has put into its archive. It keeps a small file
//! for each of its conversations, in a folder of its own and in a format that
//! is not documented. Only three fields are looked at. Whatever cannot be read
//! counts as not archived, and nothing is ever written there.

use std::collections::HashMap;
use std::fs::DirEntry;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use owo_git_domain::board::archived::AppArchive;
use serde::Deserialize;

use super::{Library, blocking};
use crate::error::Result;

pub(super) const FOLDER: &str = "claude-code-sessions";
/// Files of the app are a few kilobytes. A larger one is something else.
const MAX_BYTES: u64 = 4 * 1024 * 1024;
const MAX_FILES: usize = 5_000;
/// Folders inside each other.
const DEPTH: usize = 5;

/// Nothing else of these files is kept, not even for a moment.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    cli_session_id: String,
    #[serde(default)]
    prior_cli_session_ids: Vec<String>,
    #[serde(default)]
    is_archived: bool,
}

/// How a file looked when it was read, and what it said.
type Known = ((u64, Option<SystemTime>), Option<Session>);

/// Each file is read again only after a change.
#[derive(Default)]
pub(super) struct Seen(Mutex<HashMap<PathBuf, Known>>);

impl Library {
    /// Only call it if the user lets this program read the conversations of
    /// Claude.
    pub async fn app_archive(&self) -> Result<AppArchive> {
        let Some(folder) = self.places.app.clone() else {
            return Ok(AppArchive::default());
        };
        let seen = self.app.clone();
        blocking(move || seen.read(&folder.join(FOLDER))).await
    }
}

impl Seen {
    fn read(&self, folder: &Path) -> AppArchive {
        let mut files = Vec::new();
        collect(folder, DEPTH, &mut files);
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut now = HashMap::with_capacity(files.len());
        let mut archive = AppArchive::default();
        for file in files {
            let path = file.path();
            let Ok(data) = file.metadata() else { continue };
            let stamp = (data.len(), data.modified().ok());
            let session = match known.remove(&path) {
                Some((before, session)) if before == stamp => session,
                _ if data.len() > MAX_BYTES => None,
                _ => session(&path),
            };
            if let Some(session) = session.clone() {
                let Session {
                    cli_session_id,
                    prior_cli_session_ids,
                    is_archived,
                } = session;
                archive.add(cli_session_id, prior_cli_session_ids, is_archived);
            }
            now.insert(path, (stamp, session));
        }
        *known = now;
        archive
    }
}

fn session(path: &Path) -> Option<Session> {
    let bytes = std::fs::read(path).ok()?;
    // Why it cannot be read would name something of its content.
    let session = serde_json::from_slice::<Session>(&bytes).ok();
    if session.is_none() {
        tracing::debug!("a file of the desktop app was not understood");
    }
    session
}

/// Links are not followed.
fn collect(folder: &Path, depth: usize, found: &mut Vec<DirEntry>) {
    let items = std::fs::read_dir(folder).into_iter().flatten().flatten();
    for item in items {
        if found.len() >= MAX_FILES {
            return;
        }
        let Ok(kind) = item.file_type() else { continue };
        let path = item.path();
        if kind.is_dir() && depth > 1 {
            collect(&path, depth - 1, found);
        } else if kind.is_file() && path.extension().is_some_and(|ending| ending == "json") {
            found.push(item);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_what_it_understands() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("account/organisation");
        std::fs::create_dir_all(&folder).unwrap();
        let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
        write(
            "a.json",
            r#"{"cliSessionId":"a","priorCliSessionIds":["a0"],"isArchived":true,"title":"x"}"#,
        );
        write("b.json", r#"{"cliSessionId":"b","isArchived":false}"#);
        // Not one of these is an error, and not one counts as archived.
        write("damaged.json", r#"{"cliSessionId":"c","isArchived":tr"#);
        write("other.json", r#"{"cliSessionId":"d","isArchived":"yes"}"#);
        write("none.json", r#"{"isArchived":true}"#);
        write("notes.txt", r#"{"cliSessionId":"e","isArchived":true}"#);
        let large = " ".repeat(MAX_BYTES as usize);
        write(
            "large.json",
            &format!(r#"{{"cliSessionId":"f","isArchived":true}}{large}"#),
        );

        let seen = Seen::default();
        let archive = seen.read(root.path());
        let list = |known: &std::collections::BTreeMap<String, bool>| -> Vec<(String, bool)> {
            known.iter().map(|(id, is)| (id.clone(), *is)).collect()
        };
        assert_eq!(
            list(&archive.current),
            [("a".to_owned(), true), ("b".to_owned(), false)]
        );
        assert_eq!(list(&archive.before), [("a0".to_owned(), true)]);
        // The same without reading them again, and with a change.
        assert_eq!(seen.read(root.path()), archive);
        write("b.json", r#"{"cliSessionId":"b","isArchived":true }"#);
        assert!(seen.read(root.path()).current["b"]);
        assert_eq!(
            seen.read(&root.path().join("missing")),
            AppArchive::default()
        );
    }
}
