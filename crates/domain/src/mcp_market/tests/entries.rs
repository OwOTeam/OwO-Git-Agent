//! What an entry says about itself, and services on the internet.

use super::*;

#[test]
fn takes_only_services_on_the_internet() {
    let refusal = |remote: Remote| read(&entry(Vec::new(), vec![remote])).unwrap().refusal;
    for url in [
        "http://example.com/mcp",
        "https://192.168.1.1/mcp",
        "https://127.0.0.1",
        "https://[::1]/mcp",
        "https://nas.local/mcp",
        "https://localhost/mcp",
        "https://user:pass@example.com/",
        "https://127.1/mcp",
        "https://example.com\\@evil.example/",
        "ftp://example.com",
        "https://exa mple.com/",
        "{url}",
        "javascript:alert(1)",
        "",
    ] {
        assert_eq!(refusal(remote(url)), Some(Refusal::BadAddress), "{url}");
    }
    let older = Remote {
        transport: "sse".to_owned(),
        ..remote("https://example.com/sse")
    };
    assert_eq!(refusal(older), Some(Refusal::OldWay));
    assert_eq!(refusal(remote("https://mcp.example.com/mcp")), None);
    // What the user fills in cannot lead into the own network, either.
    let mut open = remote("https://{host}/mcp");
    open.variables = vec![input("host")];
    let way = only_way(&entry(Vec::new(), vec![open]));
    assert!(
        way.fill(&answers(&[("address.host", "box.example.com")]))
            .is_ok()
    );
    for host in ["192.168.1.1", "evil.example/x?", "a@b.example"] {
        let filled = way.fill(&answers(&[("address.host", host)]));
        let fine =
            filled.is_ok_and(|filled| filled.place == Place::Url(format!("https://{host}/mcp")));
        assert_eq!(fine, host.contains("x?"), "{host}");
    }
}

#[test]
fn keeps_a_token_alone_as_version_1_0_0_does_and_other_headers_with_their_names() {
    let with = |headers: Vec<Input>| Remote {
        headers,
        ..remote("https://mcp.example.com/mcp")
    };
    let secret = |name: &str, value: Option<&str>| Input {
        required: true,
        secret: true,
        value: value.map(str::to_owned),
        ..input(name)
    };
    for (value, given) in [
        (None, "abc"),
        (None, "Bearer abc"),
        (Some("Bearer {token}"), "abc"),
        (Some("Bearer {token}"), "bearer abc"),
    ] {
        let way = only_way(&entry(
            Vec::new(),
            vec![with(vec![secret("Authorization", value)])],
        ));
        let filled = way
            .fill(&answers(&[("header.Authorization", given)]))
            .unwrap();
        assert_eq!(
            (filled.secret.as_str(), filled.headers.len()),
            ("abc", 0),
            "{given}"
        );
        let sent = unpack(&filled.secret, &filled.headers);
        assert_eq!(
            sent,
            [("Authorization".to_owned(), "Bearer abc".to_owned())]
        );
    }
    let two = with(vec![
        secret("X-API-Key", None),
        Input {
            value: Some("1".to_owned()),
            ..input("X-Source")
        },
        input("Host"),
        input("Mcp-Method"),
    ]);
    let way = only_way(&entry(Vec::new(), vec![two]));
    assert_eq!(way.settings().len(), 1);
    let filled = way.fill(&answers(&[("header.X-API-Key", "k: v")])).unwrap();
    assert_eq!(filled.secret, "X-API-Key: k: v\nX-Source: 1");
    let sent = unpack(&filled.secret, &filled.headers);
    assert_eq!(sent[0], ("X-API-Key".to_owned(), "k: v".to_owned()));
    assert_eq!(sent.len(), 2);
    // Entered anew with version 1.0.0, which only knows tokens.
    assert_eq!(unpack("fresh", &filled.headers)[0].1, "Bearer fresh");
    assert!(unpack("", &filled.headers).is_empty());
    let basic = only_way(&entry(
        Vec::new(),
        vec![with(vec![secret("Authorization", None)])],
    ));
    let filled = basic
        .fill(&answers(&[("header.Authorization", "Basic YTpi")]))
        .unwrap();
    assert_eq!(filled.secret, "Authorization: Basic YTpi");
    assert_eq!(filled.headers, ["Authorization"]);
}

#[test]
fn says_who_published_it_without_more_than_the_name_proves() {
    let publisher = |name: &str| {
        let entry = Entry {
            name: name.to_owned(),
            ..Entry::default()
        };
        read(&entry).map(|server| server.publisher)
    };
    assert_eq!(
        publisher("io.github.ann/demo"),
        Some(Publisher::Github("ann".to_owned()))
    );
    assert_eq!(
        publisher("com.example.shop/mcp"),
        Some(Publisher::Site("shop.example.com".to_owned()))
    );
    assert_eq!(
        publisher("ann/demo"),
        Some(Publisher::Unverified("ann".to_owned()))
    );
    for bad in [
        "",
        "demo",
        "a/b/c",
        "a b/c",
        "../x",
        "io.github./x",
        "a/\u{202e}b",
        "-a/b",
    ] {
        assert_eq!(publisher(bad), None, "{bad}");
    }
}

#[test]
fn shows_texts_of_strangers_without_what_nobody_can_see() {
    let long = "word ".repeat(200);
    let mut entry = entry(vec![npm()], Vec::new());
    entry.title = "De\u{202e}mo\n\u{200b}SQL\u{3164}\u{2800}\u{1b}[1m".to_owned();
    entry.about = long;
    entry.source = "javascript:alert(1)".to_owned();
    entry.website = "https://example.com/demo".to_owned();
    entry.published = "yesterday".to_owned();
    entry.updated = "2026-12-26T10:51:19Z".to_owned();
    let server = read(&entry).unwrap();
    assert_eq!(server.title, "Demo SQL[1m");
    assert!(server.cut && server.about.ends_with(" …") && server.about.chars().count() <= 302);
    assert_eq!(
        (server.source, server.published, server.licence),
        (None, None, None)
    );
    assert_eq!(server.website.as_deref(), Some("https://example.com/demo"));
    assert_eq!(server.updated.as_deref(), Some("2026-12-26T10:51:19Z"));
    entry.title.clear();
    assert_eq!(read(&entry).unwrap().title, "demo");
}

#[test]
fn offers_nothing_that_the_directory_took_back() {
    for status in ["deleted", "deprecated", "something new"] {
        let entry = Entry {
            status: status.to_owned(),
            ..entry(vec![npm()], Vec::new())
        };
        assert_eq!(read(&entry).unwrap().refusal, Some(Refusal::Withdrawn));
    }
    assert_eq!(
        read(&entry(Vec::new(), Vec::new())).unwrap().refusal,
        Some(Refusal::Nothing)
    );
}

#[test]
fn takes_the_first_way_that_works() {
    let entry = entry(
        vec![
            package("nuget", "Demo", "1.0.0"),
            package("npm", "demo", "latest"),
            npm(),
        ],
        vec![
            remote("http://example.com"),
            remote("https://mcp.example.com/mcp"),
        ],
    );
    let ways = read(&entry).unwrap().ways;
    let kinds: Vec<bool> = ways.iter().map(Way::is_program).collect();
    assert_eq!(kinds, [true, false]);
}

#[test]
fn knows_what_is_later_and_what_is_earlier() {
    use std::cmp::Ordering::{Equal, Greater, Less};
    for (found, own, order) in [
        ("1.9.0", "1.8.0", Greater),
        ("1.8.0", "1.8.0", Equal),
        ("1.7.9", "1.8.0", Less),
        ("2.0.0-beta.1", "2.0.0", Less),
        ("2026-12-26", "2026-12-01", Greater),
        ("2026-12-26", "2026-12-26", Equal),
        ("2025.9", "2025.10", Less),
        ("1.2", "1.2.0", Equal),
        // Nobody can say which one is later.
        ("blue", "green", Greater),
    ] {
        assert_eq!(compare(found, own), order, "{found} after {own}");
    }
}

#[test]
fn says_which_server_answers_at_an_address() {
    let same = |one: &str, other: &str| server_of(one) == server_of(other);
    assert!(same(
        "https://A.example.com/v1",
        "https://a.example.com:443/v2?x"
    ));
    for other in [
        "https://b.example.com/v1",
        "https://a.example.com:8443/v1",
        "npx -y a@1.0.0",
    ] {
        assert!(!same("https://a.example.com/v1", other), "{other}");
    }
}
