//! Files with one line for each thing that happened, one file per month.
//! Adding a line is cheap, and only the months that are asked for are read.

use std::io::Write;
use std::path::PathBuf;

use owo_git_domain::time::rfc3339;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::Result;

pub struct Journal {
    folder: PathBuf,
}

impl Journal {
    pub fn new(folder: PathBuf) -> Self {
        Journal { folder }
    }

    /// The caller takes care that two lines are not written at the same time.
    pub fn add(&self, at: i64, entry: &impl Serialize) -> Result<()> {
        let mut line = serde_json::to_vec(entry).map_err(std::io::Error::from)?;
        line.push(b'\n');
        std::fs::create_dir_all(&self.folder)?;
        let file = self.folder.join(format!("{}.jsonl", month(at)));
        let mut options = std::fs::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        Ok(options.open(file)?.write_all(&line)?)
    }

    /// Everything from one moment to another, oldest first. `at` tells when an
    /// entry happened.
    pub fn between<T: DeserializeOwned>(
        &self,
        from: i64,
        to: i64,
        at: fn(&T) -> i64,
    ) -> Result<Vec<T>> {
        let (first, last) = (month(from), month(to));
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&self.folder).into_iter().flatten() {
            let path = entry?.path();
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let wanted = *first <= *name && *name <= *last;
            if wanted && path.extension().is_some_and(|ending| ending == "jsonl") {
                files.push(path);
            }
        }
        files.sort();
        let mut entries = Vec::new();
        let mut damaged = 0;
        for file in files {
            for line in String::from_utf8_lossy(&std::fs::read(file)?).lines() {
                match serde_json::from_str::<T>(line) {
                    Ok(entry) if (from..to).contains(&at(&entry)) => entries.push(entry),
                    Ok(_) => {}
                    // The computer went off while it was written, for example.
                    Err(_) => damaged += 1,
                }
            }
        }
        if damaged > 0 {
            tracing::warn!(damaged, "lines of a journal skipped");
        }
        Ok(entries)
    }
}

/// `2026-12`, in UTC.
fn month(at: i64) -> String {
    rfc3339(at)[..7].to_owned()
}
