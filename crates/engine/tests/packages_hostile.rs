//! Files that were made to keep the program busy, each through the same function
//! as the page and with a clock. What they are is no secret, but the next one
//! will be another: so this only asks for an answer in time.
#![allow(clippy::unwrap_used)]

mod common;

use std::time::{Duration, Instant};

use common::TestRepo;
use owo_git_domain::packages::Overview;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;

const LONGEST: Duration = Duration::from_secs(7);

/// `None` if the whole project was too much.
async fn look(repo: &TestRepo) -> Option<Overview> {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    let start = Instant::now();
    let answer = workspace.packages(&id).await;
    assert!(start.elapsed() < LONGEST, "{:?}", start.elapsed());
    match answer {
        Ok(view) => Some(view),
        Err(error) => {
            assert_eq!(error.code, "packages_tangled");
            None
        }
    }
}

fn many(count: usize, line: impl Fn(usize) -> String) -> String {
    (0..count).map(line).collect()
}

const REACT: &str = r#"{ "dependencies": { "react": "^19.0.0" } }"#;

#[tokio::test]
async fn npm_answers_in_time() {
    let repo = TestRepo::new();
    let needs = many(300, |at| format!("\"p{at}\": \"1\", "));
    let entries = many(3_000, |at| {
        format!(", \"node_modules/p{at}\": {{ \"dependencies\": {{ {needs} \"a\": \"1\" }} }}")
    });
    let lock = format!("{{ \"lockfileVersion\": 3, \"packages\": {{ \"\": {{}}{entries} }} }}");
    repo.write("package.json", REACT);
    repo.write("package-lock.json", &lock);
    look(&repo).await;
}

#[tokio::test]
async fn pnpm_answers_in_time() {
    let repo = TestRepo::new();
    let name = "c".repeat(200_000);
    let shared = many(30_000, |at| format!("    p{at}:\n      specifier: ^1\n"));
    let lock = format!(
        "lockfileVersion: '9.0'\ncatalogs:\n  ? {name}\n  :\n{shared}importers:\n  .: {{}}\n"
    );
    repo.write("package.json", REACT);
    repo.write("pnpm-lock.yaml", &lock);
    look(&repo).await.unwrap();
}

#[tokio::test]
async fn yarn_answers_in_time() {
    let repo = TestRepo::new();
    let needs = many(500, |at| format!("    p{at} \"^1\"\n"));
    let entries = many(500, |at| {
        format!("p{at}@^1:\n  version \"1.0.0\"\n  dependencies:\n{needs}\n")
    });
    repo.write("package.json", REACT);
    repo.write("yarn.lock", &format!("# yarn lockfile v1\n\n{entries}"));
    look(&repo).await;
}

#[tokio::test]
async fn cargo_answers_in_time() {
    let repo = TestRepo::new();
    let inner = many(17_000, |at| format!("[a.b{at}.c]\n"));
    let outer = many(17_000, |at| format!("[a.b{at}]\n"));
    repo.write("Cargo.toml", "[dependencies]\na = \"1\"\n");
    repo.write("Cargo.lock", &format!("{inner}{outer}"));
    // Small enough for all limits, and written so that none of them counts it.
    let inner = many(8_000, |at| format!("[\"a.b{at}.c\"]\n"));
    repo.write("two/Cargo.toml", &inner);
    look(&repo).await;
}

#[tokio::test]
async fn go_answers_in_time_and_leaves_time_for_the_next() {
    let repo = TestRepo::new();
    let word = "a".repeat(890_000);
    let lines = "a\n".repeat(49_000);
    repo.write("a/go.mod", &format!("module a\n{word} (\n{lines})\n"));
    repo.write("b/go.mod", "module b\ngo 1.24\nrequire a.b/c v1.0.0\n");
    let view = look(&repo).await.unwrap();
    assert_eq!(view.groups.len(), 1);
    assert_eq!(
        (&*view.groups[0].folder, view.groups[0].packages.len()),
        ("b", 1)
    );
}

#[tokio::test]
async fn dart_answers_in_time() {
    let repo = TestRepo::new();
    let entries = many(60_000, |at| {
        format!("  p{at}: {{ version: \"1\", dependency: x }}\n")
    });
    repo.write("pubspec.yaml", "dependencies:\n  http: ^1.6.0\n");
    repo.write("pubspec.lock", &format!("packages:\n{entries}"));
    look(&repo).await;
}

/// Every folder around a module was looked at again for each of them, and each
/// `go.work` that cannot be read was a group of its own.
#[tokio::test]
async fn deep_folders_answer_in_time_and_do_not_fill_the_page() {
    let repo = TestRepo::new();
    let deep = "d/".repeat(55);
    for at in 0..40 {
        let mut folder = format!("m{at}/{deep}");
        repo.write(&format!("{folder}go.mod"), "require a.b/c v1.0.0\n");
        while let Some(end) = folder.trim_end_matches('/').rfind('/') {
            folder.truncate(end + 1);
            repo.write(&format!("{folder}go.work"), "use (\n");
        }
    }
    // Deeper than anybody goes.
    repo.write(
        &format!("{}go.mod", "e/".repeat(70)),
        "require a.b/c v1.0.0\n",
    );
    let view = look(&repo).await.unwrap();
    assert_eq!((view.groups.len(), view.cut), (200, true));
    // One for each `go.work`, and one for each module.
    assert_eq!(view.left_out, 40 * 55 + 40 - 200);
}

/// Addresses can hold a password. Every reader gets one in every place where
/// an address can be.
#[tokio::test]
async fn no_password_is_ever_shown() {
    let repo = TestRepo::new();
    let address = "https://me:secret@a.b/c.tgz";
    let manifest = format!(
        r#"{{ "dependencies": {{ "a": "{address}", "{address}": "1" }},
             "resolutions": {{ "a": "{address}" }} }}"#
    );
    for folder in ["npm", "pnpm", "yarn", "berry"] {
        repo.write(&format!("{folder}/package.json"), &manifest);
    }
    repo.write(
        "npm/package-lock.json",
        &format!(
            r#"{{ "lockfileVersion": 3, "packages": {{ "": {{}},
                 "node_modules/a": {{ "version": "{address}", "resolved": "{address}" }},
                 "node_modules/b": {{ "name": "{address}", "license": "{address}" }} }} }}"#
        ),
    );
    repo.write(
        "pnpm/pnpm-lock.yaml",
        &format!(
            "lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n      a:\n        \
             specifier: {address}\n        version: {address}\npackages:\n  a@{address}:\n    \
             version: 1.0.0\n  '{address}': {{}}\nsnapshots:\n  a@{address}: {{}}\n  '{address}': {{}}\n"
        ),
    );
    repo.write(
        "yarn/yarn.lock",
        &format!("\"{address}\":\n  version \"1.0.0\"\n  resolved \"{address}\"\n"),
    );
    repo.write(
        "berry/yarn.lock",
        &format!(
            "__metadata:\n  version: 8\n\"{address}\":\n  version: 1.0.0\n  resolution: \"{address}\"\n"
        ),
    );
    repo.write(
        "cargo/Cargo.toml",
        &format!("[dependencies]\na = {{ git = \"{address}\" }}\nb = \"{address}\"\n"),
    );
    repo.write(
        "cargo/Cargo.lock",
        &format!(
            "[[package]]\nname = \"a\"\nversion = \"{address}\"\nsource = \"git+{address}\"\n"
        ),
    );
    repo.write("go/go.mod", &format!("require {address} v1.0.0\n"));
    repo.write(
        "dart/pubspec.yaml",
        &format!("dependencies:\n  a:\n    git: {address}\n  b: {address}\n"),
    );
    repo.write(
        "dart/pubspec.lock",
        &format!(
            "packages:\n  a:\n    dependency: \"direct main\"\n    source: git\n    description:\n      \
             url: \"{address}\"\n    version: \"{address}\"\n"
        ),
    );
    let view = look(&repo).await.unwrap();
    assert_eq!(view.groups.len(), 7);
    let shown = serde_json::to_string(&view).unwrap();
    assert!(!shown.contains("secret"), "{shown}");
    let yarn = view.groups.iter().find(|group| group.folder == "yarn");
    let mut packages = yarn.unwrap().packages.iter();
    assert!(packages.any(|one| one.name == "https://a.b/c.tgz"));
}
