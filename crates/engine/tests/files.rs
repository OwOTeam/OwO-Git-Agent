//! Reading whole files for previews, and changing lines in place.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_engine::git::Place;

fn lines(text: &[&str]) -> Vec<String> {
    text.iter().map(|line| (*line).to_owned()).collect()
}

const ZEROS: &str = "3908eb2e8d0de362b4d2583fc6a03489";

#[tokio::test]
async fn reads_a_file_at_every_point() {
    let repo = TestRepo::new();
    repo.write("ä ö/图.svg", "one");
    repo.commit("picture");
    repo.write("ä ö/图.svg", "two");
    repo.git(&["add", "--all"]);
    repo.write("ä ö/图.svg", "three");
    let git = repo.engine();
    for (place, expected) in [
        (Place::Commit("HEAD".to_owned()), "one"),
        (Place::Staged, "two"),
        (Place::Folder, "three"),
    ] {
        let content = git.content("ä ö/图.svg", &place).await.unwrap();
        assert_eq!(content, expected.as_bytes());
    }

    // Any byte arrives as it is.
    let bytes: Vec<u8> = (0..=255).collect();
    std::fs::write(repo.path.join("raw.bin"), &bytes).unwrap();
    repo.commit("bytes");
    let head = Place::Commit("HEAD".to_owned());
    assert_eq!(git.content("raw.bin", &head).await.unwrap(), bytes);
}

#[tokio::test]
async fn says_why_a_file_cannot_be_read() {
    let repo = TestRepo::new();
    let git = repo.engine();
    let code = async |path: &str, place: Place| git.content(path, &place).await.unwrap_err().code;
    let before = Place::Commit("HEAD".to_owned());
    assert_eq!(code("new.txt", before).await, "file_missing");
    assert_eq!(code("new.txt", Place::Staged).await, "file_missing");
    assert_eq!(code("new.txt", Place::Folder).await, "file_missing");
    let nowhere = Place::Commit("nowhere".to_owned());
    assert_eq!(code("file.txt", nowhere).await, "git_unknown_revision");
    for path in ["../secret", "/etc/passwd", ".git/config", ""] {
        assert_eq!(code(path, Place::Folder).await, "bad_path", "{path}");
        assert_eq!(code(path, Place::Staged).await, "bad_path", "{path}");
    }

    let file = std::fs::File::create(repo.path.join("big.mp4")).unwrap();
    file.set_len(200_000_000).unwrap();
    assert_eq!(code("big.mp4", Place::Folder).await, "too_large");
}

#[tokio::test]
async fn measures_files_that_are_too_large_to_be_shown() {
    let repo = TestRepo::new();
    let git = repo.engine();
    let file = std::fs::File::create(repo.path.join("big.bin")).unwrap();
    file.set_len(120_000_000).unwrap();
    let quick = git.facts("big.bin", &Place::Folder, false).await.unwrap();
    assert_eq!((quick.size, quick.md5), (120_000_000, None));
    let whole = git.facts("big.bin", &Place::Folder, true).await.unwrap();
    assert_eq!(whole.size, 120_000_000);
    // From `head -c 120000000 /dev/zero | md5sum`.
    assert_eq!(whole.md5.as_deref(), Some(ZEROS));
    // Git gives the same bytes back.
    repo.commit("big");
    let head = Place::Commit("HEAD".to_owned());
    assert_eq!(git.facts("big.bin", &head, true).await.unwrap(), whole);
    assert_eq!(
        git.content("big.bin", &head).await.unwrap_err().code,
        "too_large"
    );

    let error = git.facts("nowhere", &head, true).await.unwrap_err();
    assert_eq!(error.code, "file_missing");
    let error = git.facts("../x", &Place::Folder, true).await.unwrap_err();
    assert_eq!(error.code, "bad_path");
}

#[tokio::test]
async fn edits_what_the_user_saw_and_takes_it_back() {
    let repo = TestRepo::new();
    repo.write("file.txt", "a\nbug\nc\n");
    let git = repo.engine();
    let (old, new) = (lines(&["a", "bug"]), lines(&["a", "fix", "more"]));
    git.edit_lines("file.txt", 1, &old, &new).await.unwrap();
    assert_eq!(repo.read("file.txt"), "a\nfix\nmore\nc\n");
    // Nothing was staged by it.
    assert_eq!(repo.git(&["diff", "--cached"]), "");

    let error = git.edit_lines("file.txt", 1, &old, &new).await.unwrap_err();
    assert_eq!(error.code, "file_changed");
    git.edit_lines("file.txt", 1, &new, &old).await.unwrap();
    assert_eq!(repo.read("file.txt"), "a\nbug\nc\n");

    repo.write("draft.txt", "new file");
    let (old, new) = (lines(&["new file"]), lines(&["better"]));
    git.edit_lines("draft.txt", 1, &old, &new).await.unwrap();
    assert_eq!(repo.read("draft.txt"), "better");
}

#[tokio::test]
async fn edits_only_files_of_the_project() {
    let repo = TestRepo::new();
    let git = repo.engine();
    for path in ["../secret", ".git/config", ""] {
        let error = git.edit_lines(path, 1, &[], &[]).await.unwrap_err();
        assert_eq!(error.code, "bad_path", "{path}");
    }
    let gone = git.edit_lines("gone.txt", 1, &[], &[]).await.unwrap_err();
    assert_eq!(gone.code, "file_changed");
    #[cfg(unix)]
    {
        let outside = repo.path.with_file_name("outside.txt");
        std::fs::write(&outside, "a\n").unwrap();
        std::os::unix::fs::symlink(&outside, repo.path.join("link.txt")).unwrap();
        let (old, new) = (lines(&["a"]), lines(&["b"]));
        let error = git.edit_lines("link.txt", 1, &old, &new).await.unwrap_err();
        assert_eq!(error.code, "file_changed");
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "a\n");
    }
}

/// A project from somewhere else can contain links to files outside of it.
#[cfg(unix)]
#[tokio::test]
async fn no_change_goes_through_a_link() {
    use owo_git_engine::git::RulePlace;
    use std::os::unix::fs::symlink;
    let repo = TestRepo::new();
    let outside = repo.path.with_file_name("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("rules"), "mine\n").unwrap();
    std::fs::write(outside.join("note.txt"), "mine\n").unwrap();
    symlink(outside.join("rules"), repo.path.join(".gitignore")).unwrap();
    symlink(&outside, repo.path.join("away")).unwrap();
    repo.write("new.txt", "1\n");
    let git = repo.engine();
    let save = git.save_rules(RulePlace::Project, ".gitignore", "", "x\n");
    let error = save.await.unwrap_err();
    assert_eq!(error.code, "bad_path");
    let read = |name: &str| std::fs::read_to_string(outside.join(name)).unwrap();
    assert_eq!(read("rules"), "mine\n");

    // Nothing is thrown away if one of the files must not be touched.
    repo.write("file.txt", "changed\n");
    let (tracked, untracked) = (lines(&["file.txt"]), lines(&["new.txt", "away/note.txt"]));
    let error = git.discard(&tracked, &untracked).await.unwrap_err();
    assert_eq!(error.code, "bad_path");
    assert_eq!(read("note.txt"), "mine\n");
    assert_eq!(repo.read("file.txt"), "changed\n");
    assert_eq!(repo.read("new.txt"), "1\n");
}

#[tokio::test]
async fn hands_only_sound_and_film_to_other_programs() {
    let repo = TestRepo::new();
    repo.write("films/trip.mkv", "film");
    repo.write("run.sh", "echo");
    std::fs::create_dir(repo.path.join("folder.mp4")).unwrap();
    let git = repo.engine();
    let file = git.media_file("films/trip.mkv").await.unwrap();
    assert_eq!(file, repo.path.join("films/trip.mkv"));
    let code = async |path: &str| git.media_file(path).await.unwrap_err().code;
    for path in [
        "run.sh",
        "../trip.mkv",
        "/tmp/trip.mkv",
        ".git/trip.mkv",
        "",
    ] {
        assert_eq!(code(path).await, "bad_path", "{path}");
    }
    for path in ["gone.mp4", "folder.mp4"] {
        assert_eq!(code(path).await, "file_missing", "{path}");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        // A harmless name that leads to a program, and a folder outside.
        symlink(repo.path.join("run.sh"), repo.path.join("song.mp3")).unwrap();
        assert_eq!(code("song.mp3").await, "file_missing");
        symlink(repo.path.join("films"), repo.path.join("more")).unwrap();
        assert_eq!(code("more/trip.mkv").await, "bad_path");
    }
}

#[tokio::test]
async fn the_version_follows_binary_files_too() {
    let repo = TestRepo::new();
    let picture = repo.path.join("p.png");
    std::fs::write(&picture, b"\0one").unwrap();
    repo.commit("picture");
    let git = repo.engine();
    let mut seen = Vec::new();
    for content in [b"\0two", b"\0six"] {
        std::fs::write(&picture, content).unwrap();
        let diff = git.file_diff("p.png", false, false).await.unwrap();
        assert!(diff.binary);
        seen.push(diff.version);
    }
    assert_ne!(seen[0], seen[1]);
}

/// Windows says the same of a folder that is not there: "no folder", and not
/// that nothing was found.
#[tokio::test]
async fn a_folder_that_is_none_is_not_a_missing_git() {
    let repo = TestRepo::new();
    repo.write("file.txt", "x\n");
    let git = owo_git_engine::git::Git::new(repo.path.join("file.txt"));
    assert_eq!(git.status().await.unwrap_err().code, "folder_missing");
}
