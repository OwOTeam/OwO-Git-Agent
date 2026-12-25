//! Reads the project list of Sublime Merge. Nothing is written there.

use std::path::PathBuf;

use serde_json::Value;

use crate::error::{EngineError, Result};

fn session_file() -> Option<PathBuf> {
    let base = directories::BaseDirs::new()?;
    // `config_dir` is ~/.config, %APPDATA% or ~/Library/Application Support.
    let folder = if cfg!(target_os = "linux") {
        "sublime-merge"
    } else {
        "Sublime Merge"
    };
    let file = base
        .config_dir()
        .join(folder)
        .join("Local")
        .join("Session.sublime_session");
    file.is_file().then_some(file)
}

pub fn sublime_session_exists() -> bool {
    session_file().is_some()
}

/// What is on the list of Sublime Merge.
#[derive(Debug, PartialEq, Eq)]
pub struct SublimeProjects {
    /// Open tabs first, then recently used projects.
    pub there: Vec<PathBuf>,
    /// How many more there are without a repository in their folder. It can be
    /// on a drive that is not connected.
    pub missing: usize,
}

pub fn sublime_merge_projects() -> Result<SublimeProjects> {
    let file = session_file().ok_or_else(|| EngineError::code("no_sublime_merge"))?;
    let bytes = std::fs::read(&file)?;
    Ok(sorted_out(read_session(&bytes)?))
}

fn sorted_out(paths: Vec<PathBuf>) -> SublimeProjects {
    let all = paths.len();
    let there = paths.into_iter().filter(|path| path.join(".git").exists());
    let there: Vec<PathBuf> = there.collect();
    let missing = all - there.len();
    SublimeProjects { there, missing }
}

fn read_session(bytes: &[u8]) -> Result<Vec<PathBuf>> {
    // The file may contain raw control characters, which JSON forbids.
    let clean: Vec<u8> = bytes.iter().map(|byte| (*byte).max(b' ')).collect();
    let session: Value = serde_json::from_slice(&clean)
        .map_err(|error| EngineError::new("bad_sublime_session", error.to_string()))?;
    let list = |value: &Value, name: &str| -> Vec<Value> {
        value[name].as_array().cloned().unwrap_or_default()
    };
    let tabs = list(&session, "windows")
        .into_iter()
        .flat_map(|window| list(&window, "tabs"));
    let mut paths = Vec::new();
    for item in tabs.chain(list(&session, "recent")) {
        if let Some(path) = item["path"].as_str() {
            let path = native_path(path);
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    Ok(paths)
}

/// On Windows the session writes `C:\code` as `/C/code`.
fn native_path(path: &str) -> PathBuf {
    if cfg!(windows)
        && let Some((drive, rest)) = path.trim_start_matches('/').split_once('/')
        && drive.len() == 1
    {
        return PathBuf::from(format!("{drive}:\\{}", rest.replace('/', "\\")));
    }
    PathBuf::from(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_tabs_before_recent_projects_without_duplicates() {
        let session = b"{\"windows\":[{\"tabs\":[{\"path\":\"/a\"},{\"x\":\"\t\"}]}],\
            \"recent\":[{\"path\":\"/b\"},{\"path\":\"/a\"}]}";
        let paths = read_session(session).unwrap_or_default();
        assert_eq!(paths, [PathBuf::from("/a"), PathBuf::from("/b")]);
        assert!(read_session(b"{").is_err());
        assert_eq!(read_session(b"{}"), Ok(Vec::new()));
    }

    #[test]
    fn counts_what_is_not_there() {
        let folder = tempfile::tempdir().unwrap();
        let shop = folder.path().join("shop");
        std::fs::create_dir_all(shop.join(".git")).unwrap();
        let sorted = sorted_out(vec![folder.path().join("drive/blog"), shop.clone()]);
        let (there, missing) = (vec![shop], 1);
        assert_eq!(sorted, SublimeProjects { there, missing });
        assert_eq!(sorted_out(Vec::new()).missing, 0);
    }
}
