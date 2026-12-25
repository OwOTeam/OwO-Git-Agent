//! What Git says while it fetches or pushes: how far it is.
//!
//! What the server says is passed on behind `remote: `, in the language of the
//! server. There only the form of the numbers counts, and never a word.

use serde::Serialize;

/// What the user has asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Fetch,
    Pull,
    Push,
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
    Packing,
    Writing,
    Receiving,
    Resolving,
    /// Whatever the server does.
    There,
    /// For example a program that sends large files on its own.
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
            Work::Packing => Step::Packing,
            Work::Writing => Step::Uploading,
            Work::Receiving => Step::Downloading,
            Work::Resolving => Step::Finishing,
            Work::There if kind == Kind::Push => Step::Server,
            Work::There => Step::Packing,
            Work::Other => return None,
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

// MATCHED: progress of Git. Never translate these.
const LOCAL: &[(&str, Work)] = &[
    ("Enumerating objects", Work::Packing),
    ("Counting objects", Work::Packing),
    ("Compressing objects", Work::Packing),
    ("Writing objects", Work::Writing),
    ("Receiving objects", Work::Receiving),
    ("Unpacking objects", Work::Receiving),
    ("Resolving deltas", Work::Resolving),
    ("Checking connectivity", Work::Resolving),
];

/// `goes_on` if the line ends so that the next one replaces it.
pub fn read(line: &str, goes_on: bool) -> Line {
    if let Some(told) = line.strip_prefix("remote: ") {
        let progress = told
            .rsplit_once(": ")
            .and_then(|(_, numbers)| read_numbers(numbers.trim(), goes_on));
        return progress.map_or(Line::Words, |numbers| {
            Line::Progress(numbers.of(Work::There))
        });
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
    let known = LOCAL.iter().find(|(name, _)| *name == title);
    let Some(numbers) = read_numbers(numbers.trim(), goes_on) else {
        return Line::Words;
    };
    match known {
        Some((_, work)) => Line::Progress(numbers.of(*work)),
        // A number alone can also be part of a message.
        None if numbers.total.is_some() => Line::Progress(numbers.of(Work::Other)),
        None => Line::Words,
    }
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
/// word at the end is in the language of whoever says it.
fn read_numbers(text: &str, goes_on: bool) -> Option<Numbers> {
    let mut parts = text.splitn(2, ", ");
    let count = parts.next()?;
    let rest = parts.next();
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
mod tests {
    use super::*;

    fn progress(line: &str, goes_on: bool) -> Progress {
        match read(line, goes_on) {
            Line::Progress(progress) => progress,
            other => panic!("{line}: {other:?}"),
        }
    }

    /// Written down from Git 2.56.1. The server speaks Chinese.
    #[test]
    fn reads_how_far_git_is() {
        let cases = [
            (
                "Enumerating objects: 116, done.",
                false,
                Work::Packing,
                116,
                None,
            ),
            (
                "Counting objects:   1% (2/116)",
                true,
                Work::Packing,
                2,
                Some(116),
            ),
            (
                "Compressing objects: 100% (65/65), done.",
                false,
                Work::Packing,
                65,
                Some(65),
            ),
            (
                "Writing objects:   3% (2/65)",
                true,
                Work::Writing,
                2,
                Some(65),
            ),
            (
                "Receiving objects:   0% (1/130)",
                true,
                Work::Receiving,
                1,
                Some(130),
            ),
            (
                "Resolving deltas: 100% (115/115), done.",
                false,
                Work::Resolving,
                115,
                Some(115),
            ),
            (
                "remote: Enumerating objects: 236",
                true,
                Work::There,
                236,
                None,
            ),
            (
                "remote: 枚举对象中: 65, 完成.        ",
                false,
                Work::There,
                65,
                None,
            ),
            (
                "remote: 对象计数中:   3% (2/65)        ",
                true,
                Work::There,
                2,
                Some(65),
            ),
            (
                "remote: 压缩对象中: 100% (65/65), 完成.        ",
                false,
                Work::There,
                65,
                Some(65),
            ),
            (
                "Uploading LFS objects:  50% (1/2), 5.0 MB | 1.0 MB/s",
                true,
                Work::Other,
                1,
                Some(2),
            ),
        ];
        for (line, goes_on, work, done, total) in cases {
            let found = progress(line, goes_on);
            assert_eq!(
                (found.work, found.done, found.total),
                (work, done, total),
                "{line}"
            );
            assert_eq!((found.bytes, found.speed), (None, None), "{line}");
        }
    }

    #[test]
    fn reads_how_much_has_moved() {
        let megabyte = 1 << 20;
        let half = progress(
            "Writing objects:  55% (131/236), 45.00 MiB | 2.10 MiB/s",
            true,
        );
        assert_eq!(half.bytes, Some(45 * megabyte));
        assert_eq!(half.speed, Some(2 * megabyte + megabyte / 10));
        let end = "Receiving objects: 100% (130/130), 1.50 GiB | 512.00 KiB/s, done.";
        let end = progress(end, false);
        assert_eq!(end.bytes, Some(1536 * megabyte));
        assert_eq!(end.speed, Some(megabyte / 2));
        let small = progress(
            "Writing objects: 100% (3/3), 281 bytes | 281.00 KiB/s, done.",
            false,
        );
        assert_eq!(small.bytes, Some(281));
    }

    #[test]
    fn knows_the_step() {
        let there = progress("remote: 压缩对象中:   3% (2/65)", true);
        assert_eq!(there.step(Kind::Push), Some(Step::Server));
        assert_eq!(there.step(Kind::Pull), Some(Step::Packing));
        let writing = progress("Writing objects:   3% (2/65)", true);
        assert_eq!(writing.step(Kind::Push), Some(Step::Uploading));
        let other = progress("Filtering content:  50% (1/2)", true);
        assert_eq!(other.step(Kind::Pull), None);
    }

    /// What explains a failure must stay.
    #[test]
    fn leaves_everything_else_alone() {
        let sent = "Total 65 (delta 61), reused 0 (delta 0), pack-reused 0 (from 0)";
        assert_eq!(read(sent, false), Line::AllSent);
        assert_eq!(
            read("Delta compression using up to 20 threads", false),
            Line::Aside
        );
        for words in [
            "",
            "Nonsense: 1% (2/3/4), 1.5 KiB | 1.5 KiB/s",
            "To github.com:ann/demo.git",
            " ! [rejected]        main -> main (non-fast-forward)",
            "error: failed to push some refs to 'github.com:ann/demo.git'",
            "fatal: unable to access 'https://example.com/': Failed to connect to example.com port 443",
            "remote: error: GH013: Repository rule violations found for refs/heads/main.",
            "remote: - Required status check \"test\" is expected.",
            "remote: Errors found: 5",
            "remote: Resolve all 3 of them: 5, then push again.",
            "remote:",
            "ssh: connect to host example.com port 22: Connection timed out",
            "Exit code: 5",
            "kex_exchange_identification: read: Connection reset by peer",
        ] {
            assert_eq!(read(words, false), Line::Words, "{words}");
        }
    }
}
