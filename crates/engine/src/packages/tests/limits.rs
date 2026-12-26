//! What happens with several lock files, with parts that are not there, and with
//! more than the program reads.

use owo_git_domain::packages::budget;

use super::*;

fn codes(groups: &[Group]) -> Vec<Vec<&str>> {
    let codes = |group: &Group| group.troubles.iter().map(|one| one.code).collect();
    groups.iter().map(codes).collect()
}

#[test]
fn the_end_of_a_line_can_be_written_in_another_way() {
    // YAML also takes a single `\r`. Nearly four million values had no mark.
    let text = "a: 1\r".repeat(1_000_001);
    for kind in [Kind::Pnpm, Kind::Yarn, Kind::Dart] {
        let (groups, _) = groups(vec![found(kind, "", REACT, Some(&text))]);
        assert_eq!(codes(&groups), [["too_large"]], "{kind:?}");
    }
}

#[test]
fn values_count_even_with_few_marks_between_them() {
    // A list in a list in a list, and only one end of a line for all of them.
    let text = format!("a:\n{}", format!("  {}b\n", "- ".repeat(35)).repeat(26_000));
    let (groups, _) = groups(vec![found(Kind::Dart, "", REACT, Some(&text))]);
    assert_eq!(codes(&groups), [["too_large"]]);
}

#[test]
fn a_name_that_every_version_leads_to_is_kept_once() {
    // With a copy for each version, this file of one megabyte would need 18 GB.
    let long = "x".repeat(400_000);
    let lines: String = (0..45_000).map(|at| format!("a v1.0.{at}\n")).collect();
    let text = format!("module b\nreplace a => {long} v1.0.0\nrequire (\n{lines})\n");
    let mut reading = reading();
    reading.add(found(Kind::Go, "", &text, None));
    let (steps, kept) = reading.for_files.spent();
    assert!(steps < 10_000_000 && kept < 10_000_000, "{steps} {kept}");
    let (groups, _) = reading.groups();
    let [package] = &groups[0].packages[..] else {
        panic!("{}", groups[0].packages.len());
    };
    assert!(package.name.len() < 400 && package.asked.len() == 10);
}

#[test]
fn all_lock_files_together_have_a_limit() {
    // Four of them have nine tenths of what one may have, and one is small.
    let old = "module a.b/c\ngo 1.16\nrequire x.y/z v1.0.0\n";
    let sums = "x.y/z v1.0.0 h1:a=\n".repeat(180_000);
    let module = |folder: &str| found(Kind::Go, folder, old, Some(&sums));
    let (groups, _) = groups(vec![
        module("a"),
        module("b"),
        module("c"),
        module("d"),
        found(Kind::Pnpm, "e", REACT, Some("lockfileVersion: '9.0'\n")),
    ]);
    let codes = codes(&groups);
    let is_read = |at: usize| codes[at].is_empty();
    assert!([0, 1, 2, 4].into_iter().all(is_read), "{codes:?}");
    assert_eq!(codes[3], ["packages_too_many", "packages_incomplete"]);
    // What the manifest says is still there.
    assert_eq!(names(&groups[3].packages), ["x.y/z v1.0.0"]);
}

/// Three lock files, and what is said about them.
fn several(old: &str, change: impl FnOnce(&mut Found)) -> (Group, Vec<String>) {
    let lock = |kind, name: &str, text: &str| Lock::Paper(kind, paper(name, text));
    let mut all = npm("", REACT, None);
    all.locks = vec![
        lock(Kind::Npm, "package-lock.json", old),
        lock(Kind::Pnpm, "pnpm-lock.yaml", PNPM),
        lock(Kind::Yarn, "yarn.lock", ""),
    ];
    change(&mut all);
    let (mut groups, _) = groups(vec![all]);
    let group = groups.remove(0);
    let said = group.troubles.iter();
    let said = said.map(|one| format!("{} {} {}", one.path, one.code, one.detail));
    let said = said.collect();
    (group, said)
}

#[test]
fn says_which_of_several_lock_files_was_used() {
    let (group, said) = several(LOCKED, |_| {});
    assert_eq!(group.kind, Kind::Npm);
    assert_eq!(group.files, ["package.json", "package-lock.json"]);
    assert_eq!(
        said,
        [
            "pnpm-lock.yaml packages_lock_unused package-lock.json",
            "yarn.lock packages_lock_unused package-lock.json",
        ]
    );
    // One that is too old must not hide one that can be read.
    let unused = [
        "package-lock.json packages_lock_unused pnpm-lock.yaml",
        "yarn.lock packages_lock_unused pnpm-lock.yaml",
    ];
    let (group, said) = several(r#"{ "lockfileVersion": 1 }"#, |_| {});
    assert_eq!(group.kind, Kind::Pnpm);
    assert_eq!(group.files, ["package.json", "pnpm-lock.yaml"]);
    assert_eq!(said, unused);
    // The same is true for one with the marks of a conflict, but it is named.
    let (group, said) = several("{\n<<<<<<< HEAD\n", |_| {});
    assert_eq!(
        (
            group.kind,
            names(&group.packages).contains(&"react 19.2.0".into())
        ),
        (Kind::Pnpm, true)
    );
    assert_eq!(said[0], "package-lock.json packages_unreadable 2");
    assert_eq!(said[1..], unused);
}

#[test]
fn says_why_a_lock_file_does_not_count() {
    // The manifest asks for Yarn, but only the others have a file.
    let (_, said) = several(LOCKED, |all| {
        all.locks.truncate(2);
        all.missing = Some(Writer::Known(Kind::Yarn));
    });
    assert_eq!(
        said,
        [
            "package.json packages_lock_missing Yarn",
            "pnpm-lock.yaml packages_lock_beside package-lock.json",
        ]
    );
    // Nothing was used instead if that one cannot be read either.
    let (_, said) = several("{", |all| {
        all.locks.truncate(1);
        all.missing = Some(Writer::Known(Kind::Yarn));
    });
    assert_eq!(said, ["package-lock.json packages_unreadable 1"]);
    // It asks for npm, or npm itself prefers another file.
    let (_, said) = several(LOCKED, |all| {
        all.locks.truncate(1);
        all.unused.push("yarn.lock".into());
    });
    assert_eq!(said, ["yarn.lock packages_lock_beside package-lock.json"]);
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
        // The field that npm knows as well, with one or with several.
        (
            r#"{ "devEngines": { "packageManager": { "name": "yarn", "version": "^4" } } }"#,
            Some(Kind::Yarn),
        ),
        (
            r#"{ "devEngines": { "packageManager": [{ "name": "other" }, { "name": "npm" }] } }"#,
            Some(Kind::Npm),
        ),
        (
            r#"{ "packageManager": "pnpm@11.1.0", "devEngines": { "packageManager": { "name": "npm" } } }"#,
            Some(Kind::Pnpm),
        ),
        (r#"{ "devEngines": ["npm"] }"#, None),
        (
            "\u{feff}{ \"packageManager\": \"npm@11.6.0\" }",
            Some(Kind::Npm),
        ),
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
            .map(|one| (one.name.to_string(), one.only_dev))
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

#[test]
fn a_work_file_with_too_many_lines_ends_early() {
    // Each of them was followed through all folders: 15 seconds.
    let folder = vec!["a"; 1900].join("/");
    let mut work = found(Kind::Go, &folder, &"use ./b\n".repeat(40_000), None);
    work.manifest.path = join(&folder, "go.work");
    let part = join(&folder, "b");
    let module = "module x.y/z\n\ngo 1.26\n\nrequire a.b/c v1.0.0\n";
    let mut reading = reading();
    reading.add(work);
    reading.add(found(Kind::Go, &part, module, None));
    let mut left = Allowance::new(None, &Arc::default());
    let drafts = go::drafts(std::mem::take(&mut reading.go), &mut left);
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].packages.len(), 1);
    // The ones after the first 500 were not looked for.
    assert_eq!(drafts[0].troubles[0].code, "packages_part_missing");
    let (steps, _) = left.spent();
    assert!(steps < 3_000_000, "{steps}");
}

#[test]
fn patterns_and_folders_end_with_the_budget() {
    // Every word of 200 patterns was compared with every folder of 400 parts.
    let pattern = format!("\"{}\"", vec!["**"; 100].join("/"));
    let root = format!("{{ \"workspaces\": [{}] }}", vec![pattern; 200].join(","));
    let mut all = vec![found(Kind::Yarn, "", &root, Some(""))];
    let deep = vec!["a"; 59].join("/");
    all.extend((0..400).map(|at| npm(&format!("p{at}/{deep}"), REACT, None)));
    let mut reading = reading();
    for one in all {
        reading.add(one);
    }
    let (groups, _) = reading.groups();
    let root = groups.iter().find(|group| group.folder.is_empty()).unwrap();
    assert_eq!(trouble(root), ("package.json", "packages_tangled", ""));
}

/// What the program does when the time is over, no matter why.
#[test]
fn a_reading_that_nobody_waits_for_ends_at_once() {
    let stop = Arc::new(AtomicBool::new(true));
    let mut reading = Reading::new(&stop);
    for (kind, manifest, lock) in more::samples() {
        reading.add(found(kind, "", manifest, Some(lock)));
    }
    assert_eq!(reading.for_files.spent().0 % budget::MOST_STEPS, 0);
    let (groups, _) = reading.groups();
    let mut troubles = groups.iter().flat_map(|group| &group.troubles);
    assert!(troubles.all(|one| one.code == "packages_tangled"));
    assert!(groups.iter().all(|group| group.packages.is_empty()));
}
