//! Which packages a project uses, for pnpm, Yarn, Go and Dart. The samples in
//! `packages/` are written by hand from public packages. Their hashes are made
//! up, and they have other names than usual, so that nobody takes them for
//! lists of this repository.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_domain::packages::{Group, Kind, Origin, Overview, Package, Text};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;

const NPM_ROOT: &str = include_str!("packages/npm-root.json");
const NPM_TILL: &str = include_str!("packages/npm-till.json");
const PNPM_9: &str = include_str!("packages/pnpm-9.yaml");
const PNPM_6: &str = include_str!("packages/pnpm-6.yaml");
const YARN_1: &str = include_str!("packages/yarn-1.lock");
const YARN_4: &str = include_str!("packages/yarn-4.lock");
const GO_SHOP: &str = include_str!("packages/go-shop.mod");
const GO_TILL: &str = include_str!("packages/go-till.mod");
const GO_WORK: &str = include_str!("packages/go-shop.work");
const DART_SHOP: &str = include_str!("packages/dart-shop.yaml");
const DART_TILL: &str = include_str!("packages/dart-till.yaml");
const DART_LOCK: &str = include_str!("packages/dart-shop.lock");

async fn look(repo: &TestRepo) -> Overview {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    workspace.packages(&id).await.unwrap()
}

/// The only group of a project, without any trouble.
async fn group(repo: &TestRepo) -> Group {
    let mut view = look(repo).await;
    assert_eq!(view.groups.len(), 1, "{view:?}");
    let group = view.groups.remove(0);
    assert!(group.troubles.is_empty(), "{:?}", group.troubles);
    group
}

fn one<'a>(group: &'a Group, name: &str, version: &str) -> &'a Package {
    let mut found = group
        .packages
        .iter()
        .filter(|one| one.name == name && one.version.as_deref().unwrap_or_default() == version);
    let first = found.next();
    assert!(found.next().is_none(), "{name} {version} is there twice");
    first.unwrap_or_else(|| panic!("{name} {version} is missing"))
}

/// The same project for every package manager with a `package.json`.
fn shop(lock: &str, text: &str) -> TestRepo {
    let repo = TestRepo::new();
    repo.write("package.json", NPM_ROOT);
    repo.write("packages/till/package.json", NPM_TILL);
    repo.write(lock, text);
    repo
}

/// What has to be the same, no matter who wrote the lock file.
fn is_the_shop(group: &Group, lock: &str) {
    assert_eq!(
        group.files,
        ["package.json", lock, "packages/till/package.json"]
    );
    assert_eq!(group.own, 1);
    let react = one(group, "react", "19.2.0");
    assert_eq!((react.direct, react.only_dev), (true, Some(false)));
    assert_eq!(react.asked, ["^19.0.0", ">=18"]);
    let old = one(group, "lodash", "3.10.1");
    assert_eq!(
        (old.direct, &old.aliases[..]),
        (true, &["old-lodash".into()][..])
    );
    assert!(one(group, "lodash", "4.17.21").aliases.is_empty());
    assert_eq!(one(group, "ms", "2.0.0").only_dev, Some(false));
    let odd = one(group, "is-odd", "3.0.1");
    assert_eq!((odd.origin, odd.direct), (Some(Origin::Git), true));
    // Followed through two steps.
    for (name, version, only_dev) in [
        ("chokidar", "3.6.0", true),
        ("readdirp", "3.6.0", true),
        ("picomatch", "2.3.1", true),
        ("is-number", "6.0.0", false),
    ] {
        assert_eq!(one(group, name, version).only_dev, Some(only_dev), "{name}");
    }
    let missing = one(group, "not-locked-yet", "");
    assert_eq!((missing.direct, missing.only_dev), (true, Some(true)));
    // None of them writes these down.
    assert!(group.packages.iter().all(|one| one.licence.is_none()));
    assert!(group.packages.iter().all(|one| one.script.is_none()));
}

fn systems(package: &Package) -> Vec<&str> {
    package.systems.only.iter().map(Text::as_str).collect()
}

#[tokio::test]
async fn reads_a_workspace_of_pnpm() {
    let group = group(&shop("pnpm-lock.yaml", PNPM_9)).await;
    assert_eq!(group.kind, Kind::Pnpm);
    is_the_shop(&group, "pnpm-lock.yaml");
    assert_eq!((group.direct, group.brought), (9, 6));
    assert_eq!(
        systems(one(&group, "@esbuild/win32-x64", "0.25.12")),
        ["windows"]
    );
    assert_eq!(
        one(&group, "react", "19.2.0").origin,
        Some(Origin::Registry)
    );
    // Asked for in the settings of pnpm. pnpm itself is not of the project.
    let settings = one(&group, "@pnpm/plugin-better-defaults", "0.2.1");
    assert_eq!((settings.direct, settings.only_dev), (true, None));
    assert!(group.packages.iter().all(|one| one.name != "pnpm"));
}

#[tokio::test]
async fn reads_the_older_format_of_pnpm() {
    let repo = TestRepo::new();
    repo.write(
        "package.json",
        r#"{ "dependencies": { "debug": "^4.3.4" }, "devDependencies": { "esbuild": "^0.18.0" } }"#,
    );
    repo.write("pnpm-lock.yaml", PNPM_6);
    let group = group(&repo).await;
    assert_eq!((group.direct, group.brought, group.own), (2, 4, 0));
    let debug = one(&group, "debug", "4.3.4");
    assert_eq!(
        (debug.direct, debug.only_dev, debug.script),
        (true, Some(false), None)
    );
    // Through a package that was put together with it.
    assert_eq!(one(&group, "has-flag", "4.0.0").only_dev, Some(false));
    let esbuild = one(&group, "esbuild", "0.18.20");
    assert_eq!((esbuild.only_dev, esbuild.script), (Some(true), Some(true)));
    assert_eq!(
        systems(one(&group, "@esbuild/linux-x64", "0.18.20")),
        ["linux"]
    );
}

#[tokio::test]
async fn reads_both_formats_of_yarn() {
    let old = group(&shop("yarn.lock", YARN_1)).await;
    assert_eq!(old.kind, Kind::Yarn);
    is_the_shop(&old, "yarn.lock");
    assert_eq!((old.direct, old.brought), (8, 5));
    // Yarn 1 does not write down the systems.
    assert!(systems(one(&old, "fsevents", "2.3.3")).is_empty());

    let new = group(&shop("yarn.lock", YARN_4)).await;
    assert_eq!(new.kind, Kind::Yarn);
    is_the_shop(&new, "yarn.lock");
    assert_eq!((new.direct, new.brought), (8, 6));
    // It is there twice, once with a small change for Yarn.
    let fsevents = one(&new, "fsevents", "2.3.3");
    assert_eq!(
        (systems(fsevents), fsevents.only_dev),
        (vec!["macos"], Some(true))
    );
    assert_eq!(one(&new, "node-gyp", "11.5.0").only_dev, Some(true));
}

#[tokio::test]
async fn reads_the_modules_of_go() {
    let repo = TestRepo::new();
    repo.write("go.mod", GO_SHOP);
    repo.write("till/go.mod", GO_TILL);
    // The code of others, as `go mod vendor` puts it into a project.
    repo.write("vendor/modules.txt", "# github.com/google/uuid v1.6.0\n");
    repo.write("vendor/github.com/google/uuid/package.json", NPM_ROOT);
    let view = look(&repo).await;
    let [shop, till] = &view.groups[..] else {
        panic!("{view:?}");
    };
    assert_eq!((shop.kind, shop.own), (Kind::Go, 1));
    assert_eq!((shop.direct, shop.brought), (3, 4));
    let pflag = one(shop, "github.com/spf13/pflag", "v1.0.9");
    assert_eq!(
        (pflag.direct, pflag.only_dev, pflag.script),
        (false, None, Some(false))
    );
    // Wanted as a tool, although Go marks it as indirect.
    assert!(one(shop, "golang.org/x/tools", "v0.39.0").direct);
    assert!(one(till, "github.com/spf13/pflag", "v1.0.10").direct);

    // Together, the higher version is used. Most tell Git to ignore this file.
    repo.write(".gitignore", "go.work\n");
    repo.write("go.work", GO_WORK);
    let all = group(&repo).await;
    assert_eq!(all.files, ["go.work", "go.mod", "till/go.mod"]);
    assert_eq!((all.own, all.direct, all.brought), (2, 4, 3));
    let pflag = one(&all, "github.com/spf13/pflag", "v1.0.10");
    assert!(pflag.direct && pflag.asked.is_empty());
}

#[tokio::test]
async fn reads_a_workspace_of_flutter() {
    let repo = TestRepo::new();
    repo.write("pubspec.yaml", DART_SHOP);
    // Packages for others are advised not to commit it.
    repo.write(".gitignore", "pubspec.lock\n");
    repo.write("pubspec.lock", DART_LOCK);
    repo.write("packages/till/pubspec.yaml", DART_TILL);
    let group = group(&repo).await;
    assert_eq!(
        group.files,
        ["pubspec.yaml", "pubspec.lock", "packages/till/pubspec.yaml"]
    );
    // The part `till`, and the folder `printer`.
    assert_eq!((group.kind, group.own), (Kind::Dart, 2));
    assert_eq!((group.direct, group.brought), (5, 4));
    let http = one(&group, "http", "1.6.0");
    assert_eq!(
        (http.direct, http.only_dev, http.script),
        (true, Some(false), None)
    );
    assert_eq!(
        (http.origin, &http.asked[..]),
        (Some(Origin::Registry), &["^1.6.0".into()][..])
    );
    // Only the inner part asks for it. The lock file calls that brought along,
    // as pub looks at the manifest beside it.
    let path = one(&group, "path", "1.9.1");
    assert_eq!(path.asked, [">=1.9.0 <2.0.0"]);
    assert_eq!((path.direct, path.only_dev), (true, Some(false)));
    assert_eq!(one(&group, "flutter_lints", "6.0.0").only_dev, Some(true));
    // The file does not say whether `http` or `flutter_lints` brought it.
    let lints = one(&group, "lints", "6.0.0");
    assert_eq!((lints.direct, lints.only_dev), (false, None));
    assert_eq!(
        one(&group, "window_size", "0.1.0").origin,
        Some(Origin::Git)
    );
    // It has no version of its own.
    let flutter = one(&group, "flutter", "");
    assert_eq!((flutter.origin, flutter.direct), (Some(Origin::Sdk), true));
    assert_eq!(one(&group, "sky_engine", "").origin, Some(Origin::Sdk));
}

#[tokio::test]
async fn takes_the_lock_file_that_the_manifest_asks_for() {
    // After moving to pnpm, the old file of npm was left behind.
    let repo = shop("pnpm-lock.yaml", PNPM_9);
    repo.write(
        "package-lock.json",
        r#"{ "lockfileVersion": 1, "dependencies": {} }"#,
    );
    let view = look(&repo).await;
    let [found] = &view.groups[..] else {
        panic!("{view:?}");
    };
    assert_eq!(found.kind, Kind::Pnpm);
    assert_eq!(
        said(found),
        ["package-lock.json packages_lock_unused pnpm-lock.yaml"]
    );
    // Then it is certain, but the old one is still named.
    let asks = NPM_ROOT.replace(
        "\"private\": true,",
        "\"private\": true, \"packageManager\": \"pnpm@11.1.0\",",
    );
    repo.write("package.json", &asks);
    let view = look(&repo).await;
    is_the_shop(&view.groups[0], "pnpm-lock.yaml");
    let beside = "package-lock.json packages_lock_beside pnpm-lock.yaml";
    assert_eq!(said(&view.groups[0]), [beside]);
    // It asks for one that has no lock file here.
    repo.write("package.json", &asks.replace("pnpm@11.1.0", "yarn@4.12.0"));
    assert_eq!(
        said(&look(&repo).await.groups[0]),
        ["package.json packages_lock_missing Yarn", beside]
    );
    // npm only looks at the first of its own two.
    let repo = TestRepo::new();
    let lock = r#"{ "lockfileVersion": 3, "packages": {} }"#;
    repo.write("package.json", r#"{ "dependencies": { "a": "1" } }"#);
    repo.write("npm-shrinkwrap.json", lock);
    repo.write("package-lock.json", lock);
    assert_eq!(
        said(&look(&repo).await.groups[0]),
        ["package-lock.json packages_lock_beside npm-shrinkwrap.json"]
    );
}

fn said(group: &Group) -> Vec<String> {
    let said = group.troubles.iter();
    said.map(|one| format!("{} {} {}", one.path, one.code, one.detail))
        .collect()
}

/// `resolutions` and catalogs lead to other words than the ones in a manifest.
/// Without them, `react` was there twice, once without a version.
#[tokio::test]
async fn follows_the_rules_of_a_project_with_yarn() {
    let repo = TestRepo::new();
    repo.write(
        "package.json",
        r#"{
  "workspaces": ["till"],
  "dependencies": { "react": "^19.0.0", "debug": "catalog:", "other": "^2" },
  "devDependencies": { "ms": "catalog:tools" },
  "resolutions": { "react": "19.2.0", "debug/ms": "npm:2.0.0" }
}"#,
    );
    repo.write(
        "till/package.json",
        r#"{ "dependencies": { "react": "^18" } }"#,
    );
    // Everything else in there stays unread, as it could be a password.
    repo.write(
        ".yarnrc.yml",
        "nodeLinker: node-modules\ncatalog:\n  debug: ^4.3.4\ncatalogs:\n  tools:\n    ms: ^2.1.3\n",
    );
    let entry = |wish: &str, version: &str, needs: &str| {
        let (name, _) = wish.split_once('@').unwrap();
        format!(
            "\"{wish}\":\n  version: {version}\n  resolution: \"{name}@npm:{version}\"\n{needs}\n"
        )
    };
    repo.write(
        "yarn.lock",
        &[
            "__metadata:\n  version: 8\n\n".to_owned(),
            entry(
                "debug@npm:^4.3.4",
                "4.3.4",
                "  dependencies:\n    ms: \"npm:2.1.2\"\n",
            ),
            entry("ms@npm:2.0.0", "2.0.0", ""),
            entry("ms@npm:^2.1.3", "2.1.3", ""),
            entry("other@npm:^1", "1.9.0", ""),
            entry("react@npm:19.2.0", "19.2.0", ""),
            "\"till@workspace:till\":\n  version: 0.0.0-use.local\n  \
             resolution: \"till@workspace:till\"\n"
                .to_owned(),
        ]
        .concat(),
    );
    let group = group(&repo).await;
    assert_eq!((group.packages.len(), group.direct), (5, 4));
    let react = one(&group, "react", "19.2.0");
    assert_eq!(react.asked, ["^19.0.0", "^18"]);
    assert!(react.direct && !react.probable);
    assert!(!one(&group, "debug", "4.3.4").probable);
    assert!(!one(&group, "ms", "2.0.0").direct);
    assert!(one(&group, "ms", "2.1.3").direct);
    // Nobody can be certain of the one that is not in the words of the file.
    let other = one(&group, "other", "1.9.0");
    assert!(other.direct && other.probable);
    assert_eq!((&other.asked[0], other.only_dev), (&"^2".into(), None));
}

#[tokio::test]
async fn says_what_is_missing_from_a_workspace_of_go() {
    let repo = TestRepo::new();
    repo.write("go.mod", GO_SHOP);
    repo.write("till/go.mod", GO_TILL);
    let work = GO_WORK.replace("./till", "./till\n\t../lib");
    assert_ne!(work, GO_WORK);
    repo.write("go.work", &work);
    let view = look(&repo).await;
    let troubles = &view.groups[0].troubles;
    assert_eq!(troubles.len(), 1, "{troubles:?}");
    assert_eq!(
        (&*troubles[0].path, troubles[0].code, &*troubles[0].detail),
        ("go.work", "packages_part_missing", "../lib")
    );
    assert_eq!((view.groups[0].direct, view.groups[0].brought), (4, 3));
}
