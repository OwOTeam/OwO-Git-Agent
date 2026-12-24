//! Reading archives. The files in `archives/` come from 7-Zip and Info-ZIP, so
//! that this program is not only compared with itself.
#![allow(clippy::unwrap_used)]

mod common;

use std::io::Write;

use common::TestRepo;
use owo_git_engine::archive::{Archive, Listing};
use owo_git_engine::git::Place;

const MAIN: &str = "fn main() {}\n";

fn archive(name: &str, bytes: &[u8], password: Option<&str>) -> Archive {
    Archive {
        name: name.to_owned(),
        bytes: bytes.to_vec(),
        password: password.map(str::to_owned),
    }
}

/// One of the files in `archives/`.
fn sample(name: &str, password: Option<&str>) -> Archive {
    let path = format!("{}/tests/archives/{name}", env!("CARGO_MANIFEST_DIR"));
    archive(name, &std::fs::read(path).unwrap(), password)
}

fn files(listing: &Listing) -> Vec<&str> {
    let files = listing.entries.iter().filter(|entry| !entry.folder);
    let mut paths: Vec<_> = files.map(|entry| entry.path.as_str()).collect();
    paths.sort_unstable();
    paths
}

fn code<T: std::fmt::Debug>(result: Result<T, owo_git_engine::EngineError>) -> &'static str {
    result.unwrap_err().code
}

/// A TAR with these files, and with the notes that `git archive` adds.
fn tar(files: &[(&str, &str)]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    let mut global = tar::Header::new_ustar();
    global.set_entry_type(tar::EntryType::XGlobalHeader);
    global.set_size(0);
    global.set_cksum();
    builder
        .append_data(&mut global, "pax_global_header", &[][..])
        .unwrap();
    for (path, text) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, path, text.as_bytes())
            .unwrap();
    }
    builder.into_inner().unwrap()
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn lists_and_reads_every_kind() {
    let texts = [("./src/main.rs", MAIN), ("./文档/说明.txt", "说明\n")];
    let samples = [
        ("7z", sample("before.7z", None)),
        ("tar", archive("a.tar", &tar(&texts), None)),
        ("gz", archive("a.tar.gz", &gzip(&tar(&texts)), None)),
    ];
    let (mut sums, mut measured) = (Vec::new(), Vec::new());
    for (kind, archive) in samples {
        let listing = archive.list().unwrap();
        assert_eq!((listing.kind, listing.locked), (kind, false));
        let main = listing
            .entries
            .iter()
            .find(|entry| entry.path == "src/main.rs");
        sums.push(main.unwrap().checksum.clone().unwrap());
        assert!(files(&listing).contains(&"文档/说明.txt"), "{kind}");
        assert_eq!(archive.read("src/main.rs").unwrap(), MAIN.as_bytes());
        assert_eq!(code(archive.read("nothing")), "file_missing");
        let facts = archive.facts("src/main.rs", true).unwrap();
        assert_eq!(facts.size, MAIN.len() as u64);
        measured.push(facts.md5.unwrap());
        assert_eq!(code(archive.facts("nothing", true)), "file_missing");
    }
    // The same content has the same sum, whatever it is packed in.
    assert!(sums.iter().all(|sum| *sum == sums[0]), "{sums:?}");
    assert!(measured.iter().all(|sum| *sum == measured[0]));
}

#[test]
fn a_single_packed_file_has_the_name_of_the_archive() {
    let archive = archive("notes.txt.gz", &gzip(b"Hello\n"), None);
    let listing = archive.list().unwrap();
    assert_eq!(files(&listing), ["notes.txt"]);
    assert_eq!(listing.entries[0].size, 6);
    assert_eq!(archive.read("notes.txt").unwrap(), b"Hello\n");
}

#[test]
fn asks_for_the_password_and_notices_a_wrong_one() {
    // The names can be read, the content cannot.
    for name in ["before-content.7z", "old-encryption.zip", "aes.zip"] {
        let closed = sample(name, None);
        let listing = closed.list().unwrap();
        assert!(listing.locked, "{name}");
        assert!(files(&listing).contains(&"src/main.rs"), "{name}");
        assert_eq!(code(closed.read("src/main.rs")), "archive_password_needed");
        assert_eq!(
            code(sample(name, Some("no")).list()),
            "archive_password_wrong"
        );
        assert_eq!(
            code(sample(name, Some("no")).read("src/main.rs")),
            "archive_password_wrong"
        );

        let open = sample(name, Some("one"));
        let listing = open.list().unwrap();
        assert!(!listing.locked, "{name}");
        // Also where the archive itself does not tell it.
        assert!(
            listing.entries.iter().all(|entry| entry.checksum.is_some()),
            "{name}"
        );
        assert_eq!(open.read("src/main.rs").unwrap(), MAIN.as_bytes(), "{name}");
    }
    // Not even the names can be read.
    let names = "before-names.7z";
    assert_eq!(code(sample(names, None).list()), "archive_password_needed");
    assert_eq!(
        code(sample(names, Some("two")).list()),
        "archive_password_wrong"
    );
    assert_eq!(files(&sample(names, Some("one")).list().unwrap()).len(), 5);
}

#[test]
fn reads_chinese_names_of_older_programs() {
    let archive = sample("gbk-names.zip", None);
    assert_eq!(files(&archive.list().unwrap()), ["文档/说明.txt"]);
    assert_eq!(archive.read("文档/说明.txt").unwrap(), b"x\n");
}

#[test]
fn damaged_and_endless_archives_have_clear_codes() {
    let whole = std::fs::read(format!(
        "{}/tests/archives/before.7z",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let samples: [(&str, &[u8]); 5] = [
        ("cut.7z", &whole[..whole.len() / 2]),
        ("text.zip", b"this is no archive"),
        ("start.zip", b"PK\x03\x04 and nothing else"),
        ("empty.tar", b""),
        ("a.zip", b"version https://git-lfs.github.com/spec/v1\n"),
    ];
    for (name, bytes) in samples {
        assert_eq!(
            code(archive(name, bytes, None).list()),
            "archive_unreadable",
            "{name}"
        );
    }
    // A single file must not fill the memory: 100 MB of nothing are 100 KB.
    let large = archive("a.gz", &gzip(&vec![0; 100_000_001]), None);
    assert_eq!(code(large.read("a")), "too_large");
    // What is not kept can still be measured.
    assert_eq!(large.facts("a", true).unwrap().size, 100_000_001);
}

#[tokio::test]
async fn reads_archives_of_the_folder_and_of_commits() {
    let repo = TestRepo::new();
    std::fs::write(repo.path.join("a.tar"), tar(&[("one.txt", "1\n")])).unwrap();
    repo.commit("one");
    std::fs::write(repo.path.join("a.tar"), tar(&[("two.txt", "2\n")])).unwrap();
    let git = repo.engine();
    let before = Place::Commit("HEAD".to_owned());
    let old = git.archive("a.tar", &before, None).await.unwrap();
    let new = git.archive("a.tar", &Place::Folder, None).await.unwrap();
    assert_eq!(
        (files(&old), files(&new)),
        (vec!["one.txt"], vec!["two.txt"])
    );
    let file = git.archive_file("a.tar", &before, None, "one.txt".to_owned());
    assert_eq!(file.await.unwrap(), b"1\n");
}
