//! What happens with several lock files, with parts that are not there, and with
//! more than the program reads.

use super::*;

fn codes(groups: &[Group]) -> Vec<Vec<&str>> {
    let codes = |group: &Group| group.troubles.iter().map(|one| one.code).collect();
    groups.iter().map(codes).collect()
}

#[test]
fn the_end_of_a_line_can_be_written_in_another_way() {
    // YAML also takes a single `\r`. Nearly four million values had no mark.
    let text = "a: 1\r".repeat(600_001);
    for kind in [Kind::Pnpm, Kind::Yarn, Kind::Dart] {
        let (groups, _) = groups(vec![found(kind, "", REACT, Some(&text))]);
        assert_eq!(codes(&groups), [["too_large"]], "{kind:?}");
    }
}

#[test]
fn values_count_even_with_few_marks_between_them() {
    let deep = format!("{}{},", "[".repeat(35), "]".repeat(35));
    let text = format!("lockfileVersion: '9.0'\na: [{}]\n", deep.repeat(60_000));
    let (groups, _) = groups(vec![found(Kind::Pnpm, "", REACT, Some(&text))]);
    assert_eq!(codes(&groups), [["too_large"]]);
}

#[test]
fn a_name_that_every_version_leads_to_is_kept_once() {
    // With a copy for each version, this file of one megabyte would need 18 GB.
    let long = "x".repeat(400_000);
    let lines: String = (0..45_000).map(|at| format!("a v1.0.{at}\n")).collect();
    let text = format!("module b\nreplace a => {long} v1.0.0\nrequire (\n{lines})\n");
    let (groups, _) = quickly(|| groups(vec![found(Kind::Go, "", &text, None)]));
    let [package] = &groups[0].packages[..] else {
        panic!("{}", groups[0].packages.len());
    };
    assert!(package.name.len() < 400 && package.asked.len() == 10);
}

#[test]
fn all_lock_files_together_have_a_limit() {
    // Two of them have three fifths of what one may have, and one is small.
    let large = format!("lockfileVersion: '9.0'\n{}", "\n".repeat(360_000));
    let old = "module a.b/c\ngo 1.16\nrequire x.y/z v1.0.0\n";
    let sums = "x.y/z v1.0.0 h1:a=\n".repeat(120_000);
    let (groups, _) = groups(vec![
        found(Kind::Pnpm, "a", REACT, Some(&large)),
        found(Kind::Go, "b", old, Some(&sums)),
        found(Kind::Pnpm, "c", REACT, Some("lockfileVersion: '9.0'\n")),
    ]);
    let codes = codes(&groups);
    assert!(codes[0].is_empty() && codes[2].is_empty(), "{codes:?}");
    assert_eq!(codes[1], ["packages_too_many", "packages_incomplete"]);
    // What the manifest says is still there.
    assert_eq!(names(&groups[1].packages), ["x.y/z v1.0.0"]);
}

#[test]
fn says_which_of_several_lock_files_was_used() {
    let lock = |kind, name: &str, text: &str| Lock::Paper(kind, paper(name, text));
    let both = |old: &str| {
        let mut both = npm("", REACT, None);
        both.locks = vec![
            lock(Kind::Npm, "package-lock.json", old),
            lock(Kind::Pnpm, "pnpm-lock.yaml", PNPM),
            lock(Kind::Yarn, "yarn.lock", ""),
        ];
        let (mut groups, _) = groups(vec![both]);
        groups.remove(0)
    };
    let said = |group: &Group| -> Vec<String> {
        let said = group.troubles.iter();
        said.map(|one| format!("{} {} {}", one.path, one.code, one.detail))
            .collect()
    };
    let group = both(LOCKED);
    assert_eq!(group.kind, Kind::Npm);
    assert_eq!(group.files, ["package.json", "package-lock.json"]);
    assert_eq!(
        said(&group),
        [
            "pnpm-lock.yaml packages_lock_unused package-lock.json",
            "yarn.lock packages_lock_unused package-lock.json",
        ]
    );
    // One that is too old must not hide one that can be read.
    let group = both(r#"{ "lockfileVersion": 1 }"#);
    assert_eq!(group.kind, Kind::Pnpm);
    assert_eq!(group.files, ["package.json", "pnpm-lock.yaml"]);
    assert_eq!(
        said(&group),
        [
            "package-lock.json packages_lock_unused pnpm-lock.yaml",
            "yarn.lock packages_lock_unused pnpm-lock.yaml",
        ]
    );
}

#[test]
fn knows_the_package_manager_that_a_manifest_asks_for() {
    for (text, expected) in [
        (
            r#"{ "packageManager": "pnpm@11.1.0+sha512.0a" }"#,
            Some(Kind::Pnpm),
        ),
        (r#"{ "packageManager": "yarn@4.12.0" }"#, Some(Kind::Yarn)),
        (r#"{ "packageManager": "npm@11.6.0" }"#, Some(Kind::Npm)),
        (r#"{ "packageManager": "other@1.0.0" }"#, None),
        (r#"{ "packageManager": 7 }"#, None),
        ("{}", None),
        ("{", None),
    ] {
        let writer = manager_of(&paper("package.json", text));
        assert_eq!(writer, expected.map(Writer::Known), "{text}");
    }
    let bun = manager_of(&paper(
        "package.json",
        r#"{ "packageManager": "bun@1.3.0" }"#,
    ));
    assert_eq!(bun, Some(Writer::Other("Bun")));
}

#[test]
fn a_part_outside_of_the_project_is_named() {
    let module = |folder: &str| {
        let text = format!("module x.y/{folder}\n\ngo 1.26\n\nrequire a.b/c v1.0.0\n");
        found(Kind::Go, folder, &text, None)
    };
    let work = |folder: &str, uses: &str| {
        let mut work = found(
            Kind::Go,
            folder,
            &format!("go 1.26\n\nuse (\n{uses})\n"),
            None,
        );
        work.manifest.path = join(folder, "go.work");
        work
    };
    let (groups, _) = groups(vec![
        module("app"),
        module("app/tool"),
        work("", "\t./app\n\t./app/tool\n\t../lib\n"),
        // It has one that the other one names as well. That one is not missing.
        work("app", "\t./tool\n"),
    ]);
    assert_eq!(groups.len(), 2);
    let missing = ("go.work", "packages_part_missing", "../lib");
    assert_eq!(trouble(&groups[0]), missing);
    assert_eq!(groups[0].files, ["go.work", "app/go.mod"]);
    assert!(groups[1].troubles.is_empty());
}

#[test]
fn a_workspace_of_dart_needs_all_of_its_manifests() {
    let root = "name: shop\nworkspace: [app, 'tools/*']\ndev_dependencies:\n  melos: ^7.0.0\n";
    let part = |asks: &str| format!("resolution: workspace\n{asks}");
    let lock = "packages:\n  melos: {dependency: direct dev, source: hosted, version: 7.0.0}\n  \
                http: {dependency: transitive, source: hosted, version: 1.6.0}\n";
    let only_dev = |parts: Vec<Found>| {
        let mut all = vec![found(Kind::Dart, "", root, Some(lock))];
        all.extend(parts);
        let (groups, _) = groups(all);
        let packages = groups[0].packages.iter();
        packages
            .map(|one| (one.name.clone(), one.only_dev))
            .collect::<Vec<_>>()
    };
    let app = || found(Kind::Dart, "app", &part(HTTP), None);
    let tool = found(Kind::Dart, "tools/a", &part(""), None);
    let http = ("http".to_owned(), Some(false));
    assert_eq!(
        only_dev(vec![app(), tool]),
        [http.clone(), ("melos".to_owned(), Some(true))]
    );
    // One is missing, and it could use both of them.
    assert_eq!(only_dev(vec![app()]), [http, ("melos".to_owned(), None)]);
}
