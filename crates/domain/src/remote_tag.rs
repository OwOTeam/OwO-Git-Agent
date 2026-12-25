//! Tags of a server, as `git ls-remote` lists them.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteTag {
    pub name: String,
    /// The tag object, or the commit for a lightweight tag.
    pub id: String,
    /// What it stands at.
    pub commit: String,
}

/// Reads `git ls-remote --tags`. For a tag with an object of its own, a second
/// line with `^{}` behind the name tells the commit.
pub fn parse_remote_tags(output: &[u8]) -> Vec<RemoteTag> {
    let mut tags: Vec<RemoteTag> = Vec::new();
    for line in String::from_utf8_lossy(output).lines() {
        let Some((id, name)) = line.split_once('\t') else {
            continue;
        };
        let Some(name) = name.strip_prefix("refs/tags/") else {
            continue;
        };
        match (name.strip_suffix("^{}"), tags.last_mut()) {
            (Some(name), Some(tag)) if tag.name == name => tag.commit = id.to_owned(),
            (Some(_), _) => {}
            (None, _) => tags.push(RemoteTag {
                name: name.to_owned(),
                id: id.to_owned(),
                commit: id.to_owned(),
            }),
        }
    }
    tags
}

/// The rules of `git check-ref-format` for the name of a tag. Asking Git takes
/// one program for each name, and there can be thousands.
pub fn is_tag_name(name: &str) -> bool {
    let odd = |c: char| c.is_ascii_control() || " ~^:?*[\\".contains(c);
    let part = |part: &str| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock");
    !name.starts_with('-')
        && !name.ends_with('.')
        && !name.contains("..")
        && !name.contains("@{")
        && !name.contains(odd)
        && name.split('/').all(part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_commit_behind_a_tag() {
        let output = "aa\trefs/tags/light\nbb\trefs/tags/release/v1\ncc\trefs/tags/release/v1^{}\n\
                      dd\trefs/heads/main\nee\trefs/tags/lost^{}\nno tab\n";
        let tags = parse_remote_tags(output.as_bytes());
        let short: Vec<_> = tags
            .iter()
            .map(|tag| (tag.name.as_str(), tag.id.as_str(), tag.commit.as_str()))
            .collect();
        assert_eq!(short, [("light", "aa", "aa"), ("release/v1", "bb", "cc")]);
        assert!(parse_remote_tags(b"").is_empty());
    }

    #[test]
    fn knows_the_names_that_git_allows() {
        for name in ["v1", "release/v1.2", "a-b_c+d", "日本", "@", "a.lock.b"] {
            assert!(is_tag_name(name), "{name}");
        }
        for name in [
            "", "-d", "a..b", "a b", "a:b", "a^", "a~1", "a?", "a*", "[a", "a\\b", "a.", ".a",
            "a/.b", "a.lock", "a.lock/b", "/a", "a/", "a//b", "a@{1}", "a\u{7f}", "a\nb",
        ] {
            assert!(!is_tag_name(name), "{name}");
        }
    }
}
