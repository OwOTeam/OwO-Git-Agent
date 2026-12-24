//! Reads the list of keys that can sign.

use serde::Serialize;

use crate::time::rfc3339;

/// An OpenPGP key whose secret part is on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SigningKey {
    pub fingerprint: String,
    /// `ed25519` or `rsa4096`.
    pub algorithm: String,
    pub created_at: String,
    pub expires_at: Option<String>,
    pub users: Vec<KeyUser>,
    /// Can sign now: not expired, revoked or turned off.
    pub usable: bool,
    /// Fingerprints of the parts, which Git may name instead.
    #[serde(skip)]
    pub parts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyUser {
    pub name: String,
    pub email: String,
}

impl SigningKey {
    /// Whether `user.signingkey` means this key: a fingerprint, the end of
    /// one, or an address.
    pub fn is_named(&self, setting: &str) -> bool {
        let id = setting.trim().trim_end_matches('!');
        let hex = id.strip_prefix("0x").unwrap_or(id).to_uppercase();
        if hex.len() >= 8 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return self.parts.iter().any(|part| part.ends_with(&hex));
        }
        self.has_email(id.trim_matches(['<', '>']))
    }

    pub fn has_email(&self, email: &str) -> bool {
        let mut users = self.users.iter();
        users.any(|user| !email.is_empty() && user.email.eq_ignore_ascii_case(email))
    }
}

/// Reads `gpg --list-secret-keys --with-colons`.
pub fn parse_secret_keys(output: &str) -> Vec<SigningKey> {
    let mut keys: Vec<SigningKey> = Vec::new();
    for line in output.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        let field = |index: usize| fields.get(index).copied().unwrap_or_default();
        if field(0) == "sec" {
            let curve = field(16);
            keys.push(SigningKey {
                fingerprint: String::new(),
                algorithm: if curve.is_empty() {
                    format!("{}{}", algorithm(field(3)), field(2))
                } else {
                    curve.to_owned()
                },
                created_at: time(field(5)).unwrap_or_default(),
                expires_at: time(field(6)),
                users: Vec::new(),
                // Capital letters describe the key as a whole. `#` means that
                // the secret part is kept somewhere else.
                usable: !matches!(field(1), "r" | "e" | "d" | "i")
                    && field(11).contains('S')
                    && !field(11).contains('D')
                    && field(14) != "#",
                parts: Vec::new(),
            });
            continue;
        }
        let Some(key) = keys.last_mut() else { continue };
        match field(0) {
            "fpr" => {
                if key.fingerprint.is_empty() {
                    key.fingerprint = field(9).to_owned();
                }
                key.parts.push(field(9).to_owned());
            }
            "uid" if !matches!(field(1), "r" | "e") => key.users.push(user(field(9))),
            _ => {}
        }
    }
    keys
}

fn algorithm(number: &str) -> &'static str {
    match number {
        "1" | "2" | "3" => "rsa",
        "17" => "dsa",
        "19" => "ecdsa",
        "22" => "eddsa",
        _ => "key",
    }
}

fn time(seconds: &str) -> Option<String> {
    seconds.parse().ok().map(rfc3339)
}

/// Splits `Ann (work) <ann@example.com>`.
fn user(text: &str) -> KeyUser {
    let text = unescape(text);
    let (name, email) = match text.rsplit_once('<') {
        Some((name, email)) => (name.trim(), email.trim_end_matches('>')),
        None if text.contains('@') => ("", text.as_str()),
        None => (text.as_str(), ""),
    };
    KeyUser {
        name: name.to_owned(),
        email: email.to_owned(),
    }
}

/// GnuPG writes a colon as `\x3a`.
fn unescape(text: &str) -> String {
    let mut parts = text.split("\\x");
    let mut result = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let code = part
            .get(..2)
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match code {
            Some(code) if code.is_ascii() => {
                result.push(char::from(code));
                result.push_str(&part[2..]);
            }
            _ => {
                result.push_str("\\x");
                result.push_str(part);
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_keys_and_recognises_them() {
        let output = "sec:u:255:22:62BED3C4E62A58D5:1798071525:1861143525::u:::scSC:::+::ed25519:::0:\n\
                      fpr:::::::::0C142084FE33EF3FABA47B7462BED3C4E62A58D5:\n\
                      uid:u::::1::H::Ann \\x3a (x) <ann@example.com>::::::::::0:\n\
                      ssb:u:255:18:AAAABBBBCCCCDDDD:1::::::e:::+::cv25519::\n\
                      fpr:::::::::1111111111111111111111111111111111111111:\n\
                      sec:e:4096:1:1:1:2::u:::scSC:::+:::::0:\n\
                      fpr:::::::::2222222222222222222222222222222222222222:\n";
        let keys = parse_secret_keys(output);
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].users[0].name, "Ann : (x)");
        assert_eq!(keys[0].algorithm, "ed25519");
        assert!(keys[0].usable && keys[0].expires_at.is_some());
        assert!(keys[0].is_named("62BED3C4E62A58D5") && keys[0].is_named("0xe62a58d5!"));
        assert!(keys[0].is_named("Ann@Example.com") && !keys[0].is_named("62BE"));
        assert_eq!(keys[1].algorithm, "rsa4096");
        assert!(!keys[1].usable);
    }
}
