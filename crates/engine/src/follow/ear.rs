//! How the program of a hook finds this service, and proves that it may speak.
//!
//! The token of the interface opens everything, so it has no business here. This
//! key is good for one thing: saying a step. It is new whenever the service
//! starts. No setting and no command line of an agent holds it.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::keyed::new_key;
use crate::store::{Home, read_json, write_json};

const FILE: &str = "ear.json";

/// While this file is there, somebody listens. Without it, the program of the
/// hook ends at once. No `Debug`, so that the key cannot get into the log.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ear {
    pub port: u16,
    pub key: String,
}

fn file(home: &Home) -> PathBuf {
    home.data.join(FILE)
}

impl Ear {
    pub fn open(home: &Home, port: u16) -> Result<Ear> {
        let key = new_key()?;
        let ear = Ear { port, key };
        write_json(&file(home), &ear)?;
        Ok(ear)
    }

    /// `None` if nobody listens, whatever the reason.
    pub fn find(home: &Home) -> Option<Ear> {
        read_json(&file(home)).ok()?
    }

    /// Takes as long for a wrong key as for the right one.
    pub fn accepts(&self, key: &str) -> bool {
        let pairs = self.key.bytes().zip(key.bytes());
        let differences = pairs.fold(0, |found, (a, b)| found | (a ^ b));
        self.key.len() == key.len() && differences == 0
    }

    /// Another service may listen by now, and that one stays.
    pub fn close(&self, home: &Home) {
        if Ear::find(home).is_some_and(|other| other.key == self.key) {
            let _ = std::fs::remove_file(file(home));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_good_for_one_service() {
        let folder = tempfile::tempdir().unwrap();
        let home = Home::isolated_in(folder.path());
        assert!(Ear::find(&home).is_none());
        let first = Ear::open(&home, 1).unwrap();
        let second = Ear::open(&home, 2).unwrap();
        assert!(first.accepts(&first.key) && !first.accepts(&second.key));
        assert!(!first.accepts("") && !first.accepts(&first.key[1..]));
        // The first one ends later than the second one began.
        first.close(&home);
        assert_eq!(Ear::find(&home).unwrap().port, 2);
        second.close(&home);
        assert!(Ear::find(&home).is_none());
        std::fs::write(file(&home), "{ broken").unwrap();
        assert!(Ear::find(&home).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn nobody_else_can_read_the_key() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let home = Home::isolated_in(folder.path());
        Ear::open(&home, 1).unwrap();
        let rights = std::fs::metadata(file(&home)).unwrap().permissions();
        assert_eq!(rights.mode() & 0o077, 0);
    }
}
