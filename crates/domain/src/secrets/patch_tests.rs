use super::patch::{LONGEST_LINE, MOST};
use super::*;

fn read(patch: &str) -> Report {
    // In small pieces, as they come from a program.
    let mut whole = PatchReader::default();
    whole.read(patch.as_bytes());
    let mut pieces = PatchReader::default();
    for piece in patch.as_bytes().chunks(7) {
        pieces.read(piece);
    }
    let (whole, pieces) = (whole.finish(), pieces.finish());
    assert_eq!(whole.found, pieces.found);
    whole
}

fn places(report: &Report) -> Vec<(&str, usize, Kind)> {
    let found = report.found.iter();
    found
        .map(|one| (one.path.as_str(), one.line, one.kind))
        .collect()
}

#[test]
fn reports_only_lines_that_are_new() {
    let report = read(
        "diff --git a/my app/config.yaml b/my app/config.yaml\nindex 1..2 100644\n--- a/my app/config.yaml\t\n+++ b/my app/config.yaml\t\n@@ -3,3 +3,4 @@ x\n password: old1\n-password: old2\n+password: new1\n+++ b/password: new2\n name: a\n@@ -20 +21 @@\n-a\n+secret: new3\n\\ No newline at end of file\n",
    );
    assert_eq!(
        places(&report),
        [
            ("my app/config.yaml", 4, Kind::Password),
            ("my app/config.yaml", 5, Kind::Password),
            ("my app/config.yaml", 21, Kind::Password)
        ]
    );
    assert_eq!(report.found[2].secret, "new3");
    assert!(!format!("{report:?}").contains("new3"));
}

#[test]
fn a_name_above_a_new_value_counts() {
    let report = read(
        "diff --git a/app.yaml b/app.yaml\n--- a/app.yaml\n+++ b/app.yaml\n@@ -1,2 +1,2 @@\n - name: DB_PASSWORD\n-  value: old1\n+  value: new1\n",
    );
    assert_eq!(places(&report), [("app.yaml", 2, Kind::Password)]);
}

/// The first line of a key says only of which kind it is.
#[test]
fn two_private_keys_are_not_the_same_secret() {
    let key = |end: &str| {
        let first = "b3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtzc2gtZW";
        format!(
            "+-----BEGIN {0}-----\n+{first}\n+{end}\n+-----END {0}-----\n",
            "OPENSSH PRIVATE KEY"
        )
    };
    let report = read(&format!(
        "diff --git a/k b/k\n--- a/k\n+++ b/k\n@@ -0,0 +1,9 @@\n{}{}+# end\n",
        key("QyNTUxOQAAACBx8Rk2"),
        key("QyNTUxOQAAACDk5Lw7")
    ));
    assert_eq!(
        places(&report),
        [("k", 2, Kind::PrivateKey), ("k", 6, Kind::PrivateKey)]
    );
    assert_ne!(report.found[0].secret, report.found[1].secret);
    assert!(report.found[0].secret.ends_with("QyNTUxOQAAACBx8Rk2"));
}

#[test]
fn names_files_that_should_stay_here() {
    let report = read(
        "\0abc\n\ndiff --git a/.env b/.env\nnew file mode 100644\n--- /dev/null\n+++ b/.env\n@@ -0,0 +1 @@\n+A=1\ndiff --git a/x.p12 b/x.p12\nnew file mode 100644\nBinary files /dev/null and b/x.p12 differ\ndiff --git a/a.txt b/server.key\nsimilarity index 100%\nrename from a.txt\nrename to server.key\n\0def\n\ndiff --git a/old.pem b/old.pem\ndeleted file mode 100644\nBinary files a/old.pem and /dev/null differ\ndiff --git \"a/t\\303\\274r.pem\" \"b/t\\303\\274r.pem\"\nnew file mode 100644\n",
    );
    assert_eq!(
        places(&report),
        [
            (".env", 0, Kind::File),
            ("x.p12", 0, Kind::File),
            ("server.key", 0, Kind::File),
            ("tür.pem", 0, Kind::File)
        ]
    );
    assert_eq!(report.found[0].commit.as_deref(), Some("abc"));
    assert_eq!(report.found[3].commit.as_deref(), Some("def"));
}

#[test]
fn says_what_it_could_not_read() {
    let mut reader = PatchReader::default();
    reader.new_file("app.config", b"\xff\xfe<\0a\0");
    reader.new_file("photo.png", b"\0");
    reader.new_file("big.json", &[b'x'; 10]);
    let long = "x".repeat(LONGEST_LINE + 1);
    let patch = format!(
        "diff --git a/big.json b/big.json\n@@ -0,0 +1,2 @@\n+{long}\n+password: \"hunter2\"\n"
    );
    for piece in patch.as_bytes().chunks(4000) {
        reader.read(piece);
    }
    let report = reader.finish();
    assert_eq!(report.unread, ["app.config", "big.json"]);
    assert_eq!(places(&report), [("big.json", 2, Kind::Password)]);
}

#[test]
fn stops_listing_at_some_point() {
    let mut reader = PatchReader::default();
    let content = "password: hunter2\n".repeat(MOST + 5);
    reader.new_file("a.yaml", content.as_bytes());
    let report = reader.finish();
    assert_eq!((report.found.len(), report.more), (MOST, 5));
}
