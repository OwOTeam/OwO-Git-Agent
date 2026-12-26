//! Entries as a directory could give them, good ones and bad ones.

mod answers;
mod commands;
mod entries;

use super::*;

fn input(name: &str) -> Input {
    Input {
        name: name.to_owned(),
        ..Input::default()
    }
}

fn fixed(value: &str) -> Argument {
    Argument {
        input: Input {
            value: Some(value.to_owned()),
            ..Input::default()
        },
        ..Argument::default()
    }
}

fn flag(name: &str, value: Option<&str>) -> Argument {
    Argument {
        named: true,
        input: Input {
            value: value.map(str::to_owned),
            ..input(name)
        },
        ..Argument::default()
    }
}

fn package(kind: &str, name: &str, version: &str) -> Package {
    Package {
        kind: kind.to_owned(),
        name: name.to_owned(),
        version: version.to_owned(),
        transport: "stdio".to_owned(),
        ..Package::default()
    }
}

fn npm() -> Package {
    package("npm", "@example/demo-sql", "2.4.1")
}

fn remote(url: &str) -> Remote {
    Remote {
        transport: "streamable-http".to_owned(),
        url: url.to_owned(),
        ..Remote::default()
    }
}

fn entry(packages: Vec<Package>, remotes: Vec<Remote>) -> Entry {
    Entry {
        name: "io.github.example/demo".to_owned(),
        version: "2.4.1".to_owned(),
        packages,
        remotes,
        ..Entry::default()
    }
}

fn only_way(entry: &Entry) -> Way {
    let mut server = read(entry).unwrap();
    assert_eq!((server.ways.len(), server.refusal), (1, None));
    server.ways.remove(0)
}

fn refused(package: Package) -> Refusal {
    let server = read(&entry(vec![package], Vec::new())).unwrap();
    assert!(server.ways.is_empty(), "{:?}", server.ways);
    server.refusal.unwrap()
}

fn answers(list: &[(&str, &str)]) -> filling::Answers {
    let pairs = list
        .iter()
        .map(|(id, answer)| ((*id).to_owned(), (*answer).to_owned()));
    pairs.collect()
}

fn line_of(package: Package, given: &[(&str, &str)]) -> String {
    match only_way(&entry(vec![package], Vec::new()))
        .fill(&answers(given))
        .unwrap()
        .place
    {
        Place::Line(line) => line,
        Place::Url(url) => panic!("{url}"),
    }
}
