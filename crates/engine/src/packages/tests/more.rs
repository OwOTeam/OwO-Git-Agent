//! The files of pnpm, Yarn, Go and Dart, above all the ones that are damaged,
//! too new, or made to harm.

use super::*;

const PNPM_6: &str = include_str!("../../../tests/packages/pnpm-6.yaml");
const YARN_1: &str = include_str!("../../../tests/packages/yarn-1.lock");
const YARN_4: &str = include_str!("../../../tests/packages/yarn-4.lock");
const GO: &str = include_str!("../../../tests/packages/go-shop.mod");
const DART: &str = include_str!("../../../tests/packages/dart-shop.yaml");
const DART_LOCK: &str = include_str!("../../../tests/packages/dart-shop.lock");

/// All kinds with a manifest that asks for something, and their lock files.
pub(super) fn samples() -> [(Kind, &'static str, &'static str); 6] {
    [
        (Kind::Pnpm, REACT, PNPM),
        (Kind::Pnpm, REACT, PNPM_6),
        (Kind::Yarn, REACT, YARN_1),
        (Kind::Yarn, REACT, YARN_4),
        (Kind::Go, GO, "a.b/c v1.0.0 h1:x=\n"),
        (Kind::Dart, DART, DART_LOCK),
    ]
}

/// The only group of one manifest with its lock file.
fn group(kind: Kind, manifest: &str, lock: Option<&str>) -> Group {
    let (mut groups, _) = groups(vec![found(kind, "", manifest, lock)]);
    assert_eq!(groups.len(), 1, "{groups:?}");
    groups.remove(0)
}

#[test]
fn says_which_formats_are_too_new_or_too_old() {
    for (kind, lock, detail) in [
        (
            Kind::Pnpm,
            "lockfileVersion: 5.4\n",
            "pnpm, lockfileVersion 5.4",
        ),
        // The next format of pnpm, with one of today before it.
        (
            Kind::Pnpm,
            "---\nlockfileVersion: '9.0'\n\n---\n{\n\t\"lockfileVersion\": \"13.0\",\n}\n",
            "pnpm, lockfileVersion 13.0",
        ),
        (
            Kind::Yarn,
            "__metadata:\n  version: 11\n",
            "Yarn, version 11",
        ),
        (
            Kind::Yarn,
            "{ \"__metadata\": { \"version\": 13 } }",
            "Yarn 6",
        ),
    ] {
        let group = group(kind, REACT, Some(lock));
        assert_eq!(group.kind, kind);
        let (_, code, said) = trouble(&group);
        assert_eq!((code, said), ("packages_unsupported", detail));
        // What the manifest says is still true.
        assert_eq!(names(&group.packages), ["react ?"]);
    }
}

#[test]
fn a_damaged_file_names_its_line() {
    // Neither of the package managers writes values that stand for others, or
    // short forms for names. They are refused, so the line is certain.
    let pnpm = "lockfileVersion: '9.0'\na: &b c\nd: *b\n";
    let odd = "{ \"lockfileVersion\": 3, \"packages\": {\n\"a\": {},\n\"b\": 7 } }";
    let tag = "%TAG !x! tag:a.b,2000:\n---\nlockfileVersion: '9.0'\n";
    let yarn = "__metadata:\n  version: &a 8\nb: *a\n";
    let dart = "packages:\n  http: &a b\n  path: *a\n";
    let wishes = "dependencies:\n  a: &x 1\n  b: *x\n";
    let old_yarn = "react@^19:\n  version\n    odd\n";
    let module = "module a.b/c\nrequire (\n\ta.b/d\n)\n";
    for (kind, manifest, lock, path, line) in [
        (Kind::Npm, REACT, odd, "package-lock.json", "3"),
        (Kind::Pnpm, REACT, pnpm, "pnpm-lock.yaml", "2"),
        (Kind::Pnpm, REACT, tag, "pnpm-lock.yaml", "1"),
        (Kind::Pnpm, REACT, "a: 1\n", "pnpm-lock.yaml", "1"),
        (Kind::Yarn, REACT, old_yarn, "yarn.lock", "3"),
        (Kind::Yarn, REACT, yarn, "yarn.lock", "2"),
        (Kind::Dart, HTTP, dart, "pubspec.lock", "2"),
        (Kind::Dart, wishes, "", "pubspec.yaml", "2"),
        (Kind::Dart, "- a\n", "", "pubspec.yaml", "1"),
        (Kind::Go, module, "", "go.mod", "3"),
    ] {
        let group = group(kind, manifest, Some(lock));
        let expected = (path, "packages_unreadable", line);
        assert_eq!(trouble(&group), expected, "{manifest}{lock}");
    }
}

#[test]
fn settings_of_yarn_are_only_read_for_their_catalogs() {
    let manifest =
        r#"{ "dependencies": { "react": "^18" }, "resolutions": { "react": "^19.0.0" } }"#;
    let lock = "__metadata:\n  version: 8\n\"react@npm:^19.0.0\":\n  version: 19.2.0\n";
    let read = |settings: Option<&str>| {
        let mut yarn = found(Kind::Yarn, "", manifest, Some(lock));
        yarn.settings = settings.map(|text| paper(".yarnrc.yml", text));
        let (mut groups, _) = groups(vec![yarn]);
        groups.remove(0)
    };
    // The other rules count in any case.
    for settings in [None, Some("a: [\n"), Some("catalog: [\n")] {
        let group = read(settings);
        assert_eq!(names(&group.packages), ["react 19.2.0"]);
        assert!(group.packages[0].direct && !group.packages[0].probable);
        let is_wanted = settings.is_some_and(|text| text.contains("catalog"));
        assert_eq!(group.troubles.len(), usize::from(is_wanted));
    }
}

#[test]
fn a_new_wish_is_shown_before_it_is_locked() {
    let empty = "# yarn lockfile v1\n\n\n";
    let react = group(Kind::Yarn, REACT, Some(empty));
    assert_eq!(names(&react.packages), ["react ?"]);
    assert!(react.troubles.is_empty());
    let react = group(Kind::Pnpm, REACT, Some("lockfileVersion: '9.0'\n"));
    assert_eq!(names(&react.packages), ["react ?"]);
    let http = group(Kind::Dart, HTTP, Some("packages: {}\n"));
    assert_eq!(names(&http.packages), ["http ?"]);
    let http = group(Kind::Dart, HTTP, None);
    assert_eq!(trouble(&http), ("pubspec.yaml", "packages_no_lock", ""));
}

#[test]
fn a_package_that_pnpm_needs_itself_can_also_be_of_the_project() {
    let lock = "\
---
lockfileVersion: '9.0'
importers:
  .:
    packageManagerDependencies:
      react: {specifier: 19.2.0, version: 19.2.0}
    configDependencies:
      settings: {specifier: 1.0.0, version: 1.0.0}
snapshots:
  react@19.2.0: {}
  settings@1.0.0: {}
---
lockfileVersion: '9.0'
importers:
  .:
    dependencies:
      react: {specifier: ^19.0.0, version: 19.2.0}
snapshots:
  react@19.2.0: {}
";
    let group = group(Kind::Pnpm, REACT, Some(lock));
    assert_eq!(names(&group.packages), ["react 19.2.0", "settings 1.0.0"]);
    let react = &group.packages[0];
    assert_eq!((react.direct, react.only_dev), (true, Some(false)));
}

#[test]
fn old_files_of_go_say_that_something_may_be_missing() {
    let old = "module a.b/c\ngo 1.16\nrequire x.y/z v1.0.0\n";
    let more = "x.y/z v1.0.0 h1:a=\nx.y/z v1.0.0/go.mod h1:b=\nx.y/more v1.0.0 h1:c=\n";
    let partial = group(Kind::Go, old, Some(more));
    assert_eq!(trouble(&partial), ("go.mod", "packages_incomplete", ""));
    assert_eq!(partial.files, ["go.mod", "go.sum"]);
    assert_eq!(names(&partial.packages), ["x.y/z v1.0.0"]);
    let whole = group(Kind::Go, old, Some("x.y/z v1.0.0 h1:a=\n"));
    assert!(whole.troubles.is_empty());
    // A newer one names everything, so nothing else has to be read.
    let new = old.replace("1.16", "1.26");
    let new = group(Kind::Go, &new, Some(more));
    assert!(new.troubles.is_empty());
    assert_eq!(new.files, ["go.mod"]);
}

#[test]
fn manifests_that_ask_for_nothing_are_only_counted() {
    let (groups, bare) = groups(vec![
        found(Kind::Go, "", "module a.b/c\n\ngo 1.26\n", None),
        found(Kind::Dart, "app", "name: app\n", None),
        found(Kind::Dart, "empty", "", None),
    ]);
    assert_eq!((groups.len(), bare), (0, 3));
}

#[test]
fn a_part_belongs_to_the_nearest_lock_file_that_knows_it() {
    let root = r#"{ "workspaces": ["apps/*"], "dependencies": { "react": "^19.0.0" } }"#;
    let (groups, _) = groups(vec![
        found(Kind::Yarn, "", root, Some(YARN_1)),
        npm("apps/web", REACT, None),
        npm("example", REACT, None),
        found(Kind::Dart, "app", "workspace: [a]\n", Some(DART_LOCK)),
        found(Kind::Dart, "app/a", "resolution: workspace\n", None),
        found(Kind::Dart, "app/b", HTTP, None),
    ]);
    let files: Vec<_> = groups.iter().map(|group| group.files.join(" ")).collect();
    assert_eq!(
        files,
        [
            "package.json yarn.lock apps/web/package.json",
            "app/pubspec.yaml app/pubspec.lock app/a/pubspec.yaml",
            "app/b/pubspec.yaml",
            "example/package.json",
        ]
    );
}

#[test]
fn every_kind_survives_files_that_end_anywhere() {
    for (kind, manifest, lock) in samples() {
        for step in 0..150 {
            let part = |text: &str| text[..text.len() * step / 150].to_owned();
            let mut bent = part(lock);
            bent.extend(lock.chars().rev().take(step));
            let _ = groups(vec![
                found(kind, "", manifest, Some(&part(lock))),
                found(kind, "bent", manifest, Some(&bent)),
                found(kind, "half", &part(manifest), Some(lock)),
            ]);
        }
    }
}

/// None of them may crash the program.
#[test]
fn every_kind_survives_files_that_are_made_to_harm() {
    let start = "lockfileVersion: '9.0'\n";
    let deep = format!("{start}a: {}", "[".repeat(1_000_000));
    let items = format!("{start}a:\n  {}", "- ".repeat(1_000_000));
    let steps: Vec<String> = (0..3000)
        .map(|at| format!("{}a:", " ".repeat(at)))
        .collect();
    let steps = format!("{start}{}", steps.join("\n"));
    let long = format!("{start}a: \"{}", "\n  b".repeat(500_000));
    // A thousand packages that need each other.
    let all: String = (0..1000)
        .map(|at| format!("      p{at}: 1.0.0\n"))
        .collect();
    let ring: String = (0..500)
        .map(|at| format!("  p{at}@1.0.0:\n    dependencies:\n{all}"))
        .collect();
    let ring = format!("{start}snapshots:\n{ring}");
    let quotes = "\"".repeat(1_000_000);
    let brackets = "(".repeat(1_000_000);
    for text in [&deep, &items, &steps, &long, &ring, &quotes, &brackets] {
        for kind in [Kind::Pnpm, Kind::Yarn, Kind::Go, Kind::Dart] {
            let _ = groups(vec![
                found(kind, "", REACT, Some(text)),
                found(kind, "a", text, None),
            ]);
        }
    }
}

/// The word before the bracket was looked at for every line below it.
#[test]
fn a_long_word_counts_once() {
    let word = "a".repeat(890_000);
    let text = format!("module a\n{word} (\n{})\n", "a\n".repeat(49_000));
    let good = "module b\ngo 1.24\nrequire a.b/c v1.0.0\n";
    let found = vec![
        found(Kind::Go, "a", &text, None),
        found(Kind::Go, "b", good, None),
    ];
    let mut reading = reading();
    for one in found {
        reading.add(one);
    }
    assert!(reading.for_files.spent().0 < 5_000_000);
    let (groups, _) = reading.groups();
    assert_eq!(names(&groups[0].packages), ["a.b/c v1.0.0"]);
}

#[test]
fn a_catalog_with_a_long_name_is_looked_up_once() {
    let catalog = "c".repeat(200_000);
    let all = |line: &dyn Fn(usize) -> String| (0..2_000).map(line).collect::<String>();
    let shared = all(&|at| format!("    p{at}:\n      specifier: ^1.0.0\n"));
    let wishes = all(&|at| format!("      p{at}:\n        version: 1.0.0\n"));
    let entries = all(&|at| format!("  p{at}@1.0.0: {{}}\n"));
    let lock = format!(
        "lockfileVersion: '9.0'\ncatalogs:\n  ? {catalog}\n  :\n{shared}importers:\n  .:\n    \
         dependencies:\n{wishes}packages:\n{entries}snapshots:\n{entries}"
    );
    let group = group(
        Kind::Pnpm,
        r#"{ "dependencies": { "p1": "^1" } }"#,
        Some(&lock),
    );
    assert!(group.troubles.is_empty(), "{:?}", group.troubles);
    assert_eq!(group.packages.len(), 2_000);
}

/// A key with many parts takes 1 KB for each in the library for TOML.
#[test]
fn toml_that_is_too_tangled_never_gets_to_the_library() {
    let pairs = |range: std::ops::Range<usize>, end: &str| -> String {
        range.map(|at| format!("[a.b{at}{end}]\n")).collect()
    };
    let again = format!("{}{}", pairs(0..17_000, ".c"), pairs(0..17_000, ""));
    let deep: String = (0..20_000)
        .map(|at| format!("{at}{}=1\n", ".a".repeat(16)))
        .collect();
    let normal: String = (0..5_000)
        .map(|at| {
            format!("[[package]]\nname = \"p{at}\"\nversion = \"1.0.0\"\nsource = \"registry+a\"\n")
        })
        .collect();
    let manifest = "[package]\nname = \"shop\"\n[dependencies]\np1 = \"1\"\n";
    for lock in [&again, &deep] {
        let group = group(Kind::Cargo, manifest, Some(lock));
        assert_eq!(trouble(&group).1, "packages_tangled");
    }
    let shop = "[[package]]\nname = \"shop\"\nversion = \"0.1.0\"\ndependencies = [\"p1\"]\n";
    let group = group(Kind::Cargo, manifest, Some(&format!("{shop}{normal}")));
    assert!(group.troubles.is_empty(), "{:?}", group.troubles);
    assert_eq!(group.packages.len(), 5_000);
}
