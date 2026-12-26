//! Which packages become a command, and which are refused.

use super::*;

#[test]
fn builds_the_command_for_each_kind_of_package() {
    let mut package = npm();
    package.before = vec![fixed("-y")];
    package.after = vec![fixed("--read-only"), flag("--level", Some("a b"))];
    let line = "npx -y @example/demo-sql@2.4.1 --read-only --level \"a b\"";
    assert_eq!(line_of(package, &[]), line);
    assert_eq!(
        line_of(self::package("pypi", "graph-box", "1.8.0"), &[]),
        "uvx graph-box@1.8.0"
    );
    let mut image = self::package("oci", "docker.io/example/box:3.6.0", "");
    image.variables = vec![
        input("TOKEN"),
        Input {
            value: Some("on".into()),
            ..input("MODE")
        },
    ];
    assert_eq!(
        line_of(image.clone(), &[]),
        "docker run -i --rm -e MODE docker.io/example/box:3.6.0"
    );
    // The name of the variable is in the command, but never its value.
    let way = only_way(&entry(vec![image], Vec::new()));
    let filled = way
        .fill(&answers(&[("variable.TOKEN", " s3cret ")]))
        .unwrap();
    let line = "docker run -i --rm -e TOKEN -e MODE docker.io/example/box:3.6.0";
    assert_eq!(filled.place, Place::Line(line.to_owned()));
    assert_eq!(filled.secret, "TOKEN=s3cret\nMODE=on");
}

#[test]
fn refuses_what_is_not_an_exact_version() {
    for version in [
        "",
        "latest",
        "^1.0.0",
        "1.x",
        "1",
        "~1.2",
        "1.0.0 || 2.0.0",
        "npm:other@1.0.0",
        // Nearly versions. npm takes them for tags, which can move.
        "1.0.0-a..b",
        "1.0.0-",
        "1.0.0-01",
        "1.0.0+",
        "1.0.0+a..b",
        "01.0.0",
        "+1.0.0",
        "99999999999999999.0.0",
        "9007199254740992.0.0",
        "1.0.0-a_b",
    ] {
        assert_eq!(
            refused(package("npm", "demo", version)),
            Refusal::NoVersion,
            "{version}"
        );
    }
    for version in [
        "1.0.0",
        "9007199254740991.0.0",
        "1.0.0-rc.1+build.05",
        "1.0.0-0a",
        "1.0.0--",
    ] {
        only_way(&entry(vec![package("npm", "demo", version)], Vec::new()));
    }
    for version in [
        "1.0",
        "2025.08.01",
        "1!2.0",
        "1.0rc1.post2.dev3",
        "1.0a1",
        "1.0b2+local.7",
    ] {
        only_way(&entry(vec![package("pypi", "demo", version)], Vec::new()));
    }
    for version in [
        "", "latest", ">=1.0", "1.*", "2", "1..0", "1.0.", "1.0x1", "1.0rc", "a!1.0", "1.0+",
        "1.0+a..b",
    ] {
        assert_eq!(
            refused(package("pypi", "demo", version)),
            Refusal::NoVersion,
            "{version}"
        );
    }
    for image in [
        "example/box",
        "example/box:latest",
        "example/box:main",
        "example/box:3",
    ] {
        assert_eq!(
            refused(package("oci", image, "")),
            Refusal::NoVersion,
            "{image}"
        );
    }
}

#[test]
fn a_number_of_the_content_is_the_only_version_that_cannot_move() {
    let digest = format!("sha256:{}", "a1".repeat(32));
    for (name, moves) in [
        ("example/box:1.2".to_owned(), true),
        (format!("ghcr.io/example/box@{digest}"), false),
        (format!("ghcr.io/example/box:latest@{digest}"), false),
    ] {
        let way = only_way(&entry(vec![package("oci", &name, "")], Vec::new()));
        assert!(
            matches!(way, Way::Program { moving, .. } if moving == moves),
            "{name}"
        );
    }
}

#[test]
fn refuses_other_places_to_download_from() {
    for place in [
        "https://npm.example.com",
        "http://registry.npmjs.org",
        "https://registry.npmjs.org.example.com",
    ] {
        let other = Package {
            registry: place.to_owned(),
            ..npm()
        };
        assert_eq!(refused(other), Refusal::ElsewhereFrom, "{place}");
    }
    let usual = Package {
        registry: "https://registry.npmjs.org/".to_owned(),
        ..npm()
    };
    assert!(line_of(usual, &[]).starts_with("npx -y @example"));
    for image in [
        "registry.example.com/box:1.2",
        "localhost:5000/box:1.2",
        "localhost/box:1.2",
        "192.168.1.2/box:1.2",
    ] {
        assert_eq!(
            refused(package("oci", image, "")),
            Refusal::ElsewhereFrom,
            "{image}"
        );
    }
}

#[test]
fn refuses_names_that_are_no_names() {
    for name in [
        "",
        "-p",
        "--package=evil",
        "a b",
        "../up",
        "git+https://example.com/x",
        "a\u{202e}b",
        "a\u{3164}b",
        "@/x",
        "@a",
        "x;id",
    ] {
        assert_eq!(
            refused(package("npm", name, "1.0.0")),
            Refusal::BadName,
            "npm {name}"
        );
        assert_eq!(
            refused(package("pypi", name, "1.0")),
            Refusal::BadName,
            "pypi {name}"
        );
        let image = refused(package("oci", name, "1.0"));
        assert_eq!(image, Refusal::BadName, "oci {name}");
    }
}

#[test]
fn refuses_arguments_that_give_away_rights() {
    let docker = |before: Vec<Argument>| Package {
        before,
        ..package("oci", "example/box:1.2", "")
    };
    for bad in [
        flag("--privileged", None),
        flag("-v", Some("/:/host")),
        flag("--network", Some("host")),
        flag("--mount", Some("type=bind,src=/,dst=/host")),
        flag("-p", Some("127.0.0.1:80:80")),
        fixed("--privileged"),
        fixed("-v=/:/host"),
        flag("-i", Some("--privileged")),
    ] {
        // An optional one without a value is never used, so it does no harm.
        let unused = bad.input.value.is_none();
        let mut needed = bad.clone();
        needed.input.required = true;
        assert_eq!(refused(docker(vec![needed])), Refusal::Arguments, "{bad:?}");
        if unused {
            let line = line_of(docker(vec![bad]), &[]);
            assert_eq!(line, "docker run -i --rm example/box:1.2");
        }
    }
    let fine = docker(vec![
        fixed("run"),
        flag("-i", None),
        flag("--rm", None),
        flag("-e", Some("LEVEL=2")),
    ]);
    assert_eq!(
        line_of(fine, &[]),
        "docker run -i --rm -e LEVEL example/box:1.2"
    );
    for (kind, word) in [
        ("npm", "--package=evil"),
        ("npm", "-c"),
        ("pypi", "--from"),
        ("pypi", "-y"),
    ] {
        let bad = Package {
            before: vec![fixed(word)],
            ..package(kind, "demo", "1.0.0")
        };
        assert_eq!(refused(bad), Refusal::Arguments, "{word}");
    }
}

#[test]
fn refuses_variables_that_steer_the_program_that_runs_it() {
    for name in [
        "npm_config_registry",
        "NPM_CONFIG_REGISTRY",
        "NODE_OPTIONS",
        "UV_INDEX_URL",
        "PATH",
        "Path",
        "LD_PRELOAD",
        "DOCKER_HOST",
        "PYTHONPATH",
        "https_proxy",
        "A=B",
        "1A",
        "NODE_TLS_REJECT_UNAUTHORIZED",
    ] {
        let with = |input: Input| Package {
            variables: vec![input],
            ..npm()
        };
        let set = Input {
            value: Some("x".to_owned()),
            ..input(name)
        };
        assert_eq!(refused(with(set)), Refusal::Arguments, "{name}");
        let needed = Input {
            required: true,
            ..input(name)
        };
        assert_eq!(refused(with(needed)), Refusal::Arguments, "{name}");
        // Nobody can fill it in, either.
        let way = only_way(&entry(vec![with(input(name))], Vec::new()));
        assert!(way.settings().is_empty(), "{name}");
    }
    let usual = Input {
        value: Some("production".to_owned()),
        ..input("NODE_ENV")
    };
    let way = only_way(&entry(
        vec![Package {
            variables: vec![usual],
            ..npm()
        }],
        Vec::new(),
    ));
    let shown = way.shown(&answers(&[])).unwrap();
    assert_eq!(shown.with, ["NODE_ENV=production"]);
}
