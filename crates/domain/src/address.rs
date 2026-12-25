//! Takes the address of a repository apart. What the user sees and what is
//! contacted have to come from the same reading, so everybody asks here.

/// `https://ann:secret@host:443/x`, or `ann@host:x`, which is short for SSH.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parts<'a> {
    /// `None` for the short form.
    pub scheme: Option<&'a str>,
    /// With the password, if there is one.
    pub user: Option<&'a str>,
    /// With brackets around a number of IPv6.
    pub host: &'a str,
    pub port: Option<&'a str>,
    /// Without the slash or colon in front of it.
    pub path: &'a str,
    /// All programs find the same server in it. If not, `host` is only what a
    /// browser would say, and nothing may rely on it.
    pub clear: bool,
}

/// `None` for a folder on this computer.
pub fn split(url: &str) -> Option<Parts<'_>> {
    let (scheme, place, path) = match url.split_once("://") {
        Some(("file", _)) => return None,
        Some((scheme, rest)) => {
            let (place, path) = rest.split_once('/').unwrap_or((rest, ""));
            (Some(scheme), place, path)
        }
        None if is_local(url) => return None,
        None => {
            let (place, path) = url.split_once(':')?;
            (None, place, path)
        }
    };
    let web = scheme.is_some_and(is_web);
    // For the web, the name of the server also ends here.
    let end = if web {
        place.find(['?', '#', '\\'])
    } else {
        None
    };
    let short = &place[..end.unwrap_or(place.len())];
    let (user, server) = match short.rsplit_once('@') {
        Some((user, server)) => (Some(user), server),
        None => (None, short),
    };
    let (host, port) = split_port(server);
    let clear = end.is_none()
        && user.is_none_or(|user| is_clear_user(user, web))
        && is_clear_host(host)
        && port.is_none_or(|port| port.chars().all(|c| c.is_ascii_digit()));
    Some(Parts {
        scheme,
        user,
        host,
        port,
        path,
        clear,
    })
}

fn is_web(scheme: &str) -> bool {
    scheme.to_ascii_lowercase().starts_with("http")
}

fn split_port(server: &str) -> (&str, Option<&str>) {
    let from = server.rfind(']').map_or(0, |at| at + 1);
    match server[from..].split_once(':') {
        Some((rest, port)) => (&server[..from + rest.len()], Some(port)),
        None => (server, None),
    }
}

/// Nothing in it may look like the end of the name of a user. Outside of the
/// web, Git first replaces codes such as `%40`, and then takes it apart.
fn is_clear_user(user: &str, web: bool) -> bool {
    let plain = |c: char| c.is_ascii_graphic() && !"/\\?#@[]".contains(c);
    if !user.chars().all(plain) {
        return false;
    }
    let mut codes = user.split('%').skip(1).peekable();
    if !web {
        return codes.peek().is_none();
    }
    codes.all(|code| {
        let number = code.get(..2).map(|code| u8::from_str_radix(code, 16));
        matches!(number, Some(Ok(byte)) if (0x20..0x7f).contains(&byte) && !b"/\\?#".contains(&byte))
    })
}

/// Letters of other alphabets can look like those of a known server.
fn is_clear_host(host: &str) -> bool {
    match host.strip_prefix('[').and_then(|it| it.strip_suffix(']')) {
        Some(number) => number
            .chars()
            .all(|c| c.is_ascii_hexdigit() || ":.".contains(c)),
        None => host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)),
    }
}

/// A path, as Git decides it: nothing with a colon before the first slash. A
/// single letter in front of the colon is a disk of Windows.
pub fn is_local(url: &str) -> bool {
    let before = url.split(['/', '\\']).next().unwrap_or_default();
    match before.split_once(':') {
        None => true,
        Some((disk, _)) => disk.len() == 1 && disk.starts_with(|c: char| c.is_ascii_alphabetic()),
    }
}

/// `https://ann:secret@host/x` becomes `https://ann@host/x`. The second value
/// tells whether something was left out.
pub fn without_password(url: &str) -> (String, bool) {
    let as_it_is = || (url.to_owned(), false);
    let Some(parts) = split(url) else {
        return as_it_is();
    };
    let Some(scheme) = parts.scheme else {
        return as_it_is();
    };
    if !parts.clear {
        // Whatever follows could be a password, or look like another server.
        return (format!("{scheme}://{}…", parts.host), true);
    }
    let rest = &url[scheme.len() + 3..];
    let rest = parts.user.map_or(rest, |user| &rest[user.len() + 1..]);
    match parts.user.map(|user| (user, user.split_once(':'))) {
        Some((_, Some((name, _)))) => (format!("{scheme}://{name}@{rest}"), true),
        // A token alone, as in `https://ghp_x@github.com/a/b`.
        Some((_, None)) if is_web(scheme) => (format!("{scheme}://{rest}"), true),
        _ => as_it_is(),
    }
}

/// Where a remote is, without a user name or password. Empty for a folder.
pub fn remote_host(url: &str) -> String {
    let Some(parts) = split(url.trim()) else {
        return String::new();
    };
    if parts.clear {
        parts.host.to_lowercase()
    } else {
        "…".to_owned()
    }
}

/// Owner and name if the address of a remote belongs to github.com.
pub fn github_repository(url: &str) -> Option<(String, String)> {
    let parts = split(url.trim()).filter(|parts| parts.clear)?;
    let known = ["github.com", "ssh.github.com"];
    if !known
        .iter()
        .any(|host| parts.host.eq_ignore_ascii_case(host))
    {
        return None;
    }
    let path = parts.path.trim_matches('/');
    let (owner, name) = path.strip_suffix(".git").unwrap_or(path).split_once('/')?;
    let plain = |part: &str| {
        !matches!(part, "" | "." | "..")
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    (plain(owner) && plain(name)).then(|| (owner.to_owned(), name.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_addresses_apart() {
        let short = |url| split(url).map(|it| (it.user, it.host, it.port, it.path, it.clear));
        for (url, parts) in [
            ("https://h.test/a/b", (None, "h.test", None, "a/b", true)),
            (
                "https://ann:s:x@h.test:8443/a",
                (Some("ann:s:x"), "h.test", Some("8443"), "a", true),
            ),
            (
                "ssh://git@[2001:db8::1]:22/a",
                (Some("git"), "[2001:db8::1]", Some("22"), "a", true),
            ),
            (
                "https://ann%40mail.test@h.test/a",
                (Some("ann%40mail.test"), "h.test", None, "a", true),
            ),
            ("git@h.test:a/b", (Some("git"), "h.test", None, "a/b", true)),
        ] {
            assert_eq!(short(url), Some(parts), "{url}");
        }
        for folder in ["/srv/a", "../a", "a", "file:///srv/a", r"C:\work\a", "C:/a"] {
            assert_eq!(split(folder), None, "{folder}");
        }
    }

    /// Two programs could find two servers in each of these.
    #[test]
    fn says_when_the_server_is_not_clear() {
        for url in [
            "https://one.test?@two.test/a/b",
            "https://one.test#@two.test/a/b",
            r"https://one.test\@two.test/a/b",
            "https://one.test%2f@two.test/a/b",
            "https://one.test%3F@two.test/a/b",
            "https://one.test%23@two.test/a/b",
            "https://one.test%5c@two.test/a/b",
            "https://one.test%0a@two.test/a/b",
            "https://one.test%4@two.test/a/b",
            "https://one.test@x@two.test/a/b",
            "https://one.test\u{ff0f}@two.test/a/b",
            "https://one.test:x@y:two.test/a/b",
            "https://one.test:two.test/a/b",
            "https://[one.test]two.test/a/b",
            "https://one.test%2etwo.test/a/b",
            "ssh://one.test%2f@two.test/a/b",
            "ssh://one%40two.test/a/b",
            "ssh://a%40one.test@two.test/a/b",
            "ssh://one.test?@two.test/a/b",
            "one.test?@two.test:a/b",
            "one.test#@two.test:a/b",
        ] {
            let parts = split(url).unwrap();
            assert!(!parts.clear, "{url}: {parts:?}");
            assert_eq!(remote_host(url), "…", "{url}");
            let shown = without_password(url).0;
            assert!(!url.contains("://") || shown.ends_with('…'), "{shown}");
        }
        // Shown is what is contacted, and nothing of what follows.
        let shown = without_password("https://two.test?@github.com/a/b");
        assert_eq!(shown, ("https://two.test…".to_owned(), true));
        let shown = without_password("https://ann:one#two@h.test/a");
        assert_eq!(shown, ("https://ann…".to_owned(), true));
        assert_eq!(github_repository("https://two.test?@github.com/a/b"), None);
        assert_eq!(github_repository(r"https://two.test\@github.com/a/b"), None);
    }

    #[test]
    fn hides_passwords_and_tokens() {
        for (url, shown, hidden) in [
            ("https://ann:s@h.test:1/a", "https://ann@h.test:1/a", true),
            ("https://ghp_x@h.test/a@b", "https://h.test/a@b", true),
            ("ssh://git@h.test/a", "ssh://git@h.test/a", false),
            ("https://h.test/@a/b", "https://h.test/@a/b", false),
            ("git@h.test:a", "git@h.test:a", false),
            ("/srv/a@b", "/srv/a@b", false),
        ] {
            assert_eq!(without_password(url), (shown.to_owned(), hidden));
        }
    }

    #[test]
    fn recognises_github_remotes() {
        let found = |url| github_repository(url).map(|(owner, name)| format!("{owner}/{name}"));
        for url in [
            "git@github.com:a/b.git",
            "https://github.com/a/b",
            "https://user:secret@github.com/a/b.git/",
            "ssh://git@ssh.github.com:443/a/b.git",
        ] {
            assert_eq!(found(url).as_deref(), Some("a/b"), "{url}");
        }
        for url in [
            "https://github.com.evil.example/a/b",
            "https://gitlab.com/a/b",
            "/home/a/b",
            "git@github.com:a/b/c",
        ] {
            assert_eq!(found(url), None, "{url}");
        }
    }

    #[test]
    fn names_the_host_without_a_password() {
        let cases = [
            ("https://ann:secret@GitLab.com:8443/a/b.git", "gitlab.com"),
            ("git@codeberg.org:a/b.git", "codeberg.org"),
            ("ssh://git@example.com:22/a", "example.com"),
            ("/srv/git/a.git", ""),
            ("../a.git", ""),
            ("C:\\work\\a", ""),
        ];
        for (url, host) in cases {
            assert_eq!(remote_host(url), host, "{url}");
        }
    }
}
