//! Whether there is room for what a command writes.

use serde::{Deserialize, Serialize};

use super::{COUNTED, End, Run};

const GB: u64 = 1_000_000_000;
/// A command that has never run here gets at least this much.
const UNKNOWN: u64 = GB;
/// Two builds of the same are never quite the same size.
const RESERVE: u64 = GB / 2;
/// With less than this, whatever fails has probably failed because of it.
pub const NOTHING_LEFT: u64 = 100_000_000;
/// What one user may fill of a file system in memory, in parts of a hundred.
/// `df` does not say so: systemd gives everybody this share of `/tmp`.
const SHARE: u64 = 80;
/// An estimate asks for one part in so many of all there is, at most. What
/// others have written meanwhile is in it, too, and a command that asks for more
/// than can ever be free would never run again.
const PARTS: u64 = 2;

/// Bytes in the two places where a build puts its files. They can be on the
/// same disk, and then both numbers are the same.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bytes {
    /// The folder for temporary files, often in memory.
    pub temporary: u64,
    pub project: u64,
}

impl Bytes {
    pub fn both(bytes: u64) -> Self {
        Bytes {
            temporary: bytes,
            project: bytes,
        }
    }

    pub fn plus(self, more: Bytes) -> Self {
        Bytes {
            temporary: self.temporary.saturating_add(more.temporary),
            project: self.project.saturating_add(more.project),
        }
    }

    /// Whether so much fits in where `left` is left.
    pub fn fits(self, left: Bytes) -> bool {
        self.temporary <= left.temporary && self.project <= left.project
    }

    fn map(self, change: impl Fn(u64) -> u64) -> Self {
        Bytes {
            temporary: change(self.temporary),
            project: change(self.project),
        }
    }
}

/// What is left for a user in a file system with a limit for each of them.
/// `used` is what this user takes up.
pub fn left_of_share(size: u64, free: u64, used: u64) -> u64 {
    (size / 100 * SHARE).saturating_sub(used).min(free)
}

/// How much the same command needs, from its earlier runs, oldest first.
///
/// Others write at the same time, so one number alone can be far too high. The
/// middle one of the last runs counts. `size` is what an empty disk would have
/// for this user.
pub fn needed<'a>(runs: impl DoubleEndedIterator<Item = &'a Run>, size: Bytes) -> Bytes {
    let wanted = wanted(runs);
    Bytes {
        temporary: wanted.temporary.min(size.temporary / PARTS),
        project: wanted.project.min(size.project / PARTS),
    }
}

fn wanted<'a>(runs: impl DoubleEndedIterator<Item = &'a Run>) -> Bytes {
    let known = runs
        .rev()
        .filter_map(|run| Some((run.end, run.wrote?)))
        .take(COUNTED);
    let known: Vec<(End, Bytes)> = known.collect();
    match known.first() {
        None => Bytes::both(UNKNOWN),
        // It would have written more.
        Some((End::NoSpace, wrote)) => wrote.map(|bytes| bytes.saturating_mul(2).max(UNKNOWN)),
        Some(_) => {
            let middle = |place: fn(&Bytes) -> u64| {
                let mut all: Vec<u64> = known.iter().map(|(_, wrote)| place(wrote)).collect();
                all.sort_unstable();
                all[all.len() / 2]
            };
            let usual = Bytes {
                temporary: middle(|wrote| wrote.temporary),
                project: middle(|wrote| wrote.project),
            };
            usual.plus(Bytes::both(RESERVE))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Importance;
    use super::*;

    #[test]
    fn a_share_is_smaller_than_what_is_free() {
        assert_eq!(left_of_share(60 * GB, 13 * GB, 47 * GB), GB);
        assert_eq!(left_of_share(60 * GB, 12 * GB, 48 * GB), 0);
        // Others have filled it.
        assert_eq!(left_of_share(60 * GB, 2 * GB, GB), 2 * GB);
    }

    #[test]
    fn learns_how_much_a_command_writes() {
        let run = |temporary, end| Run {
            at: 0,
            digest: String::new(),
            importance: Importance::Normal,
            waited: 0,
            took: 1,
            end,
            wrote: Some(Bytes {
                temporary,
                project: 0,
            }),
            state: None,
        };
        let large = Bytes::both(1000 * GB);
        assert_eq!(needed([].iter(), large), Bytes::both(UNKNOWN));
        // A small computer can run something new, too.
        let small = Bytes::both(GB);
        assert_eq!(needed([].iter(), small), Bytes::both(GB / 2));
        // Somebody else has written a lot during one of them.
        let mut runs = vec![
            run(3 * GB, End::Passed),
            run(40 * GB, End::Passed),
            run(2 * GB, End::Failed),
        ];
        let usual = Bytes {
            temporary: 3 * GB + RESERVE,
            project: RESERVE,
        };
        assert_eq!(needed(runs.iter(), large), usual);
        runs.push(run(4 * GB, End::NoSpace));
        let more = Bytes {
            temporary: 8 * GB,
            project: UNKNOWN,
        };
        assert_eq!(needed(runs.iter(), large), more);
        // Twice as much as others have written is more than the disk has.
        runs.push(run(50 * GB, End::NoSpace));
        let most = needed(runs.iter(), Bytes::both(64 * GB));
        assert_eq!(most.temporary, 32 * GB);
    }
}
