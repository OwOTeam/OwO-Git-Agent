#![allow(clippy::unwrap_used)]

use owo_git_domain::packages::Package;
use owo_git_domain::packages::files::{Writer, join};

use super::*;

mod limits;
mod more;

/// Without the limits that these tests are about, it would be minutes or hours,
/// so this also holds on a busy computer.
pub(super) fn quickly<T>(work: impl FnOnce() -> T) -> T {
    let start = std::time::Instant::now();
    let result = work();
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
    result
}

fn groups(found: Vec<Found>) -> (Vec<Group>, usize) {
    let mut reading = Reading::default();
    for one in found {
        reading.add(one);
    }
    reading.groups()
}

fn paper(path: &str, text: &str) -> Paper {
    Paper {
        path: path.to_owned(),
        bytes: Ok(text.as_bytes().to_vec()),
    }
}

fn npm(folder: &str, manifest: &str, lock: Option<&str>) -> Found {
    found(Kind::Npm, folder, manifest, lock)
}

fn cargo(folder: &str, manifest: &str, lock: Option<&str>) -> Found {
    found(Kind::Cargo, folder, manifest, lock)
}

/// The files of a package manager with the names they always have.
fn found(kind: Kind, folder: &str, manifest: &str, lock: Option<&str>) -> Found {
    let (name, beside) = match kind {
        Kind::Npm => ("package.json", "package-lock.json"),
        Kind::Pnpm => ("package.json", "pnpm-lock.yaml"),
        Kind::Yarn => ("package.json", "yarn.lock"),
        Kind::Cargo => ("Cargo.toml", "Cargo.lock"),
        Kind::Go => ("go.mod", "go.sum"),
        Kind::Dart => ("pubspec.yaml", "pubspec.lock"),
    };
    let lock = lock.map(|text| Lock::Paper(kind, paper(&join(folder, beside), text)));
    Found {
        kind,
        folder: folder.to_owned(),
        manifest: paper(&join(folder, name), manifest),
        locks: lock.into_iter().collect(),
    }
}

fn names(packages: &[Package]) -> Vec<String> {
    let name = |one: &Package| format!("{} {}", one.name, one.version.as_deref().unwrap_or("?"));
    packages.iter().map(name).collect()
}

fn trouble(group: &Group) -> (&str, &str, &str) {
    assert_eq!(group.troubles.len(), 1, "{:?}", group.troubles);
    let Trouble { path, code, detail } = &group.troubles[0];
    (path, code, detail)
}

const PNPM: &str = include_str!("../../tests/packages/pnpm-9.yaml");
const HTTP: &str = "dependencies:\n  http: ^1.6.0\n";
const REACT: &str = r#"{ "dependencies": { "react": "^19.0.0" } }"#;
const LOCKED: &str = r#"{ "lockfileVersion": 3, "packages": {
  "": { "dependencies": { "react": "^19.0.0" } },
  "node_modules/react": { "version": "19.2.0", "license": "MIT" }
} }"#;

#[test]
fn a_damaged_file_does_not_hide_the_others() {
    let found = vec![
        npm("", REACT, Some(LOCKED)),
        npm(
            "broken",
            "{\n  \"dependencies\": {\n    oops\n",
            Some(LOCKED),
        ),
        npm(
            "half",
            REACT,
            Some("{ \"lockfileVersion\": 3,\n\"packages\": { \""),
        ),
        cargo("tool", "[package]\nname = \"tool\"\n[dependencies\n", None),
        cargo(
            "wrong",
            "[dependencies]\nserde = \"1\"\n",
            Some("[[package]]\nversion = \"1.0.0\"\n"),
        ),
    ];
    let (groups, bare) = groups(found);
    assert_eq!(bare, 0);
    let folders: Vec<_> = groups.iter().map(|group| group.folder.as_str()).collect();
    assert_eq!(folders, ["", "broken", "half", "tool", "wrong"]);
    assert_eq!(names(&groups[0].packages), ["react 19.2.0"]);
    assert!(groups[0].troubles.is_empty());
    assert_eq!(
        trouble(&groups[1]),
        ("broken/package.json", "packages_unreadable", "3")
    );
    assert!(groups[1].packages.is_empty());
    // What the manifest says is still true.
    assert_eq!(
        trouble(&groups[2]),
        ("half/package-lock.json", "packages_unreadable", "2")
    );
    assert_eq!(names(&groups[2].packages), ["react ?"]);
    assert_eq!(
        trouble(&groups[3]),
        ("tool/Cargo.toml", "packages_unreadable", "3")
    );
    assert_eq!(
        trouble(&groups[4]),
        ("wrong/Cargo.lock", "packages_unreadable", "1")
    );
    assert_eq!(names(&groups[4].packages), ["serde ?"]);
}

#[test]
fn says_which_formats_it_cannot_read_yet() {
    let old = r#"{ "lockfileVersion": 1, "dependencies": { "react": { "version": "16.0.0" } } }"#;
    let mut other = npm("c", REACT, None);
    other.locks = vec![Lock::Other {
        path: "c/bun.lock".into(),
        manager: "Bun",
    }];
    let found = vec![
        npm("a", REACT, Some(old)),
        cargo(
            "b",
            "[dependencies]\nserde = \"1\"\n",
            Some("version = 9\n"),
        ),
        other,
        // Part of a workspace of Bun: it has no lock file of its own.
        npm("c/app", r#"{ "devDependencies": { "vite": "^8" } }"#, None),
        npm("d", REACT, None),
    ];
    let (groups, _) = groups(found);
    assert_eq!(groups.len(), 4);
    assert_eq!(
        trouble(&groups[0]),
        (
            "a/package-lock.json",
            "packages_unsupported",
            "npm, lockfileVersion 1"
        )
    );
    assert_eq!(
        trouble(&groups[1]),
        ("b/Cargo.lock", "packages_unsupported", "Cargo, version 9")
    );
    assert_eq!(
        trouble(&groups[2]),
        ("c/bun.lock", "packages_unsupported", "Bun")
    );
    assert_eq!(names(&groups[2].packages), ["react ?", "vite ?"]);
    assert_eq!(
        trouble(&groups[3]),
        ("d/package.json", "packages_no_lock", "")
    );
    // Never as if there were none.
    assert!(groups.iter().all(|group| group.direct > 0));
}

#[test]
fn counts_manifests_that_ask_for_nothing() {
    let found = vec![
        npm("", r#"{ "type": "module" }"#, None),
        npm(
            "own",
            r#"{ "dependencies": { "shared": "workspace:*" } }"#,
            None,
        ),
        cargo("", "[package]\nname = \"shop\"\n", None),
        // With a lock file, it is worth a line that says "none".
        cargo(
            "tool",
            "[package]\nname = \"tool\"\n",
            Some("version = 4\n"),
        ),
    ];
    let (groups, bare) = groups(found);
    assert_eq!((groups.len(), bare), (1, 3));
    assert_eq!((groups[0].direct, groups[0].brought), (0, 0));
}

#[test]
fn odd_values_do_not_hide_the_rest() {
    let lock = r#"{ "lockfileVersion": 3, "packages": {
      "node_modules/a": { "version": 7, "license": { "other": 1 }, "os": "linux", "dev": "yes" },
      "node_modules/b": { "version": "1.0.0", "license": "ISC", "resolved": false }
    } }"#;
    let manifest = r#"{ "dependencies": ["a"], "devDependencies": { "b": 7 } }"#;
    let (groups, _) = groups(vec![npm("", manifest, Some(lock))]);
    let packages = &groups[0].packages;
    assert_eq!(names(packages), ["b 1.0.0", "a ?"]);
    assert_eq!(packages[1].licence, None);
    assert!(packages[0].direct && packages[0].asked.is_empty());
}

#[test]
fn reads_a_mark_of_windows_and_other_ends_of_lines() {
    let manifest = format!("\u{feff}{}", REACT.replace(' ', "\r\n"));
    let (groups, _) = groups(vec![npm("", &manifest, Some(&format!("\u{feff}{LOCKED}")))]);
    assert_eq!(names(&groups[0].packages), ["react 19.2.0"]);
}

#[test]
fn bytes_that_are_no_text_are_found_by_their_line() {
    let mut damaged = cargo("", "", None);
    damaged.manifest.bytes = Ok(b"[package]\nname = \"\xff\"\n".to_vec());
    let mut closed = cargo("a", "", None);
    closed.manifest.bytes = Err("io_failed");
    let (groups, _) = groups(vec![damaged, closed]);
    assert_eq!(
        trouble(&groups[0]),
        ("Cargo.toml", "packages_unreadable", "2")
    );
    assert_eq!(trouble(&groups[1]).1, "io_failed");
}

/// Deep, long and cut-off files. None of them may crash the program.
#[test]
fn survives_files_that_are_made_to_harm() {
    let deep_json = format!("{{\"a\":{}", "[".repeat(1_000_000));
    let deep_entry = format!(
        "{{\"lockfileVersion\":3,\"packages\":{{\"node_modules/a\":{{\"license\":{}{}}}}}}}",
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    let deep_toml = format!("a = {}", "[".repeat(200_000));
    let dotted = format!("{}b = 1", "a.".repeat(200_000));
    let both = format!(
        "a = {}1{}",
        format!("{{{}b = ", "a.".repeat(15)).repeat(79),
        "}".repeat(79)
    );
    let many = format!("{{\"a\":[{}1]}}", "1,".repeat(3_000_000));
    let tables = "[[package]]\n".repeat(340_000);
    for text in [&deep_json, &deep_entry, &many] {
        let (groups, _) = groups(vec![npm("", REACT, Some(text)), npm("a", text, None)]);
        assert!(groups.iter().all(|group| !group.troubles.is_empty()));
    }
    for text in [&deep_toml, &dotted, &both, &tables] {
        let _ = groups(vec![
            cargo("", "[dependencies]\na = \"1\"", Some(text)),
            cargo("a", text, None),
        ]);
    }
}

#[test]
fn survives_files_that_end_anywhere() {
    let toml = include_str!("../../tests/packages/cargo-shop.lock");
    let json = include_str!("../../tests/packages/npm-3.json");
    let workspace = include_str!("../../tests/packages/cargo-shop.toml");
    for step in 0..200 {
        let part = |text: &str| {
            let mut end = text.len() * step / 200;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text[..end].to_owned()
        };
        let mut bent = part(json).into_bytes();
        bent.extend(json.as_bytes().iter().rev().take(step));
        let mut odd = npm("bent", REACT, None);
        let bent = Paper {
            path: "bent/package-lock.json".into(),
            bytes: Ok(bent),
        };
        odd.locks = vec![Lock::Paper(Kind::Npm, bent)];
        let found = vec![
            cargo("", &part(workspace), Some(&part(toml))),
            npm("web", REACT, Some(&part(json))),
            odd,
        ];
        assert!(groups(found).0.len() >= 2, "{step}");
    }
}
