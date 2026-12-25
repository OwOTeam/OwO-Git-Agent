//! Remotes of a repository, from `git config`.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Remote {
    pub name: String,
    /// Without the password, if the address contains one.
    pub url: String,
    pub push_url: Option<String>,
    /// The address contains a password. It is hidden, so it cannot be edited.
    pub hides_password: bool,
}

/// Reads `git config -z --get-regexp ^remote\..*\.(url|pushurl)$`.
pub fn parse_remotes(output: &[u8]) -> Vec<Remote> {
    let text = String::from_utf8_lossy(output);
    let mut remotes: Vec<Remote> = Vec::new();
    for record in text.split('\0') {
        let Some((key, value)) = record.split_once('\n') else {
            continue;
        };
        let Some((name, field)) = key
            .strip_prefix("remote.")
            .and_then(|rest| rest.rsplit_once('.'))
        else {
            continue;
        };
        let (url, hidden) = without_password(value);
        let at = remotes.iter().position(|remote| remote.name == name);
        let at = at.unwrap_or_else(|| {
            remotes.push(Remote {
                name: name.to_owned(),
                url: String::new(),
                push_url: None,
                hides_password: false,
            });
            remotes.len() - 1
        });
        let remote = &mut remotes[at];
        remote.hides_password |= hidden;
        match field {
            // Git also reads from the first address only.
            "url" if remote.url.is_empty() => remote.url = url,
            "pushurl" => remote.push_url = Some(url),
            _ => {}
        }
    }
    remotes
}

/// `https://ann:secret@host/x` becomes `https://ann@host/x`.
pub fn without_password(url: &str) -> (String, bool) {
    let Some((scheme, rest)) = url.split_once("://") else {
        return (url.to_owned(), false);
    };
    let end = rest.find('/').unwrap_or(rest.len());
    let Some(at) = rest[..end].rfind('@') else {
        return (url.to_owned(), false);
    };
    match rest[..at].split_once(':') {
        Some((user, _)) => (format!("{scheme}://{user}{}", &rest[at..]), true),
        // A token alone, as in `https://ghp_x@github.com/a/b`.
        None if scheme.starts_with("http") => (format!("{scheme}://{}", &rest[at + 1..]), true),
        None => (url.to_owned(), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_remotes_and_hides_passwords() {
        let output = "remote.origin.url\ngit@github.com:a/b.git\0remote.my.fork.url\nhttps://ann:secret@host/x.git\0\
                      remote.my.fork.pushurl\nssh://git@host/x.git\0remote.t.url\nhttps://token@host/y\0";
        let remotes = parse_remotes(output.as_bytes());
        let short: Vec<_> = remotes
            .iter()
            .map(|remote| {
                (
                    remote.name.as_str(),
                    remote.url.as_str(),
                    remote.hides_password,
                )
            })
            .collect();
        assert_eq!(
            short,
            [
                ("origin", "git@github.com:a/b.git", false),
                ("my.fork", "https://ann@host/x.git", true),
                ("t", "https://host/y", true)
            ]
        );
        assert_eq!(remotes[1].push_url.as_deref(), Some("ssh://git@host/x.git"));
    }
}
