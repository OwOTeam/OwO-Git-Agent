#![allow(clippy::unwrap_used)]

use super::*;

fn package(name: &str, version: &str) -> Package {
    Package::named(&name.into(), Some(&version.into()))
}

fn group(packages: usize) -> Group {
    Group {
        kind: Kind::Npm,
        folder: String::new(),
        files: Vec::new(),
        direct: 1,
        brought: packages - 1,
        own: 0,
        packages: (0..packages)
            .map(|at| package("a", &at.to_string()))
            .collect(),
        left_out: 0,
        troubles: Vec::new(),
    }
}

#[test]
fn a_very_long_list_ends_somewhere_and_says_so() {
    let mut view = Overview {
        groups: vec![group(5), group(4), group(3)],
        ..Overview::default()
    };
    let left = |view: &Overview| -> Vec<(usize, usize)> {
        let groups = view.groups.iter();
        groups
            .map(|one| (one.packages.len(), one.left_out))
            .collect()
    };
    let mut other = view.clone();
    view.shorten(7, 1000);
    assert_eq!(left(&view), [(5, 0), (2, 2), (0, 3)]);
    assert_eq!((view.groups[2].direct, view.groups[2].brought), (1, 2));
    // A text that all of them share is still written down for each one.
    let long = Text::cut(&"x".repeat(100));
    let packages = other.groups.iter_mut().flat_map(|one| &mut one.packages);
    packages.for_each(|one| one.asked = vec![long.clone(); 2]);
    other.shorten(7, 1000);
    assert_eq!(left(&other), [(4, 1), (0, 4), (0, 3)]);
}

#[test]
fn unknown_stays_unknown_when_places_are_joined() {
    let yes_no = [(Some(true), Some(false)), (Some(false), None)];
    assert!(yes_no.iter().all(|(a, b)| both(*a, *b) == Some(false)));
    assert_eq!(both(Some(true), None), None);
    // One place that runs a program is enough.
    assert_eq!(either(Some(true), None), Some(true));
    assert_eq!(either(Some(false), Some(false)), Some(false));
    assert_eq!(either(Some(false), None), None);
}

#[test]
fn thousands_of_packages_share_what_is_the_same() {
    // With a copy for each of them, one megabyte became four hundred.
    let names = (0..10).map(|at| format!("target_os = \"{at}{}\"", "x".repeat(30)));
    let condition = format!("cfg(any({}))", names.collect::<Vec<_>>().join(", "));
    let systems = Arc::new(Systems::of_cargo(&condition));
    let mut list = List::default();
    for at in 0..1000 {
        let ask = Ask {
            key: format!("p{at}").as_str().into(),
            systems: Arc::clone(&systems),
            ..Ask::default()
        };
        list.add_unlocked(&ask);
    }
    let packages = list.sorted(&Budget::default());
    assert_eq!((packages.len(), systems.only.len()), (1000, 10));
    let mut all = packages.iter();
    assert!(all.all(|one| Arc::ptr_eq(&one.systems, &systems)));
}

#[test]
fn whoever_is_certain_of_an_entry_decides() {
    let probable = |direct, probable| Package {
        direct,
        probable,
        ..package("a", "1")
    };
    let mut list = List::default();
    list.add(probable(true, true));
    list.add(probable(true, false));
    list.add(probable(false, false));
    let packages = list.sorted(&Budget::default());
    assert_eq!((packages.len(), packages[0].probable), (1, false));
}

#[test]
fn too_many_groups_are_left_out_and_counted() {
    let in_folder = |folder: &str| Group {
        folder: folder.to_owned(),
        ..group(1)
    };
    let mut view = Overview {
        groups: ["", "a", "a/b/c", "b", "b/c"].map(in_folder).into(),
        ..Overview::default()
    };
    view.keep_groups(4);
    let folders: Vec<&str> = view.groups.iter().map(|one| one.folder.as_str()).collect();
    assert_eq!((folders, view.left_out), (vec!["", "a", "b", "b/c"], 1));
}
