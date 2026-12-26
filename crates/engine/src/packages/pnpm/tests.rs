//! Files that are made to fill the memory, or to take for ever. What they lead
//! to is measured by what is kept, and not by how long it took.
#![allow(clippy::unwrap_used)]

use super::*;

const START: &str = "lockfileVersion: '9.0'\n";

fn read(text: String) -> Result<Pnpm, Trouble> {
    let paper = Paper {
        path: "pnpm-lock.yaml".into(),
        bytes: Ok(text.into_bytes()),
    };
    parse(&paper, &mut Room::default(), &Budget::default())
}

#[test]
fn a_long_text_is_cut_and_kept_once() {
    let long = "x".repeat(100_000);
    let entries: String = (0..2000).map(|at| format!("  a@1({at}): {{}}\n")).collect();
    let found = read(format!(
        "{START}packages:\n  a@1:\n    name: {long}\n    version: {long}\n    os: [{long}]\n    \
         resolution: {{directory: {long}}}\nsnapshots:\n{entries}"
    ))
    .unwrap();
    // With a copy for each of them, this would be 800 MB.
    assert_eq!(found.locked.len(), 2000);
    let about = &found.locked[0].about;
    let same = |one: &Locked| Arc::ptr_eq(&one.about, about);
    assert!(found.locked.iter().all(same));
    let texts = [Some(&about.name), about.version.as_ref()].into_iter();
    let texts = texts.flatten().chain(&about.systems.only);
    assert_eq!(texts.filter(|text| text.len() < 400).count(), 3);
}

#[test]
fn a_wish_that_many_parts_share_is_kept_once() {
    let long = "x".repeat(100_000);
    let parts: String = (0..2000)
        .map(|at| {
            format!("  p{at}: {{dependencies: {{a: {{specifier: 'catalog:', version: '1'}}}}}}\n")
        })
        .collect();
    let found = read(format!(
        "{START}catalogs:\n  default:\n    a: {{specifier: {long}}}\nimporters:\n{parts}"
    ))
    .unwrap();
    let wishes = found.importers.iter().flat_map(|part| &part.wishes);
    let wanted: Vec<_> = wishes
        .map(|wish| wish.ask.wanted.as_ref().unwrap())
        .collect();
    assert_eq!((wanted.len(), wanted[0].len() < 400), (2000, true));
    assert!(wanted.iter().all(|one| one.is_shared_with(wanted[0])));
}

#[test]
fn a_shared_wish_is_found_in_one_step() {
    // Searching from the start would compare two billion names. The library
    // that reads a file is left out here, as it would take most of the time.
    let map = |entries: Vec<(Text, Yaml)>| Yaml::Map(entries);
    let all = |about: &dyn Fn(usize) -> Yaml| {
        map((0..60_000)
            .map(|at| (format!("p{at}").as_str().into(), about(at)))
            .collect())
    };
    let shared = all(&|at| {
        map(vec![(
            "specifier".into(),
            Yaml::Text(format!("^{at}").as_str().into()),
        )])
    });
    let wishes = all(&|_| {
        map(vec![
            ("specifier".into(), Yaml::Text("catalog:".into())),
            ("version".into(), Yaml::Text("1".into())),
        ])
    });
    let part = map(vec![("dependencies".into(), wishes)]);
    let document = map(vec![
        ("catalogs".into(), map(vec![("default".into(), shared)])),
        ("importers".into(), map(vec![(".".into(), part)])),
    ]);
    let budget = Budget::default();
    let mut reader = Reader {
        with_slash: false,
        budget: &budget,
        found: Pnpm::default(),
    };
    reader.project(&document);
    let last = reader.found.importers[0].wishes.last().unwrap();
    assert_eq!(last.ask.wanted.as_deref(), Some("^59999"));
    assert!(budget.spent() < 2_000_000, "{}", budget.spent());
}

#[test]
fn only_one_document_may_be_before_the_one_of_the_project() {
    let settings = format!(
        "---\n{START}importers:\n  .:\n    configDependencies:\n      \
         b: {{specifier: '1', version: '1'}}\nsnapshots:\n  b@1: {{}}\n"
    );
    let entries: String = (0..20_000).map(|at| format!("  a@{at}: {{}}\n")).collect();
    let project = format!("---\n{START}snapshots:\n{entries}");
    let found = read(format!("{settings}{project}")).unwrap();
    assert_eq!(found.locked.len(), 20_001);
    // Each of them would go through all entries again.
    let many = read(format!("{}{project}", settings.repeat(1000)));
    assert_eq!(many.err().unwrap().code, "packages_unreadable");
}
