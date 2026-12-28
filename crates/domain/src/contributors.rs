//! Adds up who did how much and when, from `git log --numstat`.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::time::rfc3339;
use crate::zone::Zone;

/// Names follow the `.mailmap` of the project, if it has one.
pub const CONTRIBUTORS_FORMAT: &str = "--format=%x1e%aN%x1f%aE%x1f%at";

/// Names that many people have on a new computer say nothing about who it was.
const COMMON_NAMES: &[&str] = &[
    "root",
    "user",
    "admin",
    "administrator",
    "unknown",
    "ubuntu",
];
/// Large projects have thousands. The rest is only counted.
const MOST_PEOPLE: usize = 100;
const DAY: i64 = 24 * 60 * 60;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Week {
    /// The Monday, such as `2026-12-21`.
    pub start: String,
    pub commits: u32,
    pub added: u64,
    pub removed: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Person {
    /// As in the latest commit.
    pub name: String,
    /// All addresses that were counted together.
    pub emails: Vec<String>,
    pub commits: u32,
    pub added: u64,
    pub removed: u64,
    /// Only weeks with commits, oldest first.
    pub weeks: Vec<Week>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Contributors {
    /// Most commits first.
    pub people: Vec<Person>,
    /// How many are not listed.
    pub others: usize,
    pub commits: u32,
}

struct Entry {
    name: String,
    email: String,
    time: i64,
    added: u64,
    removed: u64,
}

/// `output` starts with the newest commit.
pub fn gather(output: &[u8]) -> Contributors {
    gather_in(output, &Zone::default())
}

/// Use the calendar date where the history is being read.
pub fn gather_in(output: &[u8], zone: &Zone) -> Contributors {
    let text = String::from_utf8_lossy(output);
    let entries: Vec<Entry> = text.split('\x1e').filter_map(read).collect();
    let mut groups = Groups::default();
    let ids: Vec<usize> = entries
        .iter()
        .map(|entry| groups.add(&keys(&entry.name, &entry.email)))
        .collect();

    // Ordered, so that people with as many commits always come in the same order.
    let mut people: BTreeMap<usize, (Person, BTreeMap<i64, Week>)> = BTreeMap::new();
    for (entry, id) in entries.iter().zip(ids) {
        let (person, weeks) = people.entry(groups.top(id)).or_default();
        if person.commits == 0 {
            person.name.clone_from(&entry.name);
        }
        if !person.emails.contains(&entry.email) {
            person.emails.push(entry.email.clone());
        }
        person.commits += 1;
        person.added += entry.added;
        person.removed += entry.removed;
        let monday = monday(zone.midnight(entry.time));
        let week = weeks.entry(monday).or_default();
        week.start = rfc3339(monday)[..10].to_owned();
        week.commits += 1;
        week.added += entry.added;
        week.removed += entry.removed;
    }
    let mut people: Vec<Person> = people
        .into_values()
        .map(|(mut person, weeks)| {
            person.weeks = weeks.into_values().collect();
            person
        })
        .collect();
    people.sort_by_key(|person| std::cmp::Reverse(person.commits));
    let others = people.len().saturating_sub(MOST_PEOPLE);
    people.truncate(MOST_PEOPLE);
    Contributors {
        people,
        others,
        commits: entries.len() as u32,
    }
}

/// One commit: a line about it, and one line for each file.
fn read(part: &str) -> Option<Entry> {
    let mut lines = part.lines();
    let mut fields = lines.next()?.split('\x1f');
    let mut entry = Entry {
        name: fields.next()?.trim().to_owned(),
        email: fields.next()?.trim().to_lowercase(),
        time: fields.next()?.parse().ok()?,
        added: 0,
        removed: 0,
    };
    for line in lines {
        // `-` stands for a binary file, which has no lines.
        let mut numbers = line.split('\t').map(|field| field.parse().unwrap_or(0));
        entry.added += numbers.next().unwrap_or(0);
        entry.removed += numbers.next().unwrap_or(0);
    }
    Some(entry)
}

fn monday(time: i64) -> i64 {
    // The first of January 1970 was a Thursday.
    let days = time.div_euclid(DAY) + 3;
    (days.div_euclid(7) * 7 - 3) * DAY
}

/// Commits that share one of these come from the same person.
fn keys(name: &str, email: &str) -> Vec<String> {
    let mut keys = Vec::new();
    if !email.is_empty() {
        keys.push(format!("email {email}"));
    }
    let name = name.to_lowercase();
    if !name.is_empty() && !COMMON_NAMES.contains(&name.as_str()) {
        keys.push(format!("name {name}"));
    }
    // GitHub hides an address behind `12345+login@users.noreply.github.com`.
    if let Some(user) = email.strip_suffix("@users.noreply.github.com") {
        let login = user.split_once('+').map_or(user, |(_, login)| login);
        keys.push(format!("name {login}"));
    }
    keys
}

/// Joins identities step by step: A and B by address, B and C by name.
#[derive(Default)]
struct Groups {
    /// Each identity points to an older one of the same person, or to itself.
    parents: Vec<usize>,
    known: HashMap<String, usize>,
}

impl Groups {
    fn add(&mut self, keys: &[String]) -> usize {
        let known: Vec<usize> = keys
            .iter()
            .filter_map(|key| self.known.get(key).copied())
            .map(|id| self.top(id))
            .collect();
        let id = known.iter().copied().min().unwrap_or(self.parents.len());
        if id == self.parents.len() {
            self.parents.push(id);
        }
        for other in known {
            self.parents[other] = id;
        }
        for key in keys {
            self.known.insert(key.clone(), id);
        }
        id
    }

    fn top(&self, mut id: usize) -> usize {
        while self.parents[id] != id {
            id = self.parents[id];
        }
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Monday, 21 December 2026, 12:00.
    const MONDAY: i64 = 1_797_854_400;

    fn log(commits: &[(&str, &str, i64, &str)]) -> Contributors {
        let text: String = commits
            .iter()
            .map(|(name, email, time, files)| format!("\x1e{name}\x1f{email}\x1f{time}\n\n{files}"))
            .collect();
        gather(text.as_bytes())
    }

    #[test]
    fn sunday_and_monday_depend_on_the_viewers_clock() {
        let start = MONDAY - 12 * 3600;
        let raw = format!(
            "\x1eAnn\x1fa@x\x1f{}\n\n3\t1\ta\n\x1eAnn\x1fa@x\x1f{}\n\n1\t2\tb\n",
            start - 1,
            start - 3601
        );
        let east = gather_in(raw.as_bytes(), &Zone::fixed(60));
        let west = gather_in(raw.as_bytes(), &Zone::fixed(-60));
        assert_eq!(east.people[0].weeks[0].start, "2026-12-14");
        assert_eq!(east.people[0].weeks[1].start, "2026-12-21");
        assert_eq!(east.people[0].weeks[1].added, 3);
        assert_eq!(west.people[0].weeks[0].commits, 2);
    }

    #[test]
    fn adds_up_lines_and_weeks() {
        let found = log(&[
            (
                "Ann",
                "a@x",
                MONDAY + 6 * DAY,
                "3\t1\ta.rs\n-\t-\tlogo.png\n",
            ),
            ("Ann", "a@x", MONDAY, "2\t0\tb.rs\n"),
            ("Ann", "a@x", MONDAY - DAY, "1\t1\tb.rs\n"),
            ("Bob", "b@x", MONDAY, ""),
        ]);
        assert_eq!((found.commits, found.others), (4, 0));
        let ann = &found.people[0];
        assert_eq!((ann.commits, ann.added, ann.removed), (3, 6, 2));
        let weeks: Vec<_> = ann
            .weeks
            .iter()
            .map(|week| (week.start.as_str(), week.commits, week.added))
            .collect();
        assert_eq!(weeks, [("2026-12-14", 1, 1), ("2026-12-21", 2, 5)]);
        assert_eq!(found.people[1].name, "Bob");
    }

    #[test]
    fn one_person_with_several_addresses_is_one() {
        let found = log(&[
            ("Ann Lee", "ann@work", MONDAY, ""),
            ("annlee", "7+annlee@users.noreply.github.com", MONDAY, ""),
            ("ANN LEE", "ann@home", MONDAY, ""),
            ("Ann Lee", "ann@home", MONDAY, ""),
            ("annlee", "ann@home", MONDAY, ""),
        ]);
        assert_eq!(found.people.len(), 1);
        assert_eq!(found.people[0].name, "Ann Lee");
        assert_eq!(found.people[0].emails.len(), 3);
        assert_eq!(found.people[0].commits, 5);
    }

    #[test]
    fn common_names_do_not_join_people() {
        let found = log(&[("root", "a@x", MONDAY, ""), ("root", "b@x", MONDAY, "")]);
        assert_eq!(found.people.len(), 2);
    }

    #[test]
    fn a_project_without_commits_has_nobody() {
        assert_eq!(gather(b""), Contributors::default());
    }
}
