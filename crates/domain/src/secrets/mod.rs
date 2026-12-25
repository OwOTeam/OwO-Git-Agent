//! Finds secrets in text: before a commit, in the history, and before text is
//! sent to a model.
//!
//! This is a safety net and not a guarantee. The interface says so.

mod files;
mod known;
mod patch;
mod value;

use serde::{Deserialize, Serialize};

pub use files::{Care, care_for, is_private};
pub use known::services;
pub use patch::{Found, PatchReader, Report};
pub use value::is_secret_name;

/// Which service a key opens, if that is known.
pub type Service = Option<&'static str>;

/// How sure it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Likely a secret. The user decides.
    Ask,
    /// Certainly one.
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The key of a service that is known by its shape.
    Key,
    PrivateKey,
    /// An address with a name and a password in it.
    Address,
    /// A password, token or key that is written out in settings.
    Password,
    /// A value in a program that looks as if a machine made it.
    Random,
    /// What is sent to sign in: `Authorization: Bearer …`
    Login,
    /// The whole file is not meant for others.
    File,
}

/// One secret in a line, as places from start to end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub level: Level,
    pub kind: Kind,
    pub service: Service,
    pub start: usize,
    pub end: usize,
}

/// Where the lines are in a private key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PrivateKey {
    None,
    /// Its first line was there. Tests and programs often have only that.
    Named,
    /// The key itself was there too, and is reported.
    Found,
}

/// Looks at the lines of one file in their order.
pub struct Scanner {
    care: Care,
    /// For text that is sent to a model: rather too much than too little.
    strict: bool,
    key: PrivateKey,
    /// The line before gave the name, and the value follows.
    waiting: bool,
}

impl Scanner {
    pub fn new(care: Care) -> Self {
        Scanner {
            care,
            strict: false,
            key: PrivateKey::None,
            waiting: false,
        }
    }

    /// Looks for more than a check before a commit does, because nobody is
    /// bothered by it: the answer of the model gets the secrets back.
    pub fn for_models(care: Care) -> Self {
        Scanner {
            care: match care {
                Care::Settings => Care::Settings,
                _ => Care::Code,
            },
            strict: true,
            ..Scanner::new(care)
        }
    }

    /// Everything after this is not directly below what came before.
    pub fn gap(&mut self) {
        self.key = PrivateKey::None;
        self.waiting = false;
    }

    pub fn line(&mut self, line: &str) -> Vec<Hit> {
        if self.care == Care::Nothing || (!self.strict && line.contains("gitleaks:allow")) {
            return Vec::new();
        }
        if let Some(start) = private_key(line) {
            let rest = &line[start..];
            let body = rest
                .trim_start_matches('-')
                .split_once("-----")
                .map_or("", |(_, body)| body);
            let found = body_of_key(body);
            self.key = match (rest.contains("-----END "), found) {
                (true, _) => PrivateKey::None,
                (false, true) => PrivateKey::Found,
                (false, false) => PrivateKey::Named,
            };
            // In programs, the whole key can be in one line.
            return if found {
                vec![hit(Level::Stop, Kind::PrivateKey, start, line.len())]
            } else {
                Vec::new()
            };
        }
        if self.key != PrivateKey::None {
            let named = self.key == PrivateKey::Named;
            if line.contains("-----END ") {
                self.key = PrivateKey::None;
                return Vec::new();
            }
            if !named {
                return Vec::new();
            }
            if body_of_key(line) {
                self.key = PrivateKey::Found;
                return vec![hit(Level::Stop, Kind::PrivateKey, 0, line.len())];
            }
            // `Proc-Type: 4,ENCRYPTED` and an empty line can come before the
            // key. After anything else, there is only a name without a key.
            if !(line.trim().is_empty() || line.contains("-Type:") || line.contains("-Info:")) {
                self.key = PrivateKey::None;
            }
        }
        let mut hits: Vec<Hit> = known::find(line, self.strict)
            .into_iter()
            .map(|key| Hit {
                service: Some(key.service),
                ..hit(Level::Stop, Kind::Key, key.start, key.end)
            })
            .collect();
        if self.care != Care::Text {
            let mut more = Vec::new();
            more.extend(address(line));
            more.extend(login(line));
            for found in value::find(line, &mut self.waiting) {
                let text = &line[found.start..found.end];
                if value::is_placeholder(text) {
                    continue;
                }
                let quoted = found.quoted || self.care != Care::Code;
                let random = quoted && value::looks_random(text);
                let likely = self.strict && found.quoted && text.len() >= 8;
                let kind = match self.care {
                    Care::Settings => Kind::Password,
                    _ if random || likely => Kind::Random,
                    _ => continue,
                };
                more.push(hit(Level::Ask, kind, found.start, found.end));
            }
            for one in more {
                if !hits
                    .iter()
                    .any(|known| one.start < known.end && known.start < one.end)
                {
                    hits.push(one);
                }
            }
        }
        hits.sort_by_key(|hit| hit.start);
        hits
    }
}

fn hit(level: Level, kind: Kind, start: usize, end: usize) -> Hit {
    Hit {
        level,
        kind,
        service: None,
        start,
        end,
    }
}

fn private_key(line: &str) -> Option<usize> {
    let start = line.find("-----BEGIN ")?;
    let title = line[start + 11..].split("-----").next()?;
    // A pattern that looks for keys is not one.
    let plain = title
        .bytes()
        .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b' ');
    (plain && title.contains("PRIVATE KEY")).then_some(start)
}

/// A line of a key has 64 letters and nothing else but quotes around it.
fn body_of_key(text: &str) -> bool {
    let words = text.split(|c: char| !(c.is_ascii_alphanumeric() || "+/=".contains(c)));
    let longest = words.map(str::len).max().unwrap_or(0);
    longest >= 40 && longest * 3 > text.trim().len()
}

/// `https://name:password@host`
fn address(line: &str) -> Option<Hit> {
    let ends = |c: char| c.is_whitespace() || "\"'`<>/".contains(c);
    for (at, _) in line.match_indices("://") {
        let from = at + 3;
        let rest = &line[from..];
        let part = &rest[..rest.find(ends).unwrap_or(rest.len())];
        let Some((account, host)) = part.rsplit_once('@') else {
            continue;
        };
        let Some((name, password)) = account.split_once(':') else {
            continue;
        };
        if value::is_placeholder(password) || is_word_for_password(password) {
            continue;
        }
        let host = host.split([':', '?', ',']).next().unwrap_or(host);
        let local = matches!(
            host,
            "localhost" | "127.0.0.1" | "0.0.0.0" | "[" | "host.docker.internal"
        );
        // A single word is another container on the same computer.
        let level = if local || !host.contains('.') {
            Level::Ask
        } else {
            Level::Stop
        };
        // `postgres:postgres@localhost` protects nothing.
        if level == Level::Ask && (password == name || is_for_trying(password)) {
            continue;
        }
        let start = from + name.len() + 1;
        return Some(hit(level, Kind::Address, start, start + password.len()));
    }
    None
}

/// `me:password@` is how addresses are explained.
fn is_word_for_password(password: &str) -> bool {
    let words = [
        "password", "passwd", "passwort", "pass", "pwd", "pw", "secret", "token", "key", "p", "x",
    ];
    words.contains(&password.to_ascii_lowercase().as_str())
}

/// Passwords of databases on this computer that say what they are for.
fn is_for_trying(password: &str) -> bool {
    let words = [
        "dev",
        "ci",
        "test",
        "local",
        "postgres",
        "root",
        "guest",
        "minioadmin",
    ];
    password
        .to_ascii_lowercase()
        .split(['-', '_'])
        .any(|word| words.contains(&word))
}

/// `Authorization: Bearer …`, `Basic …` and signed tokens.
fn login(line: &str) -> Option<Hit> {
    let is_token = |c: char| c.is_ascii_alphanumeric() || "-_.+/=~".contains(c);
    let length = |from: usize| {
        line[from..]
            .find(|c| !is_token(c))
            .unwrap_or(line.len() - from)
    };
    let found = |start: usize, end: usize| Some(hit(Level::Ask, Kind::Login, start, end));
    if let Some(start) = line.find("eyJ") {
        let end = start + length(start);
        let parts: Vec<&str> = line[start..end].split('.').collect();
        if parts.len() == 3
            && parts[1].starts_with("eyJ")
            && parts.iter().all(|part| part.len() >= 16)
        {
            return found(start, end);
        }
    }
    let lower = line.to_ascii_lowercase();
    let name = lower.find("authorization")? + "authorization".len();
    let sign = |c: char| "\"'`:=, ()".contains(c);
    let word = name + lower[name..].find(|c| !sign(c))?;
    let scheme = ["bearer ", "basic ", "token "]
        .iter()
        .find(|scheme| lower[word..].starts_with(**scheme))?;
    let at = word + scheme.len();
    let end = at + length(at);
    let text = &line[at..end];
    if word == name || text.len() < 12 || value::is_placeholder(text) {
        return None;
    }
    found(at, end)
}

/// The start of a long key, so that it can be recognised. Of a short password,
/// already the first letters say too much.
pub fn hint(secret: &str) -> String {
    let start: String = secret.chars().take(4).collect();
    if secret.len() >= 20 {
        format!("{start}…")
    } else {
        "•••".to_owned()
    }
}

#[cfg(test)]
mod patch_tests;
#[cfg(test)]
mod tests;
