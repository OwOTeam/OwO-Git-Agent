use std::io::Write;

use owo_git_domain::board::Agent;

use super::super::entry;
use super::*;

const HOUR: Duration = Duration::from_secs(3_600);

/// Remembers the lines, and in `reads` how many it was given.
fn read(kept: &Kept<Vec<String>, usize>, path: &Path, reads: &mut usize) -> usize {
    let entry = entry(path.to_owned(), Agent::Claude).unwrap();
    let line = |lines: &mut Vec<String>, text: &str| {
        *reads += 1;
        lines.push(text.to_owned());
        true
    };
    let made = kept.read(&entry, Vec::new(), line, |lines| lines.len());
    made.unwrap()
}

fn known(kept: &Kept<Vec<String>, usize>, path: &Path) -> Option<usize> {
    kept.known(&entry(path.to_owned(), Agent::Claude).unwrap())
}

#[test]
fn what_nobody_wants_is_forgotten_and_read_again() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a.jsonl");
    std::fs::write(&path, "1\n2\n").unwrap();
    let (kept, mut reads) = (Kept::default(), 0);
    assert_eq!(read(&kept, &path, &mut reads), 2);
    // Somebody wanted it a moment ago.
    assert_eq!(kept.forget_unused(HOUR), 0);
    assert_eq!(known(&kept, &path), Some(2));

    assert_eq!(kept.forget_unused(Duration::ZERO), 1);
    assert_eq!(known(&kept, &path), None);
    let mut file = fs::File::options().append(true).open(&path).unwrap();
    file.write_all(b"3\n").unwrap();
    // From its beginning, and so with everything that is in it.
    assert_eq!((read(&kept, &path, &mut reads), reads), (3, 5));
    assert_eq!(known(&kept, &path), Some(3));
}

#[test]
fn only_what_is_new_is_read_as_long_as_it_is_kept() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a.jsonl");
    std::fs::write(&path, "1\n2\n").unwrap();
    let (kept, mut reads) = (Kept::default(), 0);
    assert_eq!(read(&kept, &path, &mut reads), 2);
    kept.forget_unused(HOUR);
    let mut file = fs::File::options().append(true).open(&path).unwrap();
    file.write_all(b"3\n").unwrap();
    assert_eq!((read(&kept, &path, &mut reads), reads), (3, 3));
}
