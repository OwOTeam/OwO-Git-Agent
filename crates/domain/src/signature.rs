//! Reads signatures of commits and tags.

use serde::Serialize;

use crate::time::rfc3339_from_git;

/// Asks Git to check commits. One record per line: no field can contain a
/// line break.
pub const CHECK_FORMAT: &str = "--format=%H%x1f%G?%x1f%GS%x1f%GF%x1f%GK";

/// The two parts a tag list needs beyond the name. Records end with NUL,
/// because a signature has several lines.
pub const TAG_FORMAT: &str = "--format=%(refname)%1f%(objecttype)%1f%(objectname)%1f%(*objectname)%1f%(creatordate:unix)%1f%(contents:subject)%1f%(contents:signature)%00";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SignatureKind {
    OpenPgp,
    Ssh,
    X509,
}

/// What this computer can say about a signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SignatureState {
    Unsigned,
    /// Genuine, made with a key that is known here.
    Good,
    /// Genuine, but the signature or its key has expired.
    Expired,
    /// Genuine, but the owner withdrew the key.
    Revoked,
    /// The content does not match the signature.
    Bad,
    /// There is a signature, but its public key is missing here.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Signature {
    /// Commit or tag object.
    pub id: String,
    pub kind: Option<SignatureKind>,
    pub state: SignatureState,
    pub signer: Option<String>,
    /// Fingerprint, or the short id if the key is not known here.
    pub key: Option<String>,
}

impl Signature {
    pub fn unsigned(id: &str) -> Self {
        Signature {
            id: id.to_owned(),
            kind: None,
            state: SignatureState::Unsigned,
            signer: None,
            key: None,
        }
    }

    pub fn unchecked(id: &str, kind: SignatureKind) -> Self {
        Signature {
            kind: Some(kind),
            state: SignatureState::Unknown,
            ..Signature::unsigned(id)
        }
    }
}

/// A commit or tag as stored by Git, with the kind of its signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedObject {
    pub id: String,
    pub tag: bool,
    pub kind: Option<SignatureKind>,
}

/// Reads the output of `git cat-file --batch`. Git itself reports an SSH
/// signature as "none" when it has no list of trusted keys, so the presence of
/// a signature has to be read from the object.
pub fn parse_objects(mut output: &[u8]) -> Vec<SignedObject> {
    let mut objects = Vec::new();
    while let Some(end) = output.iter().position(|byte| *byte == b'\n') {
        let header = String::from_utf8_lossy(&output[..end]).into_owned();
        output = &output[end + 1..];
        let fields: Vec<&str> = header.split(' ').collect();
        let [id, kind, size] = fields[..] else {
            continue; // `<id> missing`
        };
        let Ok(size) = size.parse::<usize>() else {
            continue;
        };
        let content = &output[..size.min(output.len())];
        output = output.get(size + 1..).unwrap_or_default();
        let text = String::from_utf8_lossy(content);
        objects.push(SignedObject {
            id: id.to_owned(),
            tag: kind == "tag",
            kind: match kind {
                "tag" => tag_signature(&text),
                _ => commit_signature(&text),
            },
        });
    }
    objects
}

fn commit_signature(text: &str) -> Option<SignatureKind> {
    text.lines()
        .take_while(|line| !line.is_empty())
        .find_map(|line| {
            let value = line
                .strip_prefix("gpgsig ")
                .or_else(|| line.strip_prefix("gpgsig-sha256 "))?;
            kind_of(value)
        })
}

/// The signature is the end of a tag. A message may mention the marker, so
/// only a line that starts with it counts.
fn tag_signature(text: &str) -> Option<SignatureKind> {
    text.lines().rev().find_map(kind_of)
}

// MATCHED: markers of the signature formats. Never translate these.
fn kind_of(line: &str) -> Option<SignatureKind> {
    match line.trim_end() {
        "-----BEGIN PGP SIGNATURE-----" | "-----BEGIN PGP MESSAGE-----" => {
            Some(SignatureKind::OpenPgp)
        }
        "-----BEGIN SSH SIGNATURE-----" => Some(SignatureKind::Ssh),
        "-----BEGIN SIGNED MESSAGE-----" => Some(SignatureKind::X509),
        _ => None,
    }
}

/// Reads `CHECK_FORMAT`. `kind` is filled in by the caller.
pub fn parse_checks(output: &[u8]) -> Vec<Signature> {
    String::from_utf8_lossy(output)
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.splitn(5, '\x1f').collect();
            let [id, grade, signer, fingerprint, key] = fields[..] else {
                return None;
            };
            let state = match grade {
                "G" | "U" => SignatureState::Good,
                "X" | "Y" => SignatureState::Expired,
                "R" => SignatureState::Revoked,
                "B" => SignatureState::Bad,
                // `N` also stands for "SSH, but no list of trusted keys".
                _ => SignatureState::Unknown,
            };
            Some(Signature {
                id: id.to_owned(),
                kind: None,
                state,
                signer: filled(signer),
                key: filled(fingerprint).or_else(|| filled(key)),
            })
        })
        .collect()
}

/// Reads the status lines of `git verify-tag --raw`.
pub fn parse_tag_check(id: &str, kind: SignatureKind, status: &str) -> Signature {
    let mut result = Signature::unchecked(id, kind);
    for line in status.lines() {
        // MATCHED: status words of GnuPG and ssh-keygen.
        if let Some(rest) = line.strip_prefix("Good \"git\" signature for ") {
            result.state = SignatureState::Good;
            let (signer, key) = rest.split_once(" with ").unwrap_or((rest, ""));
            result.signer = filled(signer);
            result.key = key.split_once(" key ").and_then(|(_, key)| filled(key));
            continue;
        }
        let Some(rest) = line.strip_prefix("[GNUPG:] ") else {
            continue;
        };
        let mut words = rest.splitn(3, ' ');
        let word = words.next().unwrap_or_default();
        let key = words.next().unwrap_or_default();
        let signer = words.next().unwrap_or_default();
        let state = match word {
            "GOODSIG" => SignatureState::Good,
            "EXPSIG" | "EXPKEYSIG" => SignatureState::Expired,
            "REVKEYSIG" => SignatureState::Revoked,
            "BADSIG" => SignatureState::Bad,
            "ERRSIG" => {
                result.key = filled(key);
                continue;
            }
            "VALIDSIG" => {
                result.key = filled(key);
                continue;
            }
            _ => continue,
        };
        result.state = state;
        result.signer = filled(signer);
        result.key = result.key.or_else(|| filled(key));
    }
    result
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tag {
    pub name: String,
    /// The tag object, or the commit for a lightweight tag.
    pub id: String,
    pub commit: String,
    /// A lightweight tag is only a name and can never carry a signature.
    pub annotated: bool,
    pub signature: Option<SignatureKind>,
    pub date: String,
    pub subject: String,
}

/// Reads `TAG_FORMAT`.
pub fn parse_tags(output: &[u8]) -> Vec<Tag> {
    String::from_utf8_lossy(output)
        .split('\0')
        .filter_map(|record| {
            let fields: Vec<&str> = record.trim_start().splitn(7, '\x1f').collect();
            let [name, kind, id, target, date, subject, signature] = fields[..] else {
                return None;
            };
            let annotated = kind == "tag";
            Some(Tag {
                name: name.strip_prefix("refs/tags/")?.to_owned(),
                id: id.to_owned(),
                commit: if annotated { target } else { id }.to_owned(),
                annotated,
                signature: signature.lines().find_map(kind_of).filter(|_| annotated),
                date: rfc3339_from_git(date),
                subject: subject.to_owned(),
            })
        })
        .collect()
}

fn filled(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// Owner and name if the address of a remote belongs to github.com.
pub fn github_repository(url: &str) -> Option<(String, String)> {
    let url = url.trim();
    let rest = match url.split_once("://") {
        Some((_, rest)) => {
            let (host, path) = rest.split_once('/')?;
            let host = host.rsplit('@').next()?;
            let host = host.split(':').next()?;
            is_github(host).then_some(path)?
        }
        // `git@github.com:owner/name.git`
        None => {
            let (host, path) = url.split_once(':')?;
            is_github(host.rsplit('@').next()?).then_some(path)?
        }
    };
    let rest = rest.trim_matches('/');
    let (owner, name) = rest.strip_suffix(".git").unwrap_or(rest).split_once('/')?;
    let plain = |part: &str| {
        !matches!(part, "" | "." | "..")
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    (plain(owner) && plain(name)).then(|| (owner.to_owned(), name.to_owned()))
}

/// Where a remote is, without a user name or password. Empty for a folder.
pub fn remote_host(url: &str) -> String {
    let url = url.trim();
    let host = match url.split_once("://") {
        Some((_, rest)) => rest.split('/').next(),
        None => url.split_once(':').map(|(host, _)| host),
    };
    let host = host.unwrap_or_default().rsplit('@').next();
    let host = host.unwrap_or_default().split(':').next();
    // `C:\work` is a folder on Windows.
    let host = host.unwrap_or_default();
    if host.len() < 2 || host.contains('/') {
        return String::new();
    }
    host.to_lowercase()
}

fn is_github(host: &str) -> bool {
    host.eq_ignore_ascii_case("github.com") || host.eq_ignore_ascii_case("ssh.github.com")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_signatures_in_commits_and_tags() {
        let commit = "tree a\nauthor x\ngpgsig -----BEGIN SSH SIGNATURE-----\n abc\n -----END SSH SIGNATURE-----\n\ntext\n";
        let plain = "tree a\n\ngpgsig -----BEGIN PGP SIGNATURE-----\n";
        let tag = "object a\ntag v1\n\none\n-----BEGIN PGP SIGNATURE-----\n\nabc\n-----END PGP SIGNATURE-----\n";
        let output = format!(
            "1 commit {}\n{commit}\n9 missing\n2 commit {}\n{plain}\n3 tag {}\n{tag}\n",
            commit.len(),
            plain.len(),
            tag.len()
        );
        let objects = parse_objects(output.as_bytes());
        let kinds: Vec<_> = objects.iter().map(|object| object.kind).collect();
        assert_eq!(
            kinds,
            [Some(SignatureKind::Ssh), None, Some(SignatureKind::OpenPgp)]
        );
        assert!(objects[2].tag && !objects[0].tag);
        assert!(parse_objects(b"").is_empty());
    }

    #[test]
    fn grades_become_states() {
        let output = "1\x1fG\x1fAnn\x1fF1\x1fK1\n2\x1fE\x1f\x1f\x1fK2\n3\x1fB\x1fAnn\x1f\x1fK3\n4\x1fR\x1f\x1f\x1f\n";
        let checks = parse_checks(output.as_bytes());
        assert_eq!(checks[0].state, SignatureState::Good);
        assert_eq!(checks[0].key.as_deref(), Some("F1"));
        assert_eq!(checks[1].state, SignatureState::Unknown);
        assert_eq!(checks[1].key.as_deref(), Some("K2"));
        assert_eq!(checks[2].state, SignatureState::Bad);
        assert_eq!(checks[3].state, SignatureState::Revoked);
    }

    #[test]
    fn reads_the_check_of_a_tag() {
        let check = |status| parse_tag_check("1", SignatureKind::OpenPgp, status);
        let good =
            check("[GNUPG:] GOODSIG 62BE Ann <a@x>\n[GNUPG:] VALIDSIG 0C1462BE 2026-12-24 1 0\n");
        assert_eq!(good.state, SignatureState::Good);
        assert_eq!(good.signer.as_deref(), Some("Ann <a@x>"));
        assert_eq!(good.key.as_deref(), Some("0C1462BE"));
        let missing = check("[GNUPG:] ERRSIG 62BE 22 10 00 1 9\n[GNUPG:] NO_PUBKEY 62BE\n");
        assert_eq!(missing.state, SignatureState::Unknown);
        assert_eq!(missing.key.as_deref(), Some("62BE"));
        let expired = check("[GNUPG:] EXPKEYSIG 62BE Ann\n[GNUPG:] VALIDSIG 0C 1\n");
        assert_eq!(expired.state, SignatureState::Expired);
        let ssh = check("Good \"git\" signature for a@x with ED25519 key SHA256:abc\n");
        assert_eq!(ssh.key.as_deref(), Some("SHA256:abc"));
    }

    #[test]
    fn reads_tags_with_and_without_signature() {
        let output = "refs/tags/v1\x1ftag\x1fa\x1fb\x1f1798071525\x1fone\x1f-----BEGIN PGP SIGNATURE-----\n\nx\n\0\n\
                      refs/tags/v2\x1ftag\x1fc\x1fb\x1f1798071525\x1ftwo\x1f\0\n\
                      refs/tags/v3\x1fcommit\x1fb\x1f\x1f1798071525\x1fsigned\x1f\0\n";
        let tags = parse_tags(output.as_bytes());
        assert_eq!(tags.len(), 3);
        assert_eq!(tags[0].signature, Some(SignatureKind::OpenPgp));
        assert_eq!((tags[0].id.as_str(), tags[0].commit.as_str()), ("a", "b"));
        assert_eq!(tags[1].signature, None);
        assert!(!tags[2].annotated && tags[2].commit == "b");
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
