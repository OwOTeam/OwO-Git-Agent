//! A keyring that is only in memory, and that can be out of order.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use owo_git_engine::store::{Answer, Keyring, Refusal};

/// Which calls get a refusal instead of an answer.
#[derive(Default)]
struct Trouble {
    refusal: Option<Refusal>,
    /// Works for so many calls before it begins.
    after: usize,
    /// So many are refused.
    times: usize,
    /// Only for entries whose name is this.
    only: Option<String>,
    /// Reading works all the same.
    reads: bool,
}

#[derive(Default)]
pub struct FakeKeyring {
    entries: Mutex<BTreeMap<String, String>>,
    trouble: Mutex<Trouble>,
    asked: Mutex<usize>,
}

impl FakeKeyring {
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    pub fn with(id: &str, secret: &str) -> Arc<Self> {
        let keyring = FakeKeyring::new();
        keyring.put(id, secret);
        keyring
    }

    pub fn put(&self, id: &str, secret: &str) {
        let mut entries = self.entries.lock().unwrap();
        entries.insert(id.to_owned(), secret.to_owned());
    }

    pub fn entry(&self, id: &str) -> Option<String> {
        self.entries.lock().unwrap().get(id).cloned()
    }

    /// How often it was asked for anything since the last time.
    pub fn asked(&self) -> usize {
        std::mem::take(&mut self.asked.lock().unwrap())
    }

    pub fn works(&self) {
        *self.trouble.lock().unwrap() = Trouble::default();
    }

    pub fn always(&self, refusal: Refusal) {
        self.for_a_while(refusal, 0, usize::MAX);
    }

    pub fn for_a_while(&self, refusal: Refusal, after: usize, times: usize) {
        *self.trouble.lock().unwrap() = Trouble {
            refusal: Some(refusal),
            after,
            times,
            ..Trouble::default()
        };
    }

    pub fn only_about(&self, id: &str, refusal: Refusal) {
        self.always(refusal);
        self.trouble.lock().unwrap().only = Some(id.to_owned());
    }

    /// What is there can be read, and nothing can be changed.
    pub fn takes_nothing(&self, refusal: Refusal) {
        self.always(refusal);
        self.trouble.lock().unwrap().reads = true;
    }

    fn answers(&self, id: &str, reads: bool) -> Answer<()> {
        *self.asked.lock().unwrap() += 1;
        let mut trouble = self.trouble.lock().unwrap();
        let Some(refusal) = trouble.refusal else {
            return Ok(());
        };
        if trouble.only.as_deref().is_some_and(|only| only != id) || (reads && trouble.reads) {
            return Ok(());
        }
        if trouble.after > 0 {
            trouble.after -= 1;
            return Ok(());
        }
        if trouble.times == 0 {
            return Ok(());
        }
        trouble.times -= 1;
        Err(refusal)
    }
}

impl Keyring for FakeKeyring {
    fn read(&self, id: &str) -> Answer<String> {
        self.answers(id, true)?;
        self.entry(id).ok_or(Refusal::NoEntry)
    }

    fn write(&self, id: &str, secret: &str) -> Answer<()> {
        self.answers(id, false)?;
        self.put(id, secret);
        Ok(())
    }

    fn delete(&self, id: &str) -> Answer<()> {
        self.answers(id, false)?;
        let gone = self.entries.lock().unwrap().remove(id);
        gone.map(drop).ok_or(Refusal::NoEntry)
    }
}
