#![allow(clippy::unwrap_used)]

use super::*;

/// Real files take a moment. Without the limits that these tests are about, it
/// would be minutes or hours, so this also holds on a busy computer.
pub(super) fn quickly<T>(work: impl FnOnce() -> T) -> T {
    let start = std::time::Instant::now();
    let result = work();
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
    result
}

fn package(name: &str, version: &str) -> Package {
    Package::named(name, Some(version))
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
    view.shorten(7);
    let left: Vec<_> = view
        .groups
        .iter()
        .map(|one| (one.packages.len(), one.left_out))
        .collect();
    assert_eq!(left, [(5, 0), (2, 2), (0, 3)]);
    assert_eq!((view.groups[2].direct, view.groups[2].brought), (1, 2));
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
fn very_long_names_are_cut() {
    let mut list = List::default();
    list.add(package(&"名".repeat(5000), &"9".repeat(5000)));
    let packages = list.sorted();
    assert_eq!(packages[0].name.chars().count(), LONGEST + 1);
    assert!(
        packages[0]
            .version
            .as_deref()
            .is_some_and(|text| text.ends_with('…'))
    );
}

#[test]
fn a_long_text_is_cut_before_it_is_copied() {
    let long = "名".repeat(5000);
    assert_eq!(cut(&long).chars().count(), LONGEST + 1);
    let short = "名".repeat(LONGEST);
    assert_eq!(cut(&short), short);
    // `List` still says that something is missing.
    let mut list = List::default();
    list.add(package(cut(&long), "1"));
    assert_eq!(list.sorted()[0].name, format!("{short}…"));
    // A copy takes no more memory than a pointer.
    let one = package_json::ask("a", &long, false);
    let copy = one.wanted.clone();
    assert!(Arc::ptr_eq(&one.wanted.unwrap(), &copy.unwrap()));
}
