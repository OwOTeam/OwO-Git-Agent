//! Which conversations are open now. Claude Code keeps a small file for each of
//! them. Its format is not documented, so any mention of a conversation counts.

use std::path::Path;

use owo_git_domain::work::presence::{Open, open};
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
            let text = |name: &str| file[name].as_str().filter(|_| is_own);
            Some(open(Some(text("status")?), text("waitingFor")))
        });
        Some(said.unwrap_or(Open::Unsaid))
    }

    /// When the program began that has it open now, in seconds.
    pub fn since(&self, talk: &str) -> Option<i64> {
        let files = self.0.iter().filter(|text| text.contains(talk));
        let files = files.filter_map(|text| serde_json::from_str::<Value>(text).ok());
        let own = files.filter(|file| file["sessionId"].as_str() == Some(talk));
        // Two programs can have the same one open. The older one may still run something.
        let began = own.filter_map(|file| file["startedAt"].as_i64());
        began.min().map(|at| at / 1000)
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
            (
                "1.json",
                r#"{"sessionId":"a","status":"busy","startedAt":1766000000500}"#,
            ),
            ("2.json", r#"{"sessionId":"b","status":"idle","from":"c"}"#),
            ("3.json", r#"{"sessionId":"d","status":"dreaming"}"#),
            (
                "4.json",
                r#"{"sessionId":"g","status":"waiting","waitingFor":"permission prompt"}"#,
            ),
            ("5.json", "e and no JSON"),
        ] {
            std::fs::write(sessions.join(name), text).unwrap();
        }
        let opened = Opened::read(folder.path());
        for (talk, state) in [
            ("a", Some(Open::Busy)),
            ("b", Some(Open::Idle)),
            ("c", Some(Open::Unsaid)),
            ("d", Some(Open::Unsaid)),
            ("g", Some(Open::Asks)),
            ("e and", Some(Open::Unsaid)),
            ("x-y", None),
        ] {
            assert_eq!(opened.state(talk), state, "{talk}");
        }
        assert_eq!(opened.since("a"), Some(1_766_000_000));
        assert_eq!((opened.since("b"), opened.since("c")), (None, None));
    }
}
