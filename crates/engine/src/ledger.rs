//! Writes down what requests to models used and cost: one line for each, one
//! file for each month, on this computer only. Nothing of their content.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use owo_git_domain::prices::{Price, official_price};
use owo_git_domain::time::rfc3339;
use owo_git_domain::usage::{Feature, Record, Tokens};

use crate::ai::{Bill, Connected};
use crate::error::Result;
use crate::store::{Home, read_json, write_json};

/// Prices the user entered, by provider and model.
type OwnPrices = BTreeMap<String, BTreeMap<String, Price>>;

pub struct Ledger {
    folder: PathBuf,
    prices_file: PathBuf,
    prices: Mutex<OwnPrices>,
    /// Two lines must not be mixed. Remembers when a provider was last used.
    writing: Mutex<BTreeMap<String, i64>>,
}

impl Ledger {
    pub fn open(home: &Home) -> Result<Self> {
        let prices_file = home.config.join("prices.json");
        Ok(Ledger {
            folder: home.data.join("usage"),
            prices: Mutex::new(read_json(&prices_file)?.unwrap_or_default()),
            prices_file,
            writing: Mutex::default(),
        })
    }

    pub fn own_price(&self, provider: &str, model: &str) -> Option<Price> {
        let prices = self.prices.lock().unwrap_or_else(PoisonError::into_inner);
        prices.get(provider)?.get(model).copied()
    }

    /// `None` goes back to the published price.
    pub fn set_price(&self, provider: &str, model: &str, price: Option<Price>) -> Result<()> {
        let mut prices = self.prices.lock().unwrap_or_else(PoisonError::into_inner);
        let mut next = prices.clone();
        let models = next.entry(provider.to_owned()).or_default();
        match price {
            Some(price) => models.insert(model.to_owned(), price),
            None => models.remove(model),
        };
        write_json(&self.prices_file, &next)?;
        *prices = next;
        Ok(())
    }

    /// Begins an entry. It is written when it goes away, whether the request
    /// succeeded, failed, or was stopped. For Go readers: like `defer`.
    pub fn begin<'a>(
        &'a self,
        model: &'a Connected,
        project: &'a str,
        feature: Feature,
    ) -> Entry<'a> {
        Entry {
            ledger: self,
            model,
            project,
            feature,
            bill: Bill::default(),
        }
    }

    fn write(&self, record: &Record) -> Result<()> {
        let mut line = serde_json::to_vec(record).map_err(std::io::Error::from)?;
        line.push(b'\n');
        std::fs::create_dir_all(&self.folder)?;
        let file = self.folder.join(format!("{}.jsonl", month(record.at)));
        let mut options = std::fs::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut last = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        last.insert(record.provider.clone(), record.at);
        Ok(options.open(file)?.write_all(&line)?)
    }

    /// When a provider was last used since the program started, or zero.
    pub fn last_use(&self, provider: &str) -> i64 {
        let last = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        last.get(provider).copied().unwrap_or(0)
    }

    /// What requests with one key of a provider cost since then, and how many of
    /// them have no known cost.
    pub fn spent(&self, provider: &str, key: &str, since: i64) -> Result<(u64, u64)> {
        let (mut cost, mut unknown) = (0, 0);
        for record in self.records(since, i64::from(u32::MAX))? {
            if record.provider != provider || record.key != key || record.local {
                continue;
            }
            let later = || {
                let price = self.own_price(provider, &record.model)?;
                Some(price.cost(&record.tokens?))
            };
            match record.cost.or_else(later) {
                Some(more) => cost += more,
                None => unknown += 1,
            }
        }
        Ok((cost, unknown))
    }

    /// Everything from one moment to another, oldest first.
    pub fn records(&self, from: i64, to: i64) -> Result<Vec<Record>> {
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
        let mut records = Vec::new();
        let mut damaged = 0;
        for file in files {
            for line in String::from_utf8_lossy(&std::fs::read(file)?).lines() {
                match serde_json::from_str::<Record>(line) {
                    Ok(record) if (from..to).contains(&record.at) => records.push(record),
                    Ok(_) => {}
                    // The computer went off while it was written, for example.
                    Err(_) => damaged += 1,
                }
            }
        }
        if damaged > 0 {
            tracing::warn!(damaged, "lines of the usage skipped");
        }
        Ok(records)
    }
}

/// Seconds since 1970.
pub fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.unwrap_or_default().as_secs() as i64
}

/// `2026-12`, in UTC.
fn month(at: i64) -> String {
    rfc3339(at)[..7].to_owned()
}

/// A request that is under way.
pub struct Entry<'a> {
    ledger: &'a Ledger,
    model: &'a Connected,
    project: &'a str,
    feature: Feature,
    pub bill: Bill,
}

impl Entry<'_> {
    pub fn record(&self) -> Record {
        let Connected {
            provider,
            key_id,
            name,
            local,
            official,
            ..
        } = self.model;
        let at = now();
        let model = self.bill.model.as_ref().unwrap_or(name);
        let price = |tokens: &Tokens| {
            if *local {
                return Some(Price::FREE);
            }
            let own = self.ledger.own_price(provider, model);
            // Somebody else's service may have any price.
            own.or_else(|| official_price(provider, model, tokens, at).filter(|_| *official))
        };
        let tokens = self.bill.tokens;
        let cost = match tokens {
            Some(tokens) => price(&tokens).map(|price| price.cost(&tokens)),
            None => local.then_some(0),
        };
        Record {
            at,
            project: self.project.to_owned(),
            provider: (*provider).to_owned(),
            key: key_id.clone(),
            model: model.clone(),
            local: *local,
            feature: self.feature,
            tokens,
            cost,
        }
    }
}

impl Drop for Entry<'_> {
    fn drop(&mut self) {
        // A request that was refused at the door costs nothing.
        if !self.bill.reached {
            return;
        }
        if let Err(error) = self.ledger.write(&self.record()) {
            tracing::warn!(%error, "usage not written down");
        }
    }
}
