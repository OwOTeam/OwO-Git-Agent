//! The numbers of one agent, in memory and in files of their own (ADR-0065).
//! The files are only ever added to. An answer that stands there twice counts
//! once, so nothing is lost or doubled if the program ends in between.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use owo_git_domain::usage::talks::{Answers, Portion};
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::journal::Journal;
use crate::store::write_private;
use crate::talks::Counted;

/// Raise it when more or something else is counted. Every record is read again
/// then, and what is known already does not count twice.
const RULE: u32 = 1;
/// So much is read before the places are written down. Without them, only that
/// much has to be read again.
const SAVED_EVERY: u64 = 64 * 1024 * 1024;
/// The last day of the year 9999.
const FAR: i64 = 253_402_300_799;

/// How far each record was counted. If this file is damaged or gone, all
/// records are read again.
#[derive(Default, Serialize, Deserialize)]
struct Places {
    rule: u32,
    records: BTreeMap<String, Counted>,
}

pub(super) struct Shelf {
    folder: PathBuf,
    journal: Journal,
    pub answers: Answers,
    places: Places,
    /// Bytes that were read since the places were written down.
    unsaved: u64,
}

impl Shelf {
    /// Months before `since` are deleted: no page shows them any more.
    pub fn open(folder: PathBuf, since: i64) -> Result<Self> {
        let journal = Journal::new(folder.clone());
        journal.forget_before(since);
        let mut answers = Answers::default();
        for portion in journal.between(0, FAR, |portion: &Portion| portion.at)? {
            answers.add(portion);
        }
        let places = std::fs::read(folder.join("read.json")).unwrap_or_default();
        let places: Places = serde_json::from_slice(&places).unwrap_or_default();
        // Somebody may have deleted the numbers and left the places.
        let fits = places.rule == RULE && !answers.is_empty();
        let empty = || Places {
            rule: RULE,
            ..Places::default()
        };
        Ok(Shelf {
            places: if fits { places } else { empty() },
            folder,
            journal,
            answers,
            unsaved: 0,
        })
    }

    pub fn place(&self, record: &str) -> Option<&Counted> {
        self.places.records.get(record)
    }

    /// Records that are gone. What they said is still true.
    pub fn retain(&mut self, records: &BTreeSet<&str>) {
        let all = &mut self.places.records;
        all.retain(|record, _| records.contains(&**record));
    }

    /// Numbers first: whoever reads a record twice only wastes time.
    pub fn keep(
        &mut self,
        record: String,
        portions: Vec<Portion>,
        counted: Counted,
        read: u64,
    ) -> Result<()> {
        for portion in portions {
            if let Some(news) = self.answers.add(portion) {
                self.journal.add(news.at, &news)?;
            }
        }
        self.places.records.insert(record, counted);
        self.unsaved += read;
        if self.unsaved >= SAVED_EVERY {
            self.save()?;
        }
        Ok(())
    }

    pub fn save(&mut self) -> Result<()> {
        if self.unsaved == 0 {
            return Ok(());
        }
        let text = serde_json::to_vec(&self.places).map_err(std::io::Error::from)?;
        write_private(&self.folder.join("read.json"), &text)?;
        self.unsaved = 0;
        Ok(())
    }
}
