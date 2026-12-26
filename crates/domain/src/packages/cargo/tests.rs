#![allow(clippy::unwrap_used)]

use super::*;

fn list(locked: &[Locked], manifests: &[Manifest], complete: bool) -> List {
    super::list(locked, manifests, complete, &Budget::default())
}

const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";

fn other(name: &str, version: &str, needs: &[&str]) -> Locked {
    Locked {
        name: name.into(),
        version: version.into(),
        source: Some(REGISTRY.into()),
        needs: needs.iter().map(|need| need_of(need)).collect(),
    }
}

fn need_of(text: &str) -> Need {
    Need::parse(text, &Budget::default())
}

fn part(name: &str, needs: &[&str]) -> Locked {
    Locked {
        source: None,
        ..other(name, "0.1.0", needs)
    }
}

fn ask(key: &str, wanted: &str) -> Ask {
    Ask {
        key: key.into(),
        wanted: Some(wanted.into()),
        ..Ask::default()
    }
}

fn dev(key: &str, wanted: &str) -> Ask {
    Ask {
        dev: true,
        ..ask(key, wanted)
    }
}

fn manifest(package: &str, asks: Vec<Ask>) -> Manifest {
    Manifest {
        package: Some(package.into()),
        asks,
    }
}

/// Name, version, whether it is asked for, and whether it is only for
/// development.
fn told(list: List) -> Vec<(String, String, bool, Option<bool>)> {
    let packages = list.sorted(&Budget::default()).into_iter();
    packages
        .map(|one| {
            let version = one.version.unwrap_or_default();
            (
                one.name.to_string(),
                version.to_string(),
                one.direct,
                one.only_dev,
            )
        })
        .collect()
}

fn line(
    name: &str,
    version: &str,
    direct: bool,
    only_dev: Option<bool>,
) -> (String, String, bool, Option<bool>) {
    (name.to_owned(), version.to_owned(), direct, only_dev)
}

#[test]
fn takes_apart_what_an_entry_needs() {
    let need = need_of(&format!("syn 2.0.1 ({REGISTRY})"));
    assert_eq!(need.name, "syn");
    assert_eq!(need.version.as_deref(), Some("2.0.1"));
    assert_eq!(need.source.as_deref(), Some(REGISTRY));
    assert_eq!(need_of("syn").version, None);
}

#[test]
fn follows_from_the_manifests_what_is_only_for_development() {
    let locked = [
        part("shop", &["serde", "tempfile", "till"]),
        // The lock file does not say that `insta` is for development here.
        part("till", &["insta", "itoa"]),
        other("serde", "1.0.230", &["serde_core"]),
        other("serde_core", "1.0.230", &[]),
        other("tempfile", "3.27.0", &["fastrand", "serde_core"]),
        other("fastrand", "2.3.0", &[]),
        other("insta", "1.43.0", &["console"]),
        other("console", "0.15.11", &["itoa"]),
        other("itoa", "1.0.15", &[]),
        other("forgotten", "0.1.0", &[]),
    ];
    let till = Ask {
        own: true,
        ..ask("till", "0.1.0")
    };
    let manifests = [
        manifest("shop", vec![ask("serde", "1"), dev("tempfile", "3"), till]),
        manifest("till", vec![ask("itoa", "1"), dev("insta", "1")]),
    ];
    let list = list(&locked, &manifests, true);
    assert_eq!(list.own, 2);
    assert_eq!(
        told(list),
        [
            line("insta", "1.43.0", true, Some(true)),
            line("itoa", "1.0.15", true, Some(false)),
            line("serde", "1.0.230", true, Some(false)),
            line("tempfile", "3.27.0", true, Some(true)),
            line("console", "0.15.11", false, Some(true)),
            line("fastrand", "2.3.0", false, Some(true)),
            line("forgotten", "0.1.0", false, None),
            line("serde_core", "1.0.230", false, Some(false)),
        ]
    );
}

#[test]
fn does_not_guess_when_a_manifest_is_missing() {
    let locked = [
        part("shop", &["serde", "tempfile"]),
        part("till", &["itoa"]),
        other("serde", "1.0.230", &[]),
        other("tempfile", "3.27.0", &[]),
        other("itoa", "1.0.15", &[]),
    ];
    let manifests = [manifest(
        "shop",
        vec![ask("serde", "1"), dev("tempfile", "3")],
    )];
    let expected = [
        line("serde", "1.0.230", true, Some(false)),
        line("tempfile", "3.27.0", true, None),
        line("itoa", "1.0.15", false, None),
    ];
    assert_eq!(told(list(&locked, &manifests, false)), expected);
    // Nobody noticed that one is missing, but `till` is in the lock file.
    assert_eq!(told(list(&locked, &manifests, true)), expected);
}

#[test]
fn follows_code_from_another_folder_that_has_no_manifest_here() {
    let locked = [
        part("shop", &["beside"]),
        part("beside", &["itoa"]),
        other("itoa", "1.0.15", &[]),
    ];
    let beside = Ask {
        key: "beside".into(),
        own: true,
        ..Ask::default()
    };
    let list = list(&locked, &[manifest("shop", vec![beside])], true);
    assert_eq!(told(list), [line("itoa", "1.0.15", false, Some(false))]);
}

#[test]
fn tells_several_versions_of_one_package_apart() {
    let locked = [
        part("shop", &["rand 0.8.5", "rand 0.9.2", "syn"]),
        other("rand", "0.8.5", &["syn 1.0.109"]),
        other("rand", "0.9.2", &["syn 2.0.1"]),
        other("syn", "1.0.109", &[]),
        other("syn", "2.0.1", &[]),
    ];
    let old = Ask {
        package: Some("rand".into()),
        ..dev("old_rand", "0.8")
    };
    let packages = list(
        &locked,
        &[manifest("shop", vec![ask("rand", "0.9"), old])],
        true,
    )
    .sorted(&Budget::default());
    let names = packages.iter().map(|one| {
        let version = one.version.as_deref().unwrap_or_default();
        (one.name.as_str(), version, one.only_dev, one.aliases.len())
    });
    assert_eq!(
        names.collect::<Vec<_>>(),
        [
            ("rand", "0.8.5", Some(true), 1),
            ("rand", "0.9.2", Some(false), 0),
            ("syn", "1.0.109", Some(true), 0),
            ("syn", "2.0.1", Some(false), 0),
        ]
    );
    assert_eq!(packages[0].aliases, ["old_rand"]);
    assert_eq!(packages[0].asked, ["0.8"]);
}

#[test]
fn takes_from_the_workspace_what_a_part_leaves_open() {
    let mut asks = vec![
        Ask {
            key: "json".into(),
            dev: true,
            inherits: true,
            ..Ask::default()
        },
        ask("itoa", "1"),
    ];
    let shared = [
        Ask {
            package: Some("serde_json".into()),
            ..ask("json", "1.0.157")
        },
        ask("itoa", "7"),
    ];
    let budget = Budget::default();
    inherit(&mut asks, &by_key(&shared, &budget), &budget);
    assert_eq!(
        (asks[0].name(), asks[0].wanted.as_deref()),
        ("serde_json", Some("1.0.157"))
    );
    // What the part says itself stays.
    assert!(asks[0].dev);
    assert_eq!(asks[1].wanted.as_deref(), Some("1"));
}

#[test]
fn says_what_the_lock_file_does_not_have_yet() {
    let locked = [part("shop", &[]), other("itoa", "1.0.15", &[])];
    let own = Ask {
        own: true,
        ..ask("till", "0.1")
    };
    let list = list(
        &locked,
        &[manifest("shop", vec![ask("serde", "1"), own])],
        true,
    );
    assert_eq!(
        told(list),
        [
            line("serde", "", true, Some(false)),
            line("itoa", "1.0.15", false, None),
        ]
    );
}

#[test]
fn packages_that_need_each_other_come_to_an_end() {
    let locked = [
        part("shop", &["a"]),
        other("a", "1.0.0", &["b"]),
        other("b", "1.0.0", &["a", "b", "missing"]),
    ];
    let list = list(&locked, &[manifest("shop", vec![ask("a", "1")])], true);
    assert_eq!(list.sorted(&Budget::default()).len(), 2);
}

#[test]
fn a_file_made_to_be_slow_is_not() {
    // One name with thousands of versions that all need each other.
    let needs = vec!["a"; 20];
    let mut locked: Vec<Locked> = (0..20_000)
        .map(|at| other("a", &format!("1.0.{at}"), &needs))
        .collect();
    locked.push(part("shop", &vec!["a"; 2_000]));
    let asks = (0..2_000).map(|_| ask("a", "1")).collect();
    let list = list(&locked, &[manifest("shop", asks)], true);
    assert_eq!(list.sorted(&Budget::default()).len(), 20_000);
}

#[test]
fn many_manifests_with_one_name_take_few_steps() {
    // Going through all needs for every manifest would be 50 million steps.
    let names: Vec<String> = (0..100_000).map(|at| format!("p{at}")).collect();
    let needs: Vec<&str> = names.iter().map(String::as_str).collect();
    let locked = [part("shop", &needs), other("p7", "1.0.0", &[])];
    let manifests: Vec<Manifest> = (0..500)
        .map(|_| manifest("shop", vec![ask("p7", "1")]))
        .collect();
    let budget = Budget::default();
    let packages = super::list(&locked, &manifests, true, &budget).sorted(&budget);
    assert_eq!((packages.len(), packages[0].direct), (1, true));
    assert!(budget.spent() < 1_000_000, "{}", budget.spent());
    // A requirement with thousands of conditions says nothing.
    let version = Version::parse("1.0.0").unwrap();
    let long = vec![">=0"; 5000].join(",");
    let answers = (fits(">=0, <2", &version), fits(&long, &version));
    assert_eq!(answers, (Some(true), None));
}

#[test]
fn a_reading_that_takes_too_long_ends_and_says_so() {
    // Every wish is compared with twenty versions of the same package.
    let locked: Vec<Locked> = (0..20)
        .map(|at| other("a", &format!("1.0.{at}"), &[]))
        .chain([part("shop", &["a"; 20])])
        .collect();
    let asks = (0..20_000).map(|_| ask("a", ">=1.0.0, <1.0.20"));
    let manifests = [manifest("shop", asks.collect())];
    let budget = Budget::new(1_000_000, || false);
    let list = super::list(&locked, &manifests, true, &budget);
    assert!(budget.is_over());
    // Nothing is said that could be wrong because the rest is missing.
    assert!(list.is_empty());
}

#[test]
fn knows_where_the_code_comes_from() {
    assert_eq!(origin(REGISTRY), Some(Origin::Registry));
    assert_eq!(
        origin("sparse+https://example.com/"),
        Some(Origin::Registry)
    );
    assert_eq!(
        origin("git+https://me:secret@example.com/x#1f"),
        Some(Origin::Git)
    );
    assert_eq!(origin("elsewhere"), None);
}

#[test]
fn a_version_that_does_not_fit_is_only_likely() {
    let locked = [
        part("shop", &["a", "b"]),
        other("a", "1.4.0", &[]),
        other("b", "1.4.0", &[]),
    ];
    let manifests = [manifest("shop", vec![ask("a", "1.2"), ask("b", "2")])];
    let packages = list(&locked, &manifests, true).sorted(&Budget::default());
    let probable: Vec<bool> = packages.iter().map(|one| one.probable).collect();
    assert_eq!(probable, [false, true]);
}
