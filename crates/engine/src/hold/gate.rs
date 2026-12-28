//! How the hook that holds commands finds this service, and how each knows the
//! other.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::keyed::{new_key, same};
use crate::store::{Home, read_json, write_json};

const FILE: &str = "gate.json";

/// While this file is there, somebody is asked. No `Debug`, so that neither key
/// can get into the log.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gate {
    pub port: u16,
    /// The hook shows it. It is good for nothing but a question.
    pub key: String,
    /// The service shows it, or else its answer does not count. After a crash,
    /// another program could listen there and say yes to everything.
    pub answer: String,
}

fn file(home: &Home) -> PathBuf {
    home.data.join(FILE)
}

impl Gate {
    pub(super) fn new(port: u16) -> Result<Gate> {
        let (key, answer) = (new_key()?, new_key()?);
        Ok(Gate { port, key, answer })
    }

    pub fn open(home: &Home, port: u16) -> Result<Gate> {
        let gate = Gate::new(port)?;
        write_json(&file(home), &gate)?;
        Ok(gate)
    }

    /// `None` if nobody is there, whatever the reason.
    pub fn find(home: &Home) -> Option<Gate> {
        read_json(&file(home)).ok()?
    }

    pub fn accepts(&self, key: &str) -> bool {
        same(&self.key, key)
    }

    /// Another service may be there by now, and that one stays.
    pub fn close(&self, home: &Home) {
        if Gate::find(home).is_some_and(|other| other.key == self.key) {
            let _ = std::fs::remove_file(file(home));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gate_belongs_to_one_service() {
        let folder = tempfile::tempdir().unwrap();
        let home = Home::isolated_in(folder.path());
        assert!(Gate::find(&home).is_none());
        let first = Gate::open(&home, 1).unwrap();
        let second = Gate::open(&home, 2).unwrap();
        assert!(first.accepts(&first.key) && !first.accepts(&second.key));
        assert!(!first.accepts(&first.answer) && !first.accepts(""));
        first.close(&home);
        assert_eq!(Gate::find(&home).unwrap().port, 2);
        second.close(&home);
        assert!(Gate::find(&home).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn nobody_else_can_read_the_keys() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let home = Home::isolated_in(folder.path());
        Gate::open(&home, 1).unwrap();
        let rights = std::fs::metadata(file(&home)).unwrap().permissions();
        assert_eq!(rights.mode() & 0o077, 0);
    }
}
