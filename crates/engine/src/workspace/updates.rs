//! What is known about new versions of this program, and when it was asked.

use std::sync::Mutex;

use owo_git_domain::release::{is_newer, own};
use owo_git_domain::time::rfc3339;
use serde::{Deserialize, Serialize};

use super::{Workspace, lock};
use crate::error::Result;
use crate::ledger::now;
use crate::store::{Home, read_json, write_json};
use crate::update::{Release, Source};

const FILE: &str = "update.json";
const DAY: i64 = 24 * 60 * 60;
/// After a day without an answer, for example without a network.
const AGAIN: i64 = 60 * 60;

pub(super) struct Updates {
    source: Option<Source>,
    record: Mutex<Record>,
    /// Last try, also one that failed.
    tried_at: Mutex<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Record {
    /// Seconds since 1970.
    checked_at: Option<i64>,
    latest: Option<Release>,
    /// Version the user was told of. Once is enough.
    told: Option<String>,
    /// Written before the program is replaced. Whoever starts next can tell
    /// from it whether that worked.
    installing: Option<String>,
    result: Option<Outcome>,
}

/// How the last installation went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub version: String,
    pub succeeded: bool,
    /// The user knows.
    pub seen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpdateNews {
    pub version: &'static str,
    pub checked_at: Option<String>,
    /// Only a version that is newer than this one.
    pub found: Option<Release>,
    pub told: bool,
    pub result: Option<Outcome>,
}

impl Updates {
    pub(super) fn open(home: &Home) -> Self {
        // Nothing in here is worth keeping the program from starting.
        let mut record: Record = read_json(&home.data.join(FILE))
            .unwrap_or_default()
            .unwrap_or_default();
        if let Some(version) = record.installing.take() {
            let succeeded = version == own();
            tracing::info!(version, succeeded, "a new version was installed");
            record.result = Some(Outcome {
                version,
                succeeded,
                seen: false,
            });
            save(home, &record);
        }
        Updates {
            source: Source::new(home),
            record: Mutex::new(record),
            tried_at: Mutex::default(),
        }
    }
}

fn save(home: &Home, record: &Record) {
    if let Err(error) = write_json(&home.data.join(FILE), record) {
        tracing::warn!(code = error.code, "the state of updates was not saved");
    }
}

impl Workspace {
    /// For tests.
    pub fn with_updates(mut self, source: Source) -> Self {
        self.updates.source = Some(source);
        self
    }

    pub fn update_source(&self) -> Option<&Source> {
        self.updates.source.as_ref()
    }

    pub fn update_news(&self) -> UpdateNews {
        let record = lock(&self.updates.record).clone();
        let found = record
            .latest
            .filter(|found| is_newer(&found.version, own()));
        UpdateNews {
            version: own(),
            checked_at: record.checked_at.map(rfc3339),
            told: found
                .as_ref()
                .is_some_and(|found| record.told.as_ref() == Some(&found.version)),
            found,
            result: record.result,
        }
    }

    /// Whether a day has passed since the last answer.
    pub fn update_is_due(&self) -> bool {
        let checked_at = lock(&self.updates.record).checked_at;
        let since = |at: i64| now() - at;
        self.updates.source.is_some()
            && checked_at.is_none_or(|at| since(at) >= DAY || since(at) < 0)
            && since(*lock(&self.updates.tried_at)) >= AGAIN
    }

    pub async fn check_for_update(&self) -> Result<UpdateNews> {
        *lock(&self.updates.tried_at) = now();
        if let Some(source) = &self.updates.source {
            let latest = source.latest().await?;
            self.change_updates(|record| {
                record.checked_at = Some(now());
                record.latest = latest;
            });
        }
        Ok(self.update_news())
    }

    /// The user has read about the new version and the last installation.
    pub fn update_was_seen(&self) {
        let found = self.update_news().found;
        self.change_updates(|record| {
            if let Some(found) = found {
                record.told = Some(found.version);
            }
            if let Some(result) = &mut record.result {
                result.seen = true;
            }
        });
    }

    /// To be called just before the program is replaced.
    pub fn update_begins(&self, version: &str) {
        self.change_updates(|record| record.installing = Some(version.to_owned()));
    }

    fn change_updates(&self, change: impl FnOnce(&mut Record)) {
        let mut record = lock(&self.updates.record);
        change(&mut record);
        save(&self.home, &record);
    }
}
