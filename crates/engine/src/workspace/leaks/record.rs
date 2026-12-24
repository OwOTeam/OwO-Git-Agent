//! What is known about the history of a project, as it is kept in a file. There
//! is no secret in it, only where one is and how it begins.

use std::collections::{BTreeMap, BTreeSet};

use owo_git_domain::leaks::{Answer, Case, RULES, Reach};
use owo_git_domain::secrets::Kind;
use serde::{Deserialize, Serialize};

/// Enough for a person to work through.
const MOST_LEAKS: usize = 500;
const MOST_PLACES: usize = 20;
const MOST_UNREAD: usize = 50;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Record {
    /// The rules it was looked at with.
    pub rules: u32,
    /// The last commits up to which everything was looked at.
    pub seen: Vec<String>,
    /// Where a clone without the older commits ends, as a digest.
    pub cut_at: String,
    /// What is being looked at. It goes on here after a restart.
    pub job: Option<Job>,
    pub failure: Option<Failure>,
    /// Files with settings that are no text.
    pub unread: BTreeSet<String>,
    pub leaks: Vec<Leak>,
    /// Found after the list was full.
    pub more: usize,
    /// Who can read what is on each remote.
    pub readers: BTreeMap<String, Reach>,
    pub readers_at: u64,
    pub tags_at: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Job {
    pub ends: Vec<String>,
    pub without: Vec<String>,
    pub done: usize,
    /// None until they are counted.
    pub total: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Failure {
    pub code: String,
    pub at: u64,
}

/// One secret, wherever it is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Leak {
    /// A digest with a key of this computer.
    pub id: String,
    pub kind: Kind,
    pub service: Option<String>,
    pub hint: String,
    pub certain: bool,
    /// The newest first. If there are too many, the last one is still the oldest.
    pub places: Vec<Spot>,
    pub more_places: usize,
    /// Names of the remotes it was pushed to. It stays there for good, also if
    /// the branch is deleted.
    pub remotes: BTreeSet<String>,
    #[serde(default)]
    pub answer: Answer,
    #[serde(default)]
    pub answered_at: u64,
    #[serde(default)]
    pub told_at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Spot {
    pub commit: String,
    pub path: String,
    pub line: usize,
    /// Under this id, the user can have said that it is not a secret.
    pub mark: String,
}

impl Leak {
    fn take_in(&mut self, other: Leak) {
        self.certain |= other.certain;
        self.more_places += other.more_places;
        for spot in other.places {
            let known = |one: &Spot| {
                (&one.commit, &one.path, one.line) == (&spot.commit, &spot.path, spot.line)
            };
            if self.places.iter().any(known) {
                continue;
            }
            if self.places.len() == MOST_PLACES {
                self.places.pop();
                self.more_places += 1;
            }
            self.places.push(spot);
        }
    }
}

/// Adds a finding to the others. Returns how many did not fit.
pub(super) fn add(leaks: &mut Vec<Leak>, new: Leak) -> usize {
    if let Some(known) = leaks.iter_mut().find(|one| one.id == new.id) {
        known.take_in(new);
        return 0;
    }
    if leaks.len() < MOST_LEAKS {
        leaks.push(new);
        return 0;
    }
    // A key is worth more than another word that could be a password.
    let unsure = |one: &Leak| !one.certain && one.answer == Answer::Open;
    if new.certain
        && let Some(at) = leaks.iter().rposition(unsure)
    {
        leaks[at] = new;
    }
    1
}

impl Record {
    /// Compares the repository with what was looked at. Afterwards, `job` says
    /// what is left to do.
    pub fn begin(&mut self, ends: &[String], cut_at: &str) {
        if self.rules != RULES || self.cut_at != cut_at {
            self.rules = RULES;
            cut_at.clone_into(&mut self.cut_at);
            self.seen.clear();
            self.job = None;
            self.unread.clear();
            self.more = 0;
            for leak in &mut self.leaks {
                leak.more_places = 0;
                // What was pushed is known, also if Git has forgotten the commit.
                if leak.remotes.is_empty() {
                    leak.places.clear();
                }
            }
        }
        if self.job.is_none() && self.seen != ends {
            self.job = Some(Job {
                ends: ends.to_vec(),
                without: self.seen.clone(),
                ..Job::default()
            });
        }
    }

    pub fn take_in(&mut self, leaks: Vec<Leak>, more: usize, unread: Vec<String>) {
        self.more += more;
        for leak in leaks {
            self.more += add(&mut self.leaks, leak);
        }
        for path in unread {
            if self.unread.len() < MOST_UNREAD {
                self.unread.insert(path);
            }
        }
    }

    pub fn finish(&mut self) {
        if let Some(job) = self.job.take() {
            self.seen = job.ends;
        }
        // Not recognized any more, or only in commits that are gone.
        self.leaks.retain(|leak| !leak.places.is_empty());
    }

    /// Who can have seen it.
    pub fn reach(&self, leak: &Leak) -> Reach {
        let on = leak.remotes.iter();
        let read = on.map(|name| self.readers.get(name).copied().unwrap_or(Reach::Unknown));
        read.max().unwrap_or(Reach::Local)
    }

    /// `is_marked` tells whether the user said that a place holds no secret.
    pub fn case(&self, leak: &Leak, is_marked: &dyn Fn(&str) -> bool) -> Case {
        let marked = leak.places.iter().any(|spot| is_marked(&spot.mark));
        Case {
            certain: leak.certain,
            reach: self.reach(leak),
            answer: if marked {
                Answer::NotSecret
            } else {
                leak.answer
            },
            answered_at: leak.answered_at,
            told_at: leak.told_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leak(id: &str, certain: bool, commit: usize) -> Leak {
        Leak {
            id: id.to_owned(),
            kind: Kind::Key,
            service: None,
            hint: String::new(),
            certain,
            places: vec![Spot {
                commit: commit.to_string(),
                path: "a".to_owned(),
                line: 1,
                mark: id.to_owned(),
            }],
            more_places: 0,
            remotes: BTreeSet::new(),
            answer: Answer::Open,
            answered_at: 0,
            told_at: None,
        }
    }

    #[test]
    fn the_same_secret_is_one_entry_and_keeps_its_oldest_place() {
        let mut leaks = Vec::new();
        for commit in 0..30 {
            assert_eq!(add(&mut leaks, leak("x", true, commit)), 0);
        }
        add(&mut leaks, leak("x", true, 29));
        assert_eq!((leaks.len(), leaks[0].places.len()), (1, MOST_PLACES));
        assert_eq!(leaks[0].more_places, 10);
        assert_eq!(leaks[0].places[0].commit, "0");
        assert_eq!(leaks[0].places[MOST_PLACES - 1].commit, "29");
    }

    #[test]
    fn a_key_finds_room_in_a_full_list() {
        let mut leaks = Vec::new();
        for index in 0..MOST_LEAKS {
            add(&mut leaks, leak(&index.to_string(), false, 0));
        }
        assert_eq!(add(&mut leaks, leak("guess", false, 0)), 1);
        assert_eq!(add(&mut leaks, leak("key", true, 0)), 1);
        assert!(leaks.iter().any(|one| one.id == "key"));
        assert!(leaks.iter().all(|one| one.id != "guess"));
        assert_eq!(leaks.len(), MOST_LEAKS);
    }

    #[test]
    fn new_rules_mean_looking_at_everything_again() {
        let ends = vec!["a".to_owned()];
        let mut record = Record::default();
        record.begin(&ends, "");
        record.take_in(vec![leak("here", true, 1)], 0, Vec::new());
        let mut pushed = leak("there", true, 1);
        pushed.remotes.insert("origin".to_owned());
        record.take_in(vec![pushed], 0, Vec::new());
        record.finish();
        assert_eq!((&record.seen, record.leaks.len()), (&ends, 2));
        record.begin(&ends, "");
        assert_eq!(record.job, None);

        record.rules = 0;
        record.begin(&ends, "");
        assert_eq!(record.job.as_ref().unwrap().without, Vec::<String>::new());
        record.finish();
        let left: Vec<&str> = record.leaks.iter().map(|one| one.id.as_str()).collect();
        assert_eq!(left, ["there"]);
    }

    #[test]
    fn a_remote_nobody_can_ask_about_counts_as_unknown() {
        let mut record = Record::default();
        let mut one = leak("x", true, 1);
        assert_eq!(record.reach(&one), Reach::Local);
        one.remotes.insert("origin".to_owned());
        assert_eq!(record.reach(&one), Reach::Unknown);
        record.readers.insert("origin".to_owned(), Reach::Private);
        assert_eq!(record.reach(&one), Reach::Private);
        one.remotes.insert("mirror".to_owned());
        record.readers.insert("mirror".to_owned(), Reach::Public);
        assert_eq!(record.reach(&one), Reach::Public);
        let marked = record.case(&one, &|mark| mark == "x");
        assert_eq!(marked.answer, Answer::NotSecret);
    }
}
