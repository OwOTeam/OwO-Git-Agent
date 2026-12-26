//! How much space is left where a build writes: in the folder for temporary
//! files and in the project.

use std::path::{Path, PathBuf};

use owo_git_domain::queue::{Bytes, NOTHING_LEFT, left_of_share};

use crate::space::Disk;
use crate::true_path::true_path;

#[derive(Debug, Clone)]
pub(super) struct Room {
    temporary: Spot,
    project: Spot,
}

impl Room {
    pub(super) fn of(project: &Path) -> Self {
        // Only Linux has it, and only there a user can have such a limit.
        let mounts = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
        Room {
            temporary: Spot::of(&std::env::temp_dir(), &mounts),
            project: Spot::of(project, &mounts),
        }
    }

    /// What there would be if this user had nothing in it.
    pub(super) fn size(&self) -> Bytes {
        Bytes {
            temporary: self.temporary.size(),
            project: self.project.size(),
        }
    }

    /// Never more than there is.
    pub(super) fn at_least(&self) -> Bytes {
        Bytes {
            temporary: self.temporary.at_least(),
            project: self.project.at_least(),
        }
    }

    /// Looks at every file in a folder in memory, which takes a second or two.
    pub(super) async fn exactly(&self) -> Bytes {
        let room = self.clone();
        let count = tokio::task::spawn_blocking(move || Bytes {
            temporary: room.temporary.exactly(),
            project: room.project.exactly(),
        });
        count.await.unwrap_or_else(|_| self.at_least())
    }
}

#[derive(Debug, Clone)]
struct Spot {
    folder: PathBuf,
    /// The top of the file system, if there is a limit for each user in it.
    limited: Option<PathBuf>,
}

impl Spot {
    fn of(folder: &Path, mounts: &str) -> Self {
        let folder = true_path(folder).unwrap_or_else(|_| folder.to_owned());
        Spot {
            limited: limited(&folder, mounts),
            folder,
        }
    }

    fn size(&self) -> u64 {
        match Disk::of(&self.folder) {
            None => u64::MAX,
            Some(disk) if self.limited.is_none() => disk.size,
            Some(disk) => left_of_share(disk.size, disk.size, 0),
        }
    }

    /// If the system does not say how much is left, there is enough.
    fn at_least(&self) -> u64 {
        match Disk::of(&self.folder) {
            None => u64::MAX,
            Some(disk) if self.limited.is_none() => disk.free,
            // As if everything in it belonged to this user.
            Some(disk) => left_of_share(disk.size, disk.free, disk.size.saturating_sub(disk.free)),
        }
    }

    fn exactly(&self) -> u64 {
        match (Disk::of(&self.folder), &self.limited) {
            (Some(disk), Some(top)) => left_of_share(disk.size, disk.free, own_files(top)),
            _ => self.at_least(),
        }
    }
}

/// `df` shows what is left for all users together. In a file system in memory,
/// each of them often gets only a part of it.
fn limited(folder: &Path, mounts: &str) -> Option<PathBuf> {
    let mut nearest: Option<(&Path, bool)> = None;
    for line in mounts.lines() {
        let Some((place, system)) = line.split_once(" - ") else {
            continue;
        };
        let Some(top) = place.split(' ').nth(4).map(Path::new) else {
            continue;
        };
        // A later line covers an earlier one.
        let length = |path: &Path| path.components().count();
        if folder.starts_with(top) && nearest.is_none_or(|(best, _)| length(top) >= length(best)) {
            let options = system.rsplit(' ').next().unwrap_or_default();
            let has_limit = options.split(',').any(|option| option == "usrquota");
            nearest = Some((top, system.starts_with("tmpfs ") && has_limit));
        }
    }
    let (top, is_limited) = nearest?;
    is_limited.then(|| top.to_owned())
}

/// Bytes in the files of this user.
#[cfg(unix)]
fn own_files(top: &Path) -> u64 {
    use std::collections::HashSet;
    use std::os::unix::fs::MetadataExt;

    let (Ok(own), Ok(start)) = (Path::new("/proc/self").metadata(), top.metadata()) else {
        return 0;
    };
    let mut seen = HashSet::new();
    let mut sum = 0;
    let mut folders = vec![top.to_owned()];
    while let Some(folder) = folders.pop() {
        // Those of other users cannot be read, and do not count.
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(info) = entry.metadata() else { continue };
            if info.dev() != start.dev() {
                continue;
            }
            // A file with a second name takes up its space once.
            let is_new = info.nlink() < 2 || info.is_dir() || seen.insert(info.ino());
            if info.uid() == own.uid() && is_new {
                sum += info.blocks() * 512;
            }
            if info.is_dir() {
                folders.push(entry.path());
            }
        }
    }
    sum
}

#[cfg(not(unix))]
fn own_files(_top: &Path) -> u64 {
    0
}

/// Watches the space while a command runs.
pub(super) struct Gauge {
    temporary: Level,
    project: Level,
}

struct Level {
    spot: Spot,
    /// Free bytes for all users, as `df` shows them.
    first: u64,
    lowest: u64,
}

impl Gauge {
    pub(super) fn start(room: &Room) -> Self {
        Gauge {
            temporary: Level::start(&room.temporary),
            project: Level::start(&room.project),
        }
    }

    pub(super) fn look(&mut self) {
        self.temporary.look();
        self.project.look();
    }

    /// At most, because others write at the same time.
    pub(super) fn wrote(&self) -> Bytes {
        let wrote = |level: &Level| level.first - level.lowest;
        Bytes {
            temporary: wrote(&self.temporary),
            project: wrote(&self.project),
        }
    }

    /// Whether there was a moment with nothing left. If it was shorter than
    /// the time between two looks, nobody has seen it.
    pub(super) async fn was_full(self) -> bool {
        let look = move || self.temporary.was_full() || self.project.was_full();
        tokio::task::spawn_blocking(look).await.unwrap_or(false)
    }
}

impl Level {
    fn start(spot: &Spot) -> Self {
        let free = Disk::of(&spot.folder).map_or(u64::MAX, |disk| disk.free);
        Level {
            spot: spot.clone(),
            first: free,
            lowest: free,
        }
    }

    fn look(&mut self) {
        if let Some(disk) = Disk::of(&self.spot.folder) {
            self.lowest = self.lowest.min(disk.free);
        }
    }

    fn was_full(&self) -> bool {
        if self.lowest < NOTHING_LEFT {
            return true;
        }
        let (Some(top), Some(disk)) = (&self.spot.limited, Disk::of(&self.spot.folder)) else {
            return false;
        };
        let used = disk.size.saturating_sub(self.lowest);
        let was_full = |others: u64| {
            let own = used.saturating_sub(others);
            left_of_share(disk.size, self.lowest, own) < NOTHING_LEFT
        };
        // Counting takes a while, so only if it was close.
        was_full(0) && {
            let used_now = disk.size.saturating_sub(disk.free);
            was_full(used_now.saturating_sub(own_files(top)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOUNTS: &str = "\
29 1 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw
43 29 0:47 / /tmp rw,nosuid,nodev shared:217 - tmpfs tmpfs rw,size=83886080k,inode64,usrquota
44 43 0:48 / /tmp/shop rw shared:218 - tmpfs tmpfs rw,size=1024k
45 29 0:49 / /srv rw shared:219 - ext4 /dev/sdb1 rw,usrquota
";

    #[test]
    fn knows_where_every_user_has_a_limit() {
        let top = |folder: &str| limited(Path::new(folder), MOUNTS);
        assert_eq!(top("/tmp/build/a1"), Some(PathBuf::from("/tmp")));
        assert_eq!(top("/tmp"), Some(PathBuf::from("/tmp")));
        assert_eq!(top("/tmpfiles"), None);
        assert_eq!(top("/tmp/shop/target"), None);
        assert_eq!(top("/home/me"), None);
        // On a disk, the limit is not a fixed part of it.
        assert_eq!(top("/srv/shop"), None);
        assert_eq!(limited(Path::new("/tmp"), ""), None);
    }

    #[test]
    fn notices_what_is_written_meanwhile() {
        let folder = tempfile::tempdir().unwrap();
        let room = Room::of(folder.path());
        assert!(room.at_least().project > 0);
        let mut gauge = Gauge::start(&room);
        gauge.project.first = gauge.project.first.max(5_000_000);
        gauge.project.lowest = gauge.project.first - 4_000_000;
        gauge.look();
        assert!(gauge.wrote().project >= 4_000_000);
    }

    #[tokio::test]
    async fn a_full_disk_is_remembered() {
        let folder = tempfile::tempdir().unwrap();
        let mut gauge = Gauge::start(&Room::of(folder.path()));
        gauge.project.lowest = NOTHING_LEFT - 1;
        assert!(gauge.was_full().await);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn counts_a_file_with_two_names_once() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir(folder.path().join("inner")).unwrap();
        let before = own_files(folder.path());
        std::fs::write(folder.path().join("inner/one"), vec![1; 1_000_000]).unwrap();
        let one = own_files(folder.path());
        assert!(one >= before + 900_000, "{before} {one}");
        let (from, to) = (folder.path().join("inner/one"), folder.path().join("two"));
        std::fs::hard_link(from, to).unwrap();
        assert!(own_files(folder.path()) < one + 900_000);
    }
}
