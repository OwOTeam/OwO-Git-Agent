//! What the user fills in, and that no entry can start anything else.

use super::*;
use crate::words::split;

#[test]
fn a_password_never_stands_in_the_command() {
    let mut secret = flag("--password", None);
    secret.input.secret = true;
    let with = |argument: &Argument| Package {
        after: vec![argument.clone()],
        ..npm()
    };
    // Without it, the package may still work.
    let way = only_way(&entry(vec![with(&secret)], Vec::new()));
    assert!(way.settings().is_empty());
    secret.input.required = true;
    assert_eq!(refused(with(&secret)), Refusal::SecretInSight);
    let mut inside = fixed("--key={key}");
    inside.input.required = true;
    inside.input.variables = vec![Input {
        secret: true,
        ..input("key")
    }];
    assert_eq!(refused(with(&inside)), Refusal::SecretInSight);
}

#[test]
fn asks_for_what_is_missing_and_shows_where_it_goes() {
    let mut folder = Argument {
        hint: "folder".to_owned(),
        ..Argument::default()
    };
    folder.input.required = true;
    let mut zone = flag("--zone", Some("{zone}"));
    zone.input.variables = vec![Input {
        default: "eu".to_owned(),
        choices: vec!["eu".to_owned(), "us".to_owned()],
        ..input("zone")
    }];
    let mut start = flag("--start", None);
    start.input.required = true;
    start.input.switch = true;
    let package = Package {
        after: vec![folder, zone, start, flag("--unused", None)],
        variables: vec![Input {
            secret: true,
            required: true,
            default: "example".to_owned(),
            ..input("KEY")
        }],
        ..npm()
    };
    let way = only_way(&entry(vec![package], Vec::new()));
    let Way::Program { line, settings, .. } = &way else {
        panic!()
    };
    assert_eq!(line, "npx -y @example/demo-sql@2.4.1 {folder} --start");
    let names: Vec<_> = settings
        .iter()
        .map(|it| (it.id.as_str(), it.required, it.default.as_str()))
        .collect();
    // An example of a key is not a key.
    assert_eq!(
        names,
        [
            ("variable.KEY", true, ""),
            ("argument.folder", true, ""),
            ("argument.zone", false, "eu")
        ]
    );

    let missing = way.fill(&answers(&[("variable.KEY", " ")]));
    assert_eq!(
        missing,
        Err(Wrong::Missing(vec!["KEY".to_owned(), "folder".to_owned()]))
    );
    let mut given = answers(&[
        ("variable.KEY", "k"),
        ("argument.folder", "/my files"),
        ("argument.zone", "mars"),
    ]);
    assert_eq!(way.fill(&given), Err(Wrong::Invalid("zone".to_owned())));
    given.insert("argument.zone".to_owned(), "us".to_owned());
    let filled = way.fill(&given).unwrap();
    let line = "npx -y @example/demo-sql@2.4.1 \"/my files\" --zone us --start";
    assert_eq!(filled.place, Place::Line(line.to_owned()));
    for bad in ["a\nB=1", "a\u{200b}", "a\0"] {
        given.insert("variable.KEY".to_owned(), bad.to_owned());
        assert_eq!(way.fill(&given), Err(Wrong::Invalid("KEY".to_owned())));
    }
    assert!(way.fill(&answers(&[("variable.PATH", "x")])).is_err());
}

#[test]
fn whatever_an_entry_says_only_three_programs_can_be_started() {
    // Small steps through odd texts instead of real chance: a failure repeats.
    let odd = [
        "", " ", "\"", "'", "\\", "$(id)", "`id`", "&& id", "|", ">x", "%PATH%", "-", "--",
        "\u{202e}", "\n", "{x}", "{", "}", "é", "a b", "x\"y'z", "@", ":", "/", "..", "C:\\x",
    ];
    let mut state = 20_261_226_u64;
    let mut next = |most: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(state >> 33).unwrap() % most
    };
    let mut built = 0;
    for _ in 0..4_000 {
        let kind = ["npm", "pypi", "oci"][next(3)];
        let (name, version) = match next(3) {
            0 => (format!("demo{}", odd[next(odd.len())]), "1.2.3".to_owned()),
            1 => ("demo".to_owned(), format!("1.2.3{}", odd[next(odd.len())])),
            _ => ("demo".to_owned(), "1.2.3".to_owned()),
        };
        let mut package = package(kind, &name, &version);
        for _ in 0..next(4) {
            let word = format!("{}{}", odd[next(odd.len())], odd[next(odd.len())]);
            package.after.push(match next(2) {
                0 => fixed(&word),
                _ => flag(&format!("--{}", odd[next(odd.len())]), Some(&word)),
            });
        }
        if next(8) == 0 {
            package.before.push(fixed(odd[next(odd.len())]));
        }
        for way in read(&entry(vec![package], Vec::new())).unwrap().ways {
            let Ok(filled) = way.fill(&filling::Answers::new()) else {
                continue;
            };
            let Place::Line(line) = filled.place else {
                panic!()
            };
            let words = split(&line).unwrap();
            assert!(
                ["npx", "uvx", "docker"].contains(&words[0].as_str()),
                "{line}"
            );
            let at = match words[0].as_str() {
                "npx" => 2,
                "uvx" => 1,
                _ => 4,
            };
            assert!(
                words[at].starts_with("demo") && !words[at].contains(char::is_whitespace),
                "{line}"
            );
            assert!(!line.chars().any(char::is_control), "{line}");
            built += 1;
        }
    }
    assert!(built > 500, "only {built} commands were built");
}
