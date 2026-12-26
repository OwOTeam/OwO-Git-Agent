//! The numbers of one agent, in memory and in files of their own (ADR-0065).
//! The files are only ever added to. An answer that stands there twice counts
//! once, so nothing is lost or doubled if the program ends in between.
//!
//! They stay for good. Agents delete old conversations, and then nothing else
//! knows what a project has used since its beginning (ADR-0073).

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
const RULE: u32 = 2;
/// So much is read before the places are written down. Without them, only that
/// much has to be read again.
const SAVED_EVERY: u64 = 64 * 1024 * 1024;
/// The last day of the year 9999.
pub(super) const FAR: i64 = 253_402_300_799;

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
    /// Moments of portions that may not have reached the disk yet.
    unsynced: Vec<i64>,
}

impl Shelf {
    pub fn open(folder: PathBuf) -> Result<Self> {
        let journal = Journal::new(folder.clone());
        let mut answers = Answers::default();
        // The program before this one may have ended before it was sure.
        let mut unsynced = Vec::new();
        for portion in journal.between(0, FAR, |portion: &Portion| portion.at)? {
            unsynced.push(portion.at);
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
            unsynced,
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

    /// Numbers first: whoever reads a record twice only wastes time. After an
    /// error, this shelf knows answers that are not on the disk, and would never
    /// write them down. So it has to be opened again.
    pub fn keep(
        &mut self,
        record: String,
        portions: Vec<Portion>,
        counted: Counted,
        read: u64,
    ) -> Result<()> {
        for portion in portions {
            if let Some(news) = self.answers.add(portion) {
                self.unsynced.push(news.at);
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
        // A place that outlives its numbers would hide them for ever.
        self.journal.sync(&self.unsynced)?;
        self.unsynced.clear();
        let text = serde_json::to_vec(&self.places).map_err(std::io::Error::from)?;
        write_private(&self.folder.join("read.json"), &text)?;
        self.unsaved = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use owo_git_domain::usage::talks::{Answer, Held};

    use super::*;

    #[test]
    fn a_place_never_outlives_its_numbers() {
        let folder = tempfile::tempdir().unwrap();
        let mut shelf = Shelf::open(folder.path().to_owned()).unwrap();
        let portion = Portion {
            at: 5,
            held: Held::default(),
            answers: vec![Answer(1, 5, [1; 5])],
        };
        let counted = Counted::default();
        shelf
            .keep("a".to_owned(), vec![portion], counted, 1)
            .unwrap();
        // The numbers are gone before anybody was sure of them.
        std::fs::remove_file(folder.path().join("1970-01.jsonl")).unwrap();
        assert!(shelf.save().is_err());
        assert!(!folder.path().join("read.json").exists());
    }
}
