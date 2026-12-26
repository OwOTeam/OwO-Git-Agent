#![allow(clippy::unwrap_used)]

use super::super::package_json::ask;
use super::*;

fn list(locked: &[Locked], manifests: &[Manifest]) -> List {
    super::list(locked, manifests, &Rules::default(), &Budget::default())
}

fn locked(wishes: &[&str], version: &str, needs: &[(&str, &str)]) -> Locked {
    let needs = needs.iter();
    Locked {
        wishes: wishes.iter().map(|wish| Text::from(*wish)).collect(),
        name: real_name(wishes[0]).into(),
        version: Some(version.into()),
        origin: Some(Origin::Registry),
        needs: needs
            .map(|(name, wanted)| (Text::from(*name), Text::from(*wanted)))
            .collect(),
        ..Locked::default()
    }
}

fn part(wishes: &[&str], folder: &str) -> Locked {
    Locked {
        own: true,
        folder: Some(folder.into()),
        ..locked(wishes, "0.0.0-use.local", &[])
    }
}

fn manifest(folder: &str, name: &str, asks: Vec<Ask>) -> Manifest {
    Manifest {
        folder: folder.to_owned(),
        name: Some(name.into()),
        asks,
    }
}

fn one<'a>(packages: &'a [Package], name: &str, version: &str) -> &'a Package {
    let mut found = packages.iter().filter(|package| {
        package.name == name && package.version.as_deref().unwrap_or_default() == version
    });
    let first = found.next().unwrap();
    assert_eq!(found.next(), None, "{name} {version} is there twice");
    first
}

#[test]
fn knows_the_real_name() {
    for (wish, name) in [
        ("lodash@^4", "lodash"),
        ("@a/b@npm:^4", "@a/b"),
        ("old@npm:lodash@^3", "lodash"),
        ("old@npm:@a/b@^3", "@a/b"),
        ("lodash@npm:latest", "lodash"),
    ] {
        assert_eq!(real_name(wish), name, "{wish}");
    }
}

#[test]
fn follows_the_wishes_from_the_manifests() {
    let entries = [
        locked(&["a@^1"], "1.0.0", &[("ms", "^2.1.0")]),
        locked(&["b@^1"], "1.0.0", &[("ms", "2.0.0")]),
        locked(&["ms@2.0.0"], "2.0.0", &[]),
        locked(&["ms@^2.1.0", "ms@^2.1.1"], "2.1.3", &[]),
    ];
    let shop = manifest(
        "",
        "shop",
        vec![ask("a", "^1", false), ask("till", "*", false)],
    );
    let till = manifest("till", "till", vec![ask("b", "^1", true)]);
    let list = list(&entries, &[shop, till]);
    assert_eq!(list.own, 1);
    let packages = list.sorted(&Budget::default());
    assert_eq!(packages.len(), 4);
    assert_eq!(one(&packages, "ms", "2.1.3").only_dev, Some(false));
    assert_eq!(one(&packages, "ms", "2.0.0").only_dev, Some(true));
    assert!(!one(&packages, "ms", "2.0.0").direct);
}

#[test]
fn does_not_guess_what_is_for_development() {
    let entries = [
        locked(&["a@^1"], "1.0.0", &[]),
        // Nobody asks for it, so there must be another manifest.
        locked(&["b@^1"], "1.0.0", &[]),
    ];
    let shop = manifest("", "shop", vec![ask("a", "^1", true)]);
    let packages = list(&entries, &[shop]).sorted(&Budget::default());
    assert!(packages.iter().all(|one| one.only_dev.is_none()));
    // Since Yarn 2, the lock file names the parts itself.
    let entries = [
        locked(&["a@npm:^1"], "1.0.0", &[]),
        part(&["shop@workspace:."], ""),
        part(&["till@workspace:till"], "till"),
    ];
    let shop = || manifest("", "shop", vec![ask("a", "^1", true)]);
    let all = list(&entries, &[shop(), manifest("till", "till", Vec::new())]);
    assert_eq!(all.own, 1);
    assert_eq!(all.sorted(&Budget::default())[0].only_dev, Some(true));
    assert_eq!(
        list(&entries, &[shop()]).sorted(&Budget::default())[0].only_dev,
        None
    );
}

#[test]
fn a_package_with_a_small_change_is_one_package() {
    let patch = "typescript@patch:typescript@npm%3A^5#optional!builtin<compat/typescript>";
    let entries = [
        locked(&["typescript@npm:^5"], "5.9.3", &[]),
        locked(&[patch], "5.9.3", &[]),
    ];
    let shop = manifest("", "shop", vec![ask("typescript", "^5", true)]);
    let packages = list(&entries, &[shop]).sorted(&Budget::default());
    let typescript = one(&packages, "typescript", "5.9.3");
    assert_eq!((typescript.direct, typescript.only_dev), (true, Some(true)));
}

#[test]
fn finds_an_entry_by_the_same_words() {
    let bound = "file@file:./a.tgz::hash=1f&locator=shop%40workspace%3A.";
    let entries = [
        locked(&["a@github:x/a"], "1.0.0", &[]),
        locked(&["old@npm:c@^1"], "1.0.0", &[]),
        locked(&[bound], "1.0.0", &[]),
    ];
    let asks = vec![
        ask("a", "github:x/a", false),
        ask("old", "npm:c@^1", false),
        ask("file", "file:./a.tgz", false),
    ];
    let packages = list(&entries, &[manifest("", "shop", asks)]).sorted(&Budget::default());
    assert!(packages.iter().all(|one| one.direct && !one.probable));
    assert_eq!(one(&packages, "c", "1.0.0").aliases, ["old"]);
}

#[test]
fn says_when_an_entry_is_only_likely() {
    // The lock file is older than the wish.
    let entries = [
        locked(&["b@npm:^1"], "1.9.0", &[]),
        locked(&["b@npm:^2"], "2.10.0", &[]),
        locked(&["b@npm:~2.9"], "2.9.0", &[]),
    ];
    let asks = vec![ask("b", "^3", false), ask("new", "^1", false)];
    let packages = list(&entries, &[manifest("", "shop", asks)]).sorted(&Budget::default());
    // It is there once and not twice, and nobody counts another one.
    assert_eq!(packages.len(), 4);
    let b = one(&packages, "b", "2.10.0");
    assert_eq!((b.direct, b.probable, b.only_dev), (true, true, None));
    assert_eq!(b.asked, ["^3"]);
    assert!(!one(&packages, "b", "1.9.0").direct);
    // One that fits is more likely than a newer one, wherever it is used.
    let asks = vec![ask("b", ">=2.5 <2.10", false)];
    let fitting = list(&entries, &[manifest("", "shop", asks)]).sorted(&Budget::default());
    assert!(one(&fitting, "b", "2.9.0").probable);
    // Nothing has this name, so it is not in the lock file yet.
    let new = one(&packages, "new", "");
    assert_eq!((new.direct, new.probable), (true, false));
}

#[test]
fn follows_what_the_project_sets_for_all_its_parts() {
    let entries = [
        locked(
            &["a@npm:^1"],
            "1.0.0",
            &[("react", "npm:^18"), ("ms", "npm:^2")],
        ),
        locked(&["react@npm:19.2.0"], "19.2.0", &[]),
        locked(&["ms@npm:2.0.0"], "2.0.0", &[]),
        locked(&["ms@npm:^2.1"], "2.1.3", &[]),
    ];
    let rules = Rules::new(
        vec![
            Resolution::parse("react", "19.2.0").unwrap(),
            // Only for one of them.
            Resolution::parse("a/ms", "npm:2.0.0").unwrap(),
        ],
        [("tools", "ms", "^2.1")],
    );
    let asks = vec![
        ask("a", "^1", false),
        ask("react", "^19", false),
        ask("ms", "catalog:tools", true),
    ];
    let budget = Budget::default();
    let packages = super::list(&entries, &[manifest("", "shop", asks)], &rules, &budget);
    let packages = packages.sorted(&Budget::default());
    assert_eq!(packages.len(), 4);
    assert!(packages.iter().all(|one| !one.probable));
    let react = one(&packages, "react", "19.2.0");
    assert_eq!((react.direct, react.only_dev), (true, Some(false)));
    let ms = one(&packages, "ms", "2.0.0");
    assert_eq!((ms.direct, ms.only_dev), (false, Some(false)));
    let ms = one(&packages, "ms", "2.1.3");
    assert_eq!((ms.direct, ms.only_dev), (true, Some(true)));
}

#[test]
fn what_others_have_to_bring_is_no_use_of_its_own() {
    let entries = [
        locked(&["react@^19"], "19.2.0", &[("ms", "^2")]),
        locked(&["ms@^2"], "2.1.3", &[]),
        locked(&["vue@^2"], "2.7.0", &[]),
        locked(&["vue@^3"], "3.5.0", &[]),
    ];
    let peer = |name: &str, wanted: &str| Ask {
        peer: true,
        ..ask(name, wanted, false)
    };
    let till = vec![
        peer("react", ">=18"),
        peer("vue", ">=2"),
        peer("svelte", "^5"),
        ask("vue", "^2", true),
    ];
    let shop = vec![ask("react", "^19", true), ask("vue", "^3", true)];
    let manifests = [manifest("till", "till", till), manifest("", "shop", shop)];
    let packages = list(&entries, &manifests).sorted(&Budget::default());
    assert_eq!(packages.len(), 5);
    // The shop is the only one that could bring it.
    let react = one(&packages, "react", "19.2.0");
    assert_eq!((react.direct, react.only_dev), (true, Some(true)));
    assert_eq!(react.asked, ["^19", ">=18"]);
    assert_eq!(one(&packages, "ms", "2.1.3").only_dev, Some(true));
    // It could get either of them.
    assert_eq!(one(&packages, "vue", "2.7.0").asked, ["^2"]);
    assert_eq!(one(&packages, "vue", "3.5.0").asked, ["^3"]);
    // Nobody here brings it.
    let svelte = one(&packages, "svelte", "");
    assert_eq!((svelte.direct, svelte.only_dev), (true, None));
    assert_eq!(svelte.asked, ["^5"]);
}

#[test]
fn an_entry_that_is_only_an_address_shows_no_password() {
    let wish = "https://me:secret@a.b/c.tgz";
    assert_eq!(real_name(wish), wish);
    let entry = locked(&[wish], "1.0.0", &[]);
    assert_eq!(entry.name, "https://a.b/c.tgz");
}
