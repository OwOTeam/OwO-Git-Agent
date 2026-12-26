//! Which packages a project uses, read from real folders. The samples in
//! `packages/` are written by hand from public packages. They have other names
//! than usual, so that nobody takes them for lists of this repository.
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeSet;
use std::path::Path;

use common::TestRepo;
use owo_git_domain::packages::{Group, Kind, Origin, Overview, Package};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;
use serde_json::Value;

const NPM_ROOT: &str = include_str!("packages/npm-root.json");
const NPM_TILL: &str = include_str!("packages/npm-till.json");
const NPM_1: &str = include_str!("packages/npm-1.json");
const NPM_2: &str = include_str!("packages/npm-2.json");
const NPM_3: &str = include_str!("packages/npm-3.json");
const CARGO_SHOP: &str = include_str!("packages/cargo-shop.toml");
const CARGO_TILL: &str = include_str!("packages/cargo-till.toml");
const CARGO_LOCK: &str = include_str!("packages/cargo-shop.lock");

async fn look(repo: &TestRepo) -> Overview {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    workspace.packages(&id).await.unwrap()
}

fn one<'a>(group: &'a Group, name: &str, version: &str) -> &'a Package {
    let mut found = group
        .packages
        .iter()
        .filter(|one| one.name == name && one.version.as_deref() == Some(version));
    let first = found.next();
    assert!(found.next().is_none(), "{name} {version} is there twice");
    first.unwrap_or_else(|| panic!("{name} {version} is missing"))
}

fn all(group: &Group) -> BTreeSet<(String, String)> {
    let packages = group.packages.iter();
    packages
        .map(|one| {
            let version = one.version.as_deref().unwrap_or_default();
            (one.name.to_string(), version.to_owned())
        })
        .collect()
}

#[tokio::test]
async fn reads_a_workspace_of_npm() {
    let repo = TestRepo::new();
    // Many ignore the lock file. It is read all the same.
    repo.write(".gitignore", "node_modules/\npackage-lock.json\n");
    repo.write("package.json", NPM_ROOT);
    repo.write("package-lock.json", NPM_3);
    repo.write("packages/till/package.json", NPM_TILL);
    // What is installed has thousands of manifests that are not the project's.
    repo.write("node_modules/react/package.json", NPM_ROOT);
    let view = look(&repo).await;
    assert_eq!((view.groups.len(), view.bare, view.cut), (1, 0, false));
    let group = &view.groups[0];
    assert_eq!((group.kind, group.folder.as_str()), (Kind::Npm, ""));
    assert_eq!(
        group.files,
        [
            "package.json",
            "package-lock.json",
            "packages/till/package.json"
        ]
    );
    assert_eq!((group.own, group.troubles.len()), (1, 0));
    assert_eq!((group.direct, group.brought), (8, 6));

    let react = one(group, "react", "19.2.0");
    assert_eq!(
        (react.direct, react.only_dev, react.script),
        (true, Some(false), Some(false))
    );
    assert_eq!(react.licence.as_deref(), Some("MIT"));
    assert_eq!(react.asked, ["^19.0.0", ">=18"]);
    // Another name in the project, and two versions of the same package.
    let old = one(group, "lodash", "3.10.1");
    assert_eq!(
        (old.direct, &old.aliases[..]),
        (true, &["old-lodash".into()][..])
    );
    assert!(one(group, "lodash", "4.17.21").aliases.is_empty());
    // The part of the project has a version of its own.
    assert!(one(group, "ms", "2.0.0").direct);
    assert!(!one(group, "ms", "2.1.3").direct);

    let esbuild = one(group, "esbuild", "0.25.12");
    assert_eq!((esbuild.only_dev, esbuild.script), (Some(true), Some(true)));
    let windows = one(group, "@esbuild/win32-x64", "0.25.12");
    assert_eq!(windows.systems.only.iter().collect::<Vec<_>>(), ["windows"]);
    assert_eq!(one(group, "is-odd", "3.0.1").origin, Some(Origin::Git));
    assert_eq!(one(group, "is-number", "6.0.0").licence, None);

    let missing = group
        .packages
        .iter()
        .find(|one| one.version.is_none())
        .unwrap();
    assert_eq!(
        (missing.name.as_str(), missing.only_dev),
        ("not-locked-yet", Some(true))
    );
    // Vue may be missing, so it is not asked for.
    assert!(group.packages.iter().all(|one| one.name != "vue"));
}

#[tokio::test]
async fn reads_the_older_formats_of_npm_or_says_that_it_cannot() {
    let repo = TestRepo::new();
    let manifest = r#"{ "dependencies": { "chalk": "^4.1.2" } }"#;
    repo.write("two/package.json", manifest);
    repo.write("two/package-lock.json", NPM_2);
    repo.write("one/package.json", manifest);
    repo.write("one/package-lock.json", NPM_1);
    let view = look(&repo).await;
    let [one_, two] = &view.groups[..] else {
        panic!("{view:?}");
    };
    assert_eq!((two.direct, two.brought), (1, 1));
    assert!(one(two, "chalk", "4.1.2").direct);
    assert_eq!(one(two, "ansi-styles", "4.3.0").licence, None);
    assert_eq!(one_.troubles[0].code, "packages_unsupported");
    assert_eq!(
        (one_.direct, one_.packages[0].version.as_deref()),
        (1, None)
    );
}

#[tokio::test]
async fn reads_a_workspace_of_cargo() {
    let repo = TestRepo::new();
    repo.write("Cargo.toml", CARGO_SHOP);
    repo.write("Cargo.lock", CARGO_LOCK);
    repo.write("crates/till/Cargo.toml", CARGO_TILL);
    let view = look(&repo).await;
    assert_eq!(view.groups.len(), 1);
    let group = &view.groups[0];
    assert_eq!(
        (group.kind, group.own, group.troubles.len()),
        (Kind::Cargo, 2, 0)
    );
    assert_eq!((group.direct, group.brought), (10, 7));

    // From `workspace.dependencies`, under another name.
    let json = one(group, "serde_json", "1.0.145");
    assert_eq!((json.direct, json.only_dev), (true, Some(false)));
    assert_eq!(
        (&json.aliases[..], &json.asked[..]),
        (&["json".into()][..], &["1".into()][..])
    );
    // Only one of the two versions is for development.
    let old = one(group, "rand", "0.8.5");
    assert_eq!(
        (old.only_dev, &old.aliases[..]),
        (Some(true), &["old_rand".into()][..])
    );
    assert_eq!(one(group, "rand", "0.9.2").only_dev, Some(false));
    assert_eq!(one(group, "rand_core", "0.6.4").only_dev, Some(true));
    // Followed through several steps, and in two ways.
    for (name, version, only_dev) in [
        ("tempfile", "3.23.0", true),
        ("fastrand", "2.3.0", true),
        ("insta", "1.44.3", true),
        ("similar", "2.7.0", true),
        ("windows-link", "0.2.1", false),
        ("cc", "1.2.49", false),
        ("itoa", "1.0.15", false),
    ] {
        assert_eq!(one(group, name, version).only_dev, Some(only_dev), "{name}");
    }
    let windows = one(group, "windows-sys", "0.61.2");
    assert_eq!(windows.systems.only.iter().collect::<Vec<_>>(), ["windows"]);
    let libc = one(group, "libc", "0.2.178");
    assert_eq!(libc.systems.except.iter().collect::<Vec<_>>(), ["windows"]);
    assert_eq!(one(group, "semver", "1.0.27").origin, Some(Origin::Git));
    // Cargo does not write these down.
    assert!(
        group
            .packages
            .iter()
            .all(|one| one.licence.is_none() && one.script.is_none())
    );
}

#[tokio::test]
async fn names_what_it_cannot_read_yet() {
    let repo = TestRepo::new();
    repo.write("pyproject.toml", "[project]\nname = \"shop\"\n");
    repo.write("tools/requirements.txt", "requests==2.32.5\n");
    repo.write("app/Gemfile", "gem \"rake\"\n");
    repo.write(
        "web/package.json",
        r#"{ "dependencies": { "react": "^19.0.0" } }"#,
    );
    repo.write("web/bun.lock", "{ \"lockfileVersion\": 1 }\n");
    // The code of others, as `cargo vendor` puts it into a project.
    repo.write("vendor/itoa/.cargo-checksum.json", "{}");
    repo.write(
        "vendor/itoa/Cargo.toml",
        "[package]\nname = \"itoa\"\n[dependencies]\nno-panic = \"0.1\"\n",
    );
    let view = look(&repo).await;
    let others: Vec<_> = view
        .others
        .iter()
        .map(|one| (one.name, one.count))
        .collect();
    assert_eq!(others, [("Python", 2), ("Ruby", 1)]);
    assert_eq!(
        view.others[0].files,
        ["pyproject.toml", "tools/requirements.txt"]
    );
    assert_eq!(view.groups.len(), 1);
    assert_eq!(view.groups[0].troubles[0].detail, "Bun");
    assert_eq!(view.groups[0].packages[0].asked, ["^19.0.0"]);
}

#[tokio::test]
async fn a_project_without_packages_says_so() {
    let view = look(&TestRepo::new()).await;
    assert_eq!(view, Overview::default());
}

#[tokio::test]
async fn a_file_that_is_too_large_is_not_read() {
    let repo = TestRepo::new();
    repo.write(
        "package.json",
        &format!("{{ \"a\": \"{}\" }}", "x".repeat(1_100_000)),
    );
    repo.write("ok/Cargo.toml", "[dependencies]\nserde = \"1\"\n");
    let view = look(&repo).await;
    assert_eq!(view.groups[0].troubles[0].code, "too_large");
    assert_eq!(view.groups[1].direct, 1);
}

#[tokio::test]
async fn many_large_manifests_are_not_all_read() {
    let repo = TestRepo::new();
    let text = "x".repeat(900_000);
    for at in 1..=5 {
        let manifest = format!("{{\"dependencies\": {{\"left-pad\": \"1\"}}, \"a\": \"{text}\"}}");
        repo.write(&format!("p{at}/package.json"), &manifest);
    }
    let view = look(&repo).await;
    let too_large = view
        .groups
        .iter()
        .filter(|group| group.troubles[0].code == "too_large");
    // They may have 4 MB together, and whoever does not fit is named.
    assert_eq!((view.groups.len(), too_large.count()), (5, 1));
}

#[cfg(unix)]
#[tokio::test]
async fn follows_no_link_out_of_the_project() {
    use std::os::unix::fs::symlink;
    let repo = TestRepo::new();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("package-lock.json"), NPM_3).unwrap();
    std::fs::write(outside.path().join("package.json"), NPM_ROOT).unwrap();
    repo.write(
        "web/package.json",
        r#"{ "dependencies": { "react": "^19.0.0" } }"#,
    );
    symlink(
        outside.path().join("package-lock.json"),
        repo.path.join("web/package-lock.json"),
    )
    .unwrap();
    symlink(outside.path(), repo.path.join("all")).unwrap();
    symlink(
        outside.path().join("package.json"),
        repo.path.join("package.json"),
    )
    .unwrap();
    let view = look(&repo).await;
    assert_eq!(view.groups.len(), 1, "{view:?}");
    let group = &view.groups[0];
    assert_eq!(
        (group.folder.as_str(), group.troubles[0].code),
        ("web", "bad_path")
    );
    assert_eq!((group.direct, group.brought), (1, 0));
}

#[tokio::test]
async fn reads_only_so_many_lists() {
    let repo = TestRepo::new();
    for at in 0..510 {
        repo.write(
            &format!("examples/{at}/package.json"),
            r#"{ "dependencies": { "ms": "2" } }"#,
        );
    }
    repo.write("package.json", r#"{ "dependencies": { "react": "19" } }"#);
    let view = look(&repo).await;
    assert!(view.cut);
    // Of the 500 that were read, the page gets these.
    assert_eq!((view.groups.len(), view.left_out), (200, 300));
    assert_eq!(view.groups[0].packages[0].name, "react");
}

/// The three lock files of this repository, entry by entry, against a second
/// and simpler way to read them.
#[tokio::test]
async fn agrees_with_the_lock_files_of_this_repository() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let repo = TestRepo::new();
    for path in [
        "Cargo.toml",
        "Cargo.lock",
        "crates/app/Cargo.toml",
        "crates/domain/Cargo.toml",
        "crates/engine/Cargo.toml",
        "web/package.json",
        "web/package-lock.json",
        "desktop/package.json",
        "desktop/package-lock.json",
    ] {
        repo.write(path, &std::fs::read_to_string(root.join(path)).unwrap());
    }
    let view = look(&repo).await;
    let folders: Vec<_> = view
        .groups
        .iter()
        .map(|group| group.folder.as_str())
        .collect();
    assert_eq!(folders, ["", "desktop", "web"]);
    assert!(
        view.groups.iter().all(|group| group.troubles.is_empty()),
        "{view:?}"
    );

    let cargo = &view.groups[0];
    assert_eq!((cargo.files.len(), cargo.own), (5, 3));
    let text = std::fs::read_to_string(root.join("Cargo.lock")).unwrap();
    let field = |entry: &str, name: &str| {
        let start = format!("{name} = \"");
        let line = entry.lines().find_map(|line| line.strip_prefix(&start));
        line.map(|rest| rest.trim_end_matches('"').to_owned())
    };
    let entries = text.split("[[package]]").skip(1);
    let expected: BTreeSet<_> = entries
        .filter(|entry| field(entry, "source").is_some())
        .map(|entry| {
            (
                field(entry, "name").unwrap(),
                field(entry, "version").unwrap(),
            )
        })
        .collect();
    assert_eq!(all(cargo), expected);
    assert_eq!(cargo.packages.len(), expected.len());
    assert!(cargo.packages.iter().all(|one| one.only_dev.is_some()));

    for group in &view.groups[1..] {
        let file = root.join(&group.folder).join("package-lock.json");
        let lock: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let entries = lock["packages"].as_object().unwrap();
        let entries = entries.iter().filter(|(place, _)| !place.is_empty());
        let mut expected = 0;
        for (place, entry) in entries {
            expected += 1;
            let name = place.rsplit("node_modules/").next().unwrap();
            let package = one(group, name, entry["version"].as_str().unwrap());
            assert_eq!(
                package.licence.as_deref(),
                entry["license"].as_str(),
                "{place}"
            );
            assert_eq!(package.only_dev, Some(entry["dev"] == true), "{place}");
            assert_eq!(
                package.script,
                Some(entry["hasInstallScript"] == true),
                "{place}"
            );
        }
        assert_eq!(group.packages.len(), expected);
        let own = &lock["packages"][""];
        let asked = ["dependencies", "devDependencies"]
            .map(|field| own[field].as_object().map_or(0, serde_json::Map::len));
        assert_eq!(group.direct, asked.iter().sum::<usize>());
    }
}
