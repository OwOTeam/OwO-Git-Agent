//! What Git says while it fetches or pushes: how far it is.
//!
//! What the server says is passed on behind `remote: `, in the language of the
//! server. There only the form of the numbers counts. A word may make the
//! picture better, but nothing depends on it.

use serde::Serialize;

/// What the user has asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Fetch,
    Pull,
    Push,
    Publish,
    Tag,
    Wiki,
    Submodule,
}

impl Kind {
    pub fn uploads(self) -> bool {
        matches!(self, Self::Push | Self::Publish | Self::Tag)
    }
}

/// What is being done right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// Another operation talks to the same remote.
    Waiting,
    Rehearsing,
    /// Looks for secrets in what would be sent.
    Checking,
    /// Keeps what is about to be replaced.
    Saving,
    Connecting,
    /// A program of the project looks at a push first. Nobody can tell from
    /// outside when it begins, so connecting belongs to it.
    Hook,
    /// Looks for what the other side does not have yet, and packs it.
    Packing,
    Uploading,
    Downloading,
    /// Everything is there, and the server works on it.
    Server,
    /// Everything is here, and Git puts it in order.
    Finishing,
    /// Files in the folder change.
    Files,
    /// It was cut off, and the server is asked what has arrived.
    Asking,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// Comes before packing, and takes much less time.
    Counting,
    Packing,
    Writing,
    Receiving,
    Resolving,
    /// Whatever the server does.
    There,
    /// Git LFS sends large files on its own, before Git does anything.
    Large,
    /// Files in the folder.
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub work: Work,
    /// Objects, not bytes.
    pub done: u64,
    /// Git does not always know it.
    pub total: Option<u64>,
    pub bytes: Option<u64>,
    /// Bytes in a second.
    pub speed: Option<u64>,
}

impl Progress {
    /// `None` if it says nothing about that.
    pub fn step(&self, kind: Kind) -> Option<Step> {
        Some(match self.work {
            Work::Counting | Work::Packing => Step::Packing,
            Work::Writing => Step::Uploading,
            Work::Receiving => Step::Downloading,
            Work::Resolving => Step::Finishing,
            Work::There if kind.uploads() => Step::Server,
            Work::There => Step::Packing,
            Work::Large if kind.uploads() => Step::Hook,
            Work::Large | Work::Other => return None,
        })
    }
}

/// One line of what Git writes for people.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Progress(Progress),
    /// The last word about sending: everything was handed over.
    AllSent,
    /// Belongs to the numbers. It would only be in the way of an error.
    Aside,
    /// Everything else, such as the reason why it did not work.
    Words,
}

// MATCHED: progress of Git and Git LFS. Never translate these.
const LOCAL: &[(&str, Work)] = &[
    ("Enumerating objects", Work::Counting),
    (COUNTING, Work::Counting),
    ("Compressing objects", Work::Packing),
    ("Writing objects", Work::Writing),
    ("Receiving objects", Work::Receiving),
    ("Unpacking objects", Work::Receiving),
    ("Resolving deltas", Work::Resolving),
    ("Checking connectivity", Work::Resolving),
    ("Uploading LFS objects", Work::Large),
    ("Downloading LFS objects", Work::Other),
    ("Checking out LFS objects", Work::Other),
    ("Filtering content", Work::Other),
    ("Updating files", Work::Other),
];
const COUNTING: &str = "Counting objects";

/// `goes_on` if the line ends so that the next one replaces it.
pub fn read(line: &str, goes_on: bool) -> Line {
    if let Some(told) = line.strip_prefix("remote: ") {
        let Some((title, numbers)) = told.rsplit_once(": ") else {
            return Line::Words;
        };
        let Some(mut numbers) = read_numbers(numbers.trim(), goes_on) else {
            return Line::Words;
        };
        // In other languages it is full twice. That is not worth a list.
        if title == COUNTING {
            numbers.total = None;
        }
        return Line::Progress(numbers.of(Work::There));
    }
    // MATCHED: "Total 65 (delta 61), reused 0 (delta 0), pack-reused 0"
    if line.starts_with("Total ") && line.contains(" (delta ") {
        return Line::AllSent;
    }
    // MATCHED: "Delta compression using up to 20 threads"
    if line.starts_with("Delta compression using ") {
        return Line::Aside;
    }
    let Some((title, numbers)) = line.split_once(": ") else {
        return Line::Words;
    };
    // A hook can count, too, and what it says may explain why it did not work.
    let Some((_, work)) = LOCAL.iter().find(|(name, _)| *name == title) else {
        return Line::Words;
    };
    let Some(mut numbers) = read_numbers(numbers.trim(), goes_on) else {
        return Line::Words;
    };
    // Otherwise the bar would be full before the packing begins.
    if *work == Work::Counting {
        numbers.total = None;
    }
    Line::Progress(numbers.of(*work))
}

struct Numbers {
    done: u64,
    total: Option<u64>,
    bytes: Option<u64>,
    speed: Option<u64>,
}

impl Numbers {
    fn of(self, work: Work) -> Progress {
        Progress {
            work,
            done: self.done,
            total: self.total,
            bytes: self.bytes,
            speed: self.speed,
        }
    }
}

/// Either `55% (131/236), 45.00 MiB | 2.10 MiB/s`, or only `236, done.` The
/// word at the end is in the language of whoever says it. If the line does not
/// go on, there is one: without it, somebody else is counting.
fn read_numbers(text: &str, goes_on: bool) -> Option<Numbers> {
    let mut parts = text.splitn(2, ", ");
    let count = parts.next()?;
    let rest = parts.next();
    if !goes_on && rest.is_none() {
        return None;
    }
    let (done, total) = match count.split_once("% (") {
        Some((percent, count)) => {
            let _: u64 = percent.parse().ok()?;
            let (done, total) = count.strip_suffix(')')?.split_once('/')?;
            (done.parse().ok()?, Some(total.parse().ok()?))
        }
        None if goes_on || rest.is_some_and(|rest| !rest.contains(' ')) => {
            (count.parse().ok()?, None)
        }
        None => return None,
    };
    let moved = rest.and_then(|rest| rest.split_once(" | "));
    let speed = moved.and_then(|(_, speed)| size(speed.split(", ").next()?.strip_suffix("/s")?));
    Some(Numbers {
        done,
        total,
        bytes: moved.and_then(|(bytes, _)| size(bytes)),
        speed,
    })
}

/// `45.00 MiB` or `281 bytes`.
fn size(text: &str) -> Option<u64> {
    let (number, unit) = text.split_once(' ')?;
    let unit: u64 = match unit {
        "byte" | "bytes" => 1,
        "KiB" => 1 << 10,
        "MiB" => 1 << 20,
        "GiB" => 1 << 30,
        _ => return None,
    };
    let (whole, hundredths) = number.split_once('.').unwrap_or((number, "0"));
    let whole: u64 = whole.parse().ok()?;
    let hundredths: u64 = hundredths.parse().ok()?;
    let rest = hundredths.checked_mul(unit)? / 100;
    whole.checked_mul(unit)?.checked_add(rest)
}

#[cfg(test)]
mod tests;
