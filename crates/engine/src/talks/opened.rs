//! Which conversations are open now. Claude Code keeps a small file for each of
//! them. Its format is not documented, so any mention of a conversation counts.

use std::path::Path;

use owo_git_domain::work::presence::Open;
use serde_json::Value;

/// These files are tiny. Anything else in the folder is something else.
const MAX_BYTES: u64 = 1024 * 1024;

pub(super) struct Opened(Vec<String>);

impl Opened {
    pub fn read(root: &Path) -> Self {
        let sessions = std::fs::read_dir(root.join("sessions"));
        let files = sessions.into_iter().flatten().flatten();
        let small = files.filter(|file| {
            let data = file.metadata();
            data.is_ok_and(|data| data.is_file() && data.len() <= MAX_BYTES)
        });
        let texts = small.filter_map(|file| std::fs::read(file.path()).ok());
        Opened(
            texts
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .collect(),
        )
    }

    /// `None` if the conversation is closed.
    pub fn state(&self, talk: &str) -> Option<Open> {
        let about: Vec<&String> = self.0.iter().filter(|text| text.contains(talk)).collect();
        if about.is_empty() {
            return None;
        }
        let said = about.iter().find_map(|text| {
            let file: Value = serde_json::from_str(text).ok()?;
            // Another conversation may only mention this one.
            let is_own = file["sessionId"].as_str() == Some(talk);
            match file["status"].as_str().filter(|_| is_own)? {
                "busy" => Some(Open::Busy),
                "idle" => Some(Open::Idle),
                _ => None,
            }
        });
        Some(said.unwrap_or(Open::Unsaid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_the_files_say() {
        let folder = tempfile::tempdir().unwrap();
        let sessions = folder.path().join("sessions");
        std::fs::create_dir_all(&sessions).unwrap();
        for (name, text) in [
            ("1.json", r#"{"sessionId":"a","status":"busy"}"#),
            ("2.json", r#"{"sessionId":"b","status":"idle","from":"c"}"#),
            ("3.json", r#"{"sessionId":"d","status":"dreaming"}"#),
            ("4.json", "e and no JSON"),
        ] {
            std::fs::write(sessions.join(name), text).unwrap();
        }
        let opened = Opened::read(folder.path());
        for (talk, state) in [
            ("a", Some(Open::Busy)),
            ("b", Some(Open::Idle)),
            ("c", Some(Open::Unsaid)),
            ("d", Some(Open::Unsaid)),
            ("e and", Some(Open::Unsaid)),
            ("x-y", None),
        ] {
            assert_eq!(opened.state(talk), state, "{talk}");
        }
    }
}
