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
            Work::Counting,
            116,
            None,
        ),
        (
            "Counting objects:   1% (2/116)",
            true,
            Work::Counting,
            2,
            None,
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
            "remote: Counting objects:   3% (2/65)        ",
            true,
            Work::There,
            2,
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
            Work::Large,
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
    let large = progress("Uploading LFS objects:   0% (0/1), 5.0 MB | 1.0 MB/s", true);
    assert_eq!(large.step(Kind::Push), Some(Step::Hook));
}

#[test]
fn assigns_new_entry_points_to_the_existing_transfer_steps() {
    let remote = progress("remote: Counting objects:   3% (2/65)", true);
    let lfs = progress("Uploading LFS objects:   0% (0/1), 5.0 MB | 1.0 MB/s", true);
    let received = progress(
        "Receiving objects:  12% (3/25), 2.00 MiB | 1.00 MiB/s",
        true,
    );
    for kind in [Kind::Publish, Kind::Tag] {
        assert_eq!(remote.step(kind), Some(Step::Server));
        assert_eq!(lfs.step(kind), Some(Step::Hook));
    }
    for kind in [Kind::Wiki, Kind::Submodule] {
        assert_eq!(remote.step(kind), Some(Step::Packing));
        assert_eq!(received.step(kind), Some(Step::Downloading));
    }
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
        "remote: Coverage: 72% (720/1000)",
        "Coverage: 72% (720/1000)",
        "Coverage: 72% (720/1000), too low.",
        "remote: Resolve all 3 of them: 5, then push again.",
        "remote:",
        "ssh: connect to host example.com port 22: Connection timed out",
        "Exit code: 5",
        "kex_exchange_identification: read: Connection reset by peer",
    ] {
        assert_eq!(read(words, false), Line::Words, "{words}");
    }
}
