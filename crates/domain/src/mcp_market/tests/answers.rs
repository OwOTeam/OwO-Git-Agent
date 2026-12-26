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
    // The default is sent, so it is shown as well.
    let line = |given: &[(&str, &str)]| way.shown(&answers(given)).unwrap().place;
    let whole = "npx -y @example/demo-sql@2.4.1 {folder} --zone eu --start";
    assert_eq!(line(&[]), whole);
    let without = "npx -y @example/demo-sql@2.4.1 {folder} --start";
    assert_eq!(line(&[("argument.zone", "")]), without);
    let names: Vec<_> = way
        .settings()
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
fn nothing_is_kept_that_was_not_shown() {
    let asked = |name: &str, default: &str| Input {
        default: default.to_owned(),
        ..input(name)
    };
    let fixes = |name: &str, value: &str| Input {
        value: Some(value.to_owned()),
        ..input(name)
    };
    let key = Input {
        secret: true,
        required: true,
        ..input("KEY")
    };
    let mut level = flag("--level", Some("{level}"));
    level.input.variables = vec![asked("level", "2")];
    let mut image = package("oci", "example/box:1.2", "");
    image.after = vec![level];
    image.variables = vec![
        key.clone(),
        asked("ZONE", "eu"),
        input("NOTE"),
        fixes("MODE", "on"),
    ];
    let mut service = remote("https://{region}.example.com/mcp");
    service.variables = vec![asked("region", "eu")];
    service.headers = vec![
        Input {
            value: Some("Bearer {token}".to_owned()),
            ..Input {
                name: "Authorization".to_owned(),
                ..key
            }
        },
        asked("X-Zone", "eu"),
        input("X-Note"),
        fixes("X-Source", "directory"),
    ];
    let program = only_way(&entry(vec![image], Vec::new()));
    let online = only_way(&entry(Vec::new(), vec![service]));
    let shown = program.shown(&answers(&[])).unwrap();
    let line = "docker run -i --rm -e KEY -e ZONE -e MODE example/box:1.2 --level 2";
    assert_eq!(shown.place, line);
    assert_eq!(shown.with, ["KEY={KEY}", "ZONE=eu", "MODE=on"]);

    for (way, ids) in [
        (
            &program,
            [
                "variable.KEY",
                "variable.ZONE",
                "variable.NOTE",
                "argument.level",
            ],
        ),
        (
            &online,
            [
                "header.Authorization",
                "header.X-Zone",
                "header.X-Note",
                "address.region",
            ],
        ),
    ] {
        // Nothing, an empty answer, and something typed, in every mixture.
        for mixture in 0..81_u32 {
            let mut given = answers(&[(ids[0], "hush")]);
            for (at, id) in ids.iter().enumerate() {
                match mixture / 3_u32.pow(u32::try_from(at).unwrap()) % 3 {
                    0 => {}
                    1 => drop(given.insert((*id).to_owned(), String::new())),
                    _ => drop(given.insert((*id).to_owned(), "typed".to_owned())),
                }
            }
            let shown = way.shown(&given).unwrap();
            // What was typed can be a key, whatever the entry calls it.
            let with = shown.with.join("\n");
            assert!(!with.contains("hush") && !with.contains("typed"), "{with}");
            let Ok(filled) = way.fill(&given) else {
                assert!(format!("{shown:?}").contains('{'), "{shown:?}");
                continue;
            };
            assert_eq!(
                (&filled.shown, filled.place.text()),
                (&shown, shown.place.as_str())
            );
            let kept = match way.is_program() {
                true => crate::words::variables(&filled.secret).unwrap(),
                false => unpack(&filled.secret, &filled.headers),
            };
            assert_eq!(Shown::of(&filled.place, &kept, &filled.clear), shown);
        }
    }
}

#[test]
fn reads_a_long_text_of_braces_in_no_time() {
    let started = std::time::Instant::now();
    for text in ["{", "}", "{a", "{{a}", "{a}"] {
        let long = text.repeat(5_000_000 / text.len());
        let mut form = form::Form::default();
        let input = Input {
            value: Some(long.clone()),
            ..Input::default()
        };
        form.text("argument", &input, "");
        // An entry like this is refused, and not cut to something else.
        let mut odd = npm();
        odd.after = vec![fixed(&long)];
        assert_eq!(refused(odd), Refusal::Arguments);
        let mut odd = npm();
        odd.variables = vec![Input {
            value: Some(long.clone()),
            ..self::input("KEY")
        }];
        assert_eq!(refused(odd), Refusal::Arguments);
        let far = read(&entry(Vec::new(), vec![remote(&long)])).unwrap();
        assert_eq!(far.refusal, Some(Refusal::BadAddress));
    }
    // With a time that grows with the square, this takes many minutes. A busy
    // computer has needed 27 seconds.
    assert!(started.elapsed().as_secs() < 90, "{:?}", started.elapsed());

    let mut form = form::Form::default();
    let mixed = Input {
        value: Some("a{b}{c d}{{e}}{".to_owned()),
        ..Input::default()
    };
    let text = form.text("argument", &mixed, "");
    let pieces: Vec<String> = text
        .into_iter()
        .map(|piece| match piece {
            Piece::Fixed(text) => text,
            Piece::Asked(id) => format!("<{id}>"),
        })
        .collect();
    assert_eq!(
        pieces,
        ["a", "<argument.b>", "{c d}{", "<argument.e>", "}{"]
    );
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

#[test]
fn finds_the_old_answers_again_for_a_newer_version() {
    let key = |value: Option<&str>| Input {
        secret: true,
        required: true,
        value: value.map(str::to_owned),
        ..input("KEY")
    };
    let zone = Input {
        choices: vec!["eu".to_owned(), "us".to_owned()],
        ..input("ZONE")
    };
    let mut package = npm();
    package.variables = vec![key(Some("id-{key}")), zone, input("FRESH")];
    let way = only_way(&entry(vec![package], Vec::new()));
    let kept = [("KEY", "id-7"), ("ZONE", "mars"), ("GONE", "x")]
        .map(|(name, value)| (name.to_owned(), value.to_owned()));
    // A zone that is no longer offered is asked again.
    let found = way.recover(&kept);
    assert_eq!(found, answers(&[("variable.KEY", "7")]));
    assert_eq!(way.fill(&found).unwrap().secret, "KEY=id-7");

    let mut place = Argument {
        hint: "folder".to_owned(),
        ..Argument::default()
    };
    place.input.required = true;
    let package = Package {
        after: vec![place, flag("--zone", Some("{zone}"))],
        ..npm()
    };
    let way = only_way(&entry(vec![package], Vec::new()));
    let line = |given: &[(&str, &str)]| way.shown(&answers(given)).unwrap().place;
    assert_eq!(line(&[]), "npx -y @example/demo-sql@2.4.1 {folder}");
    let both = [("argument.folder", "/a b"), ("argument.zone", "eu")];
    assert_eq!(
        line(&both),
        "npx -y @example/demo-sql@2.4.1 \"/a b\" --zone eu"
    );
}

#[test]
fn a_single_answer_can_be_changed_later() {
    let mut package = npm();
    package.variables = vec![input("A"), input("B")];
    let way = only_way(&entry(vec![package], Vec::new()));
    let kept = way.fill(&answers(&[("variable.A", "1")])).unwrap();
    let change =
        |given: &[(&str, &str)]| change_variables("A=1\nB=2", &kept.fields, &answers(given));
    assert_eq!(change(&[("B", " 3 ")]).unwrap(), "A=1\nB=3");
    assert_eq!(change(&[("A", "")]).unwrap(), "B=2");
    assert!(change(&[("PATH", "x")]).is_err());
    assert!(change(&[("A", "1\nPATH=x")]).is_err());

    let mut service = remote("https://mcp.example.com/mcp");
    service.headers = ["Authorization", "X-Region"].map(input).to_vec();
    let way = only_way(&entry(Vec::new(), vec![service]));
    let kept = way
        .fill(&answers(&[("header.Authorization", "old")]))
        .unwrap();
    assert_eq!((kept.secret.as_str(), kept.headers.len()), ("old", 0));
    let given = answers(&[("Authorization", "new"), ("X-Region", "eu")]);
    let (secret, names) = change_headers("old", &[], &kept.fields, &given).unwrap();
    assert_eq!(secret, "Authorization: Bearer new\nX-Region: eu");
    let less = answers(&[("X-Region", "")]);
    let (secret, names) = change_headers(&secret, &names, &kept.fields, &less).unwrap();
    assert_eq!((secret.as_str(), names.len()), ("new", 0));
}
