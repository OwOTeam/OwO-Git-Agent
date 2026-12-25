use super::*;

#[test]
fn reads_the_file_of_the_project() {
    let output = "submodule.图 标.path\n图 标\0submodule.图 标.url\n../icons.git\0\
        submodule.a.b.path\nlib\0submodule.a.b.url\nhttps://old.test/b\0\
        submodule.a.b.url\nhttps://h.test/b\0submodule.c.active\0other.x\ny\0";
    let all = parse_declared(output.as_bytes());
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].name, "图 标");
    assert_eq!(all[0].url.as_deref(), Some("../icons.git"));
    assert_eq!((all[1].name.as_str(), all[1].path.as_str()), ("a.b", "lib"));
    assert_eq!(all[1].url.as_deref(), Some("https://h.test/b"));
    assert_eq!(all[2].url, None);
}

#[test]
fn reads_the_index_and_what_is_staged() {
    let output = "100644 aa 0\tfile\x00160000 bb 0\tlib\x00160000 c1 1\two rd\0\
        160000 c2 2\two rd\x00160000 c3 3\two rd\0";
    let noted = parse_noted(output.as_bytes());
    let short: Vec<_> = noted
        .iter()
        .map(|one| (one.path.as_str(), one.commit.as_deref()))
        .collect();
    assert_eq!(short, [("lib", Some("bb")), ("wo rd", None)]);

    let output = ":160000 160000 aa bb M\0lib\0:100644 100644 cc dd M\0file\0\
        :000000 160000 00 ee A\0new\0";
    let step = |path: &str, from: Option<&str>, to: Option<&str>| Step {
        path: path.to_owned(),
        from: from.map(str::to_owned),
        to: to.map(str::to_owned),
    };
    let expected = [
        step("lib", Some("aa"), Some("bb")),
        step("new", None, Some("ee")),
    ];
    assert_eq!(parse_steps(output.as_bytes()), expected);
    // `git log` puts something between two commits. A file can take its place.
    let output = "\0\n:160000 100644 aa bb T\0lib\0\0\n:160000 000000 cc 00 D\0old\0";
    let expected = [step("lib", Some("aa"), None), step("old", Some("cc"), None)];
    assert_eq!(parse_steps(output.as_bytes()), expected);
}

#[test]
fn compares_two_states_and_leaves_conflicts_alone() {
    let noted = |path: &str, commit: Option<&str>| Noted {
        path: path.to_owned(),
        commit: commit.map(str::to_owned),
    };
    let before = [
        noted("gone", Some("a")),
        noted("same", Some("a")),
        noted("step", Some("a")),
        noted("torn", Some("a")),
    ];
    let after = [
        noted("fresh", Some("b")),
        noted("same", Some("a")),
        noted("step", Some("b")),
        noted("torn", None),
    ];
    let steps = steps_between(&before, &after);
    let short: Vec<_> = steps
        .iter()
        .map(|one| (one.path.as_str(), one.from.as_deref(), one.to.as_deref()))
        .collect();
    let expected = [
        ("fresh", None, Some("b")),
        ("gone", Some("a"), None),
        ("step", Some("a"), Some("b")),
    ];
    assert_eq!(short, expected);
}

#[test]
fn only_going_forward_loses_nothing() {
    assert_eq!(Standing::of(0, 2), Standing::Newer { by: 2 });
    assert!(!Standing::of(0, 2).loses_commits());
    assert!(!Standing::of(0, 0).loses_commits());
    assert!(Standing::of(3, 0).loses_commits());
    let apart = Standing::Apart {
        missing: 3,
        extra: 1,
    };
    assert_eq!(Standing::of(3, 1), apart);
    assert!(apart.loses_commits());
    assert!(Standing::Unknown.loses_commits());
}

/// Compared with `git submodule init` of Git 2.56.1. The integration tests do
/// it again with the Git that is there.
#[test]
fn completes_relative_addresses_like_git() {
    let https = "https://h.test/a/b.git";
    for (remote, url, whole) in [
        (https, "../lib.git", "https://h.test/a/lib.git"),
        (
            "https://h.test/a/b.git/",
            "../lib.git",
            "https://h.test/a/lib.git",
        ),
        (https, "../../lib.git", "https://h.test/lib.git"),
        (https, "../../../lib.git", "https://lib.git"),
        (https, "../../../../lib.git", "https:/lib.git"),
        (https, "./lib.git", "https://h.test/a/b.git/lib.git"),
        (https, "../lib.git/", "https://h.test/a/lib.git"),
        (https, ".././lib.git", "https://h.test/a/lib.git"),
        (https, "https://x.test/y", "https://x.test/y"),
        ("git@h.test:a/b.git", "../lib.git", "git@h.test:a/lib.git"),
        ("git@h.test:a/b.git", "../../lib.git", "git@h.test:lib.git"),
        ("git@h.test:b.git", "../lib.git", "git@h.test:lib.git"),
    ] {
        assert_eq!(resolve(url, Some(remote)).as_deref(), Ok(whole), "{url}");
    }
    assert_eq!(resolve("../lib.git", None), Err(Problem::NoRemote));
    let too_far = resolve("../../../lib.git", Some("git@h.test:a/b.git"));
    assert_eq!(too_far, Err(Problem::Incomplete));
}

#[test]
fn takes_four_kinds_of_address() {
    for (url, host, encrypted) in [
        ("https://H.test/a/b.git", "h.test", true),
        ("https://h.test:8443/a", "h.test", true),
        ("http://h.test/a", "h.test", false),
        ("git://h.test/a", "h.test", false),
        ("ssh://git@h.test:22/a", "h.test", true),
        ("ssh://git@[2001:db8::1]:22/a", "[2001:db8::1]", true),
        ("git@h.test:a/b.git", "h.test", true),
        ("h.test:a", "h.test", true),
    ] {
        let address = read_address(url).unwrap();
        assert_eq!(
            (address.host.as_str(), address.encrypted),
            (host, encrypted)
        );
    }
    let hidden = read_address("https://ann:secret@h.test/a").unwrap();
    assert_eq!(hidden.url, "https://ann@h.test/a");
    // What looks like a known host is only the name of a user.
    assert_eq!(
        read_address("https://known.test@h.test/a").unwrap().host,
        "h.test"
    );
    assert!(is_same("https://ann:secret@h.test/a", "https://h.test/a"));
    assert!(!is_same("git@h.test:a", "h.test:a"));
    assert!(!is_same("https://h.test/a", "https://x.test/a"));
    // Otherwise it would count as one that the user has agreed to.
    assert!(!is_same("https://x.test?@h.test/a", "https://h.test/a"));
}

#[test]
fn refuses_what_could_do_harm() {
    for (url, problem) in [
        ("ext::sh -c touch% /tmp/x", Problem::Program),
        ("ext::sh", Problem::Program),
        ("foo::https://h.test/a", Problem::Program),
        ("ssh://-oProxyCommand=x/a", Problem::Program),
        ("ssh://-oProxyCommand=x@h.test/a", Problem::Program),
        ("ssh://git@-oProxyCommand=x/a", Problem::Program),
        ("git@-oProxyCommand=x:a", Problem::Program),
        ("-u./payload", Problem::Odd),
        ("--upload-pack=x", Problem::Odd),
        ("https://h.test/a\rb", Problem::Odd),
        ("https://h.test/a\nb", Problem::Odd),
        ("https://h.test/%0Ahost=x", Problem::Odd),
        ("file:///srv/a", Problem::Local),
        ("/srv/a", Problem::Local),
        ("/srv/wo rd", Problem::Local),
        ("lib.git", Problem::Local),
        (r"C:\lib", Problem::Local),
        ("C:/lib", Problem::Local),
        ("ftp://h.test/a", Problem::Kind),
        ("HTTPS://h.test/a", Problem::Kind),
        ("https:lib.git", Problem::Incomplete),
        ("https:/lib.git", Problem::Incomplete),
        ("https:///lib.git", Problem::Incomplete),
        ("https://lib.git", Problem::Incomplete),
        ("https://h.test/", Problem::Incomplete),
        (".:lib.git", Problem::Incomplete),
        ("[h.test:22]:lib.git", Problem::Kind),
        ("https://h.test/wo rd", Problem::Odd),
        ("https://h.test?x/a", Problem::Odd),
        ("https://h.test?@known.test/a", Problem::Odd),
        ("https://h.test#@known.test/a", Problem::Odd),
        (r"https://h.test\@known.test/a", Problem::Odd),
        ("https://h.test%3f@known.test/a", Problem::Odd),
        ("ssh://h.test%2F@known.test/a", Problem::Odd),
        ("https://h.test@x@known.test/a", Problem::Odd),
        ("https://h.test:known.test/a", Problem::Odd),
        ("https://g\u{456}thub.com/a", Problem::Odd),
        ("", Problem::Odd),
    ] {
        assert_eq!(read_address(url), Err(problem), "{url:?}");
    }
}

#[test]
fn refuses_names_and_folders_that_lead_elsewhere() {
    for plain in ["图 标", "lib/图 标", "a..b", "..a", ".hidden"] {
        assert!(is_plain(plain), "{plain}");
    }
    let odd = [
        "../../hooks",
        r"a\..\..\hooks",
        "a/..",
        "/etc",
        r"\x",
        "-u",
        "lib\r",
        "lib\n",
        "",
    ];
    for odd in odd {
        assert!(!is_plain(odd), "{odd:?}");
    }
}

#[test]
fn a_new_submodule_stays_inside_the_project() {
    let folder = |typed: &str| folder_for(typed);
    for (typed, wanted) in [
        ("libs/icons", "libs/icons"),
        (" ./libs//图 标/ ", "libs/图 标"),
        ("a.b", "a.b"),
        ("gitlab", "gitlab"),
    ] {
        assert_eq!(folder(typed).as_deref(), Some(wanted), "{typed}");
    }
    for typed in [
        "",
        " ",
        ".",
        "./",
        "..",
        "../x",
        "a/../b",
        "/x",
        "-x",
        "C:/x",
        "a\\b",
        ".git",
        ".GIT/x",
        "a/.git",
        ".git. /x",
        "git~1/x",
        ".g\u{200c}it/x",
        "a\nb",
    ] {
        assert_eq!(folder(typed), None, "{typed:?}");
        // The same goes for what is written in the project.
        assert!(
            !is_place(typed) || matches!(typed, " " | "." | "./" | "C:/x" | "a\\b"),
            "{typed:?}"
        );
    }
}

#[test]
fn reads_the_branch_to_follow() {
    let output = b"submodule.a.path\na\0submodule.a.branch\n.\0submodule.b.path\nb\0";
    let all = parse_declared(output);
    assert_eq!(all[0].branch.as_deref(), Some("."));
    assert_eq!(all[1].branch, None);
}
