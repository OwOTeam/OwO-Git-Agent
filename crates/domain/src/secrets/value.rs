//! Finds `name = value` in the ways that settings and programs write it.

use super::known::entropy;

/// A value that belongs to a name for something secret.
pub struct Value {
    pub start: usize,
    pub end: usize,
    pub quoted: bool,
}

/// Whether the last word of a name stands for a secret: `db_password` does,
/// `password_policy`, `passwordFile` and `tokenLifetime` do not.
pub fn is_secret_name(name: &str) -> bool {
    let words = words(name);
    let Some(last) = words.last() else {
        return false;
    };
    let before = words.len().checked_sub(2).map_or("", |at| &words[at]);
    match last.as_str() {
        "password" | "passwd" | "passwort" | "pwd" | "passphrase" | "secret" | "token"
        | "apikey" | "secretkey" | "accesskey" | "privatekey" | "authtoken" | "accesstoken"
        | "dbpassword" | "dbpass" | "clientsecret" => true,
        // `bypass` is one word and stays out.
        "pass" | "pw" => true,
        "key" => matches!(
            before,
            "api"
                | "access"
                | "secret"
                | "private"
                | "signing"
                | "encryption"
                | "master"
                | "auth"
                | "account"
                | "shared"
                | "storage"
                | "app"
        ),
        _ => false,
    }
}

/// `dbPassword`, `DB_PASSWORD` and `db-password` are the same two words.
fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut small = false;
    for letter in name.chars() {
        let starts = letter.is_ascii_uppercase() && small;
        if !letter.is_ascii_alphanumeric() || starts {
            words.push(String::new());
        }
        if letter.is_ascii_alphanumeric() {
            words
                .last_mut()
                .unwrap_or(&mut String::new())
                .push(letter.to_ascii_lowercase());
        }
        small = letter.is_ascii_lowercase() || letter.is_ascii_digit();
    }
    words.retain(|word| !word.is_empty());
    // `PASSWORD_2` is still a password.
    while words.len() > 1
        && words
            .last()
            .is_some_and(|word| word.bytes().all(|b| b.is_ascii_digit()))
    {
        words.pop();
    }
    words
}

fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"_-.".contains(&byte)
}

/// All names in a line, as places from start to end.
fn names(line: &str) -> Vec<(usize, usize)> {
    let bytes = line.as_bytes();
    let mut names = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let length = bytes[at..]
            .iter()
            .take_while(|byte| is_name(**byte))
            .count();
        if length > 0 {
            names.push((at, at + length));
        }
        at += length.max(1);
    }
    names
}

/// The names in a line that stand for secrets, and what is written for them.
/// `waiting` is set if a line before gave the name and only the value follows,
/// as in Kubernetes and in property lists.
pub fn find(line: &str, waiting: &mut bool) -> Vec<Value> {
    let expected = std::mem::take(waiting);
    if !expected && !mentions_secret(line) {
        return Vec::new();
    }
    let mut found: Vec<Value> = Vec::new();
    for (start, end) in names(line) {
        if found.last().is_some_and(|last| start < last.end) {
            continue;
        }
        let name = &line[start..end];
        let carries = matches!(name, "value" | "string");
        if carries && expected {
            found.extend(after(line, end));
        } else if matches!(name, "auth" | "_auth") {
            // The settings of Docker and npm hold a name with its password.
            found.extend(after(line, end).filter(|value| value.end - value.start >= 16));
        } else if is_secret_name(name) {
            match after(line, end) {
                // The names in `${…}` are looked at next.
                Some(value) if line[value.start..].starts_with("${") => {}
                Some(value) => found.push(value),
                None => *waiting = names_only(line, start),
            }
        }
    }
    found
}

/// Most lines have none of these letters, and need no closer look.
fn mentions_secret(line: &str) -> bool {
    let bytes = line.as_bytes();
    let has = |at: usize, word: &[u8]| {
        bytes
            .get(at..at + word.len())
            .is_some_and(|part| part.eq_ignore_ascii_case(word))
    };
    (0..bytes.len()).any(|at| match bytes[at].to_ascii_lowercase() {
        b'p' => has(at, b"pass") || has(at, b"pw"),
        b's' => has(at, b"secret"),
        b't' => has(at, b"token"),
        b'k' => has(at, b"key"),
        b'a' => has(at, b"auth"),
        _ => false,
    })
}

/// `name: DB_PASSWORD`, `<key>Password</key>` and `<add key="Password" value="x"/>`.
fn names_only(line: &str, start: usize) -> bool {
    let before = line[..start].trim_end_matches(['"', '\'', ' ']);
    let before = before.to_ascii_lowercase();
    ["name:", "key:", "name\":", "key\":", "<key>"]
        .iter()
        .any(|end| before.ends_with(end))
}

/// The value after a name that ends at `at`.
fn after(line: &str, at: usize) -> Option<Value> {
    let bytes = line.as_bytes();
    let skip = |mut at: usize, what: &[u8]| {
        while at < bytes.len() && what.contains(&bytes[at]) {
            at += 1;
        }
        at
    };
    let quote = bytes.get(at).is_some_and(|byte| b"\"'`".contains(byte));
    let open = skip(at, b"\"'`]) \t");
    let rest = &line[open..];
    // `<add key="Password" value="x"/>`
    if quote && let Some(more) = rest.strip_prefix("value=") {
        return literal(line, line.len() - more.len());
    }
    let sign = ["=>", ":=", "==", "=", ":", ","]
        .iter()
        .find(|sign| rest.starts_with(**sign));
    let Some(sign) = sign else {
        // `<password>x</password>`, `password x` in `.netrc`, `--password x`
        if let Some(more) = rest.strip_prefix('>') {
            return literal(line, line.len() - more.len());
        }
        let spaced = open > at && !quote && !line[at..open].contains([')', ']']);
        let option = line[..at]
            .rsplit([' ', '\t'])
            .next()
            .is_some_and(|word| word.starts_with("--"));
        let netrc = line.contains("login ") && line.contains("machine ");
        return if spaced && (option || netrc) {
            literal(line, open)
        } else {
            None
        };
    };
    match *sign {
        "==" => return None,
        // `define('DB_PASSWORD', 'x')`, but not a list of names.
        "," if !(quote && line[..at].contains("define(")) => return None,
        _ => {}
    }
    let mut from = skip(open + sign.len(), b" \t");
    // `${DB_PASSWORD:-hunter2}`, where the default is written out
    if line[..at]
        .rsplit("${")
        .next()
        .is_some_and(|name| name.len() < at && name.bytes().all(is_name))
    {
        let default = line[from..].strip_prefix('-')?;
        let start = line.len() - default.len();
        let length = default.find('}')?;
        // Everyone sees that `postgres` has to be replaced.
        if !default[..length].contains(|c: char| c.is_ascii_digit()) {
            return None;
        }
        return Some(Value {
            start,
            end: start + length,
            quoted: false,
        });
    }
    // `password: string = 'x'` in TypeScript, `password: str = "x"` in Python
    if *sign == ":" {
        let kind = line[from..]
            .bytes()
            .take_while(|byte| is_name(*byte) || b"<>[]|? ".contains(byte))
            .count();
        let next = from + kind;
        if kind > 0
            && bytes.get(next) == Some(&b'=')
            && line[next + 1..].trim_start().starts_with(['"', '\'', '`'])
        {
            from = skip(next + 1, b" \t");
        }
    }
    literal(line, from)
}

/// Text in quotes, or up to where a value ends without them.
fn literal(line: &str, from: usize) -> Option<Value> {
    let rest = &line[from..];
    let first = rest.chars().next()?;
    // `\"` in a text that is itself in quotes
    let (open, mark) = match first {
        '"' | '\'' | '`' => (1, Some(first)),
        '\\' if rest[1..].starts_with(['"', '\'']) => (2, Some('\\')),
        _ => (0, None),
    };
    let body = &rest[open..];
    let length = match mark {
        Some(mark) => body.find(mark)?,
        None => body
            .find(|c: char| c.is_whitespace() || ";,<&\"')".contains(c))
            .unwrap_or(body.len()),
    };
    // Further words without quotes are a sentence.
    let more = body[length..].trim_start();
    if mark.is_none()
        && !(more.is_empty()
            || more.starts_with(['#', ';', ',', '<', '&', '"', '\'', ')', '/', '}']))
    {
        let settings = more.starts_with("--") || more.contains('=') || line.contains("machine ");
        if !settings {
            return None;
        }
    }
    (length > 0).then_some(Value {
        start: from + open,
        end: from + open + length,
        quoted: mark.is_some(),
    })
}

/// Stands for a secret that comes from elsewhere, or was never filled in.
pub fn is_placeholder(value: &str) -> bool {
    let text = value.trim();
    let lower = text.to_ascii_lowercase();
    let nothing = [
        "",
        "null",
        "none",
        "nil",
        "true",
        "false",
        "undefined",
        "~",
        "|",
        ">",
        "|-",
        ">-",
        "string",
        "str",
    ];
    let from_elsewhere = [
        "$",
        "%(",
        "{",
        "[",
        "<",
        "!",
        "@",
        "&",
        "*",
        "enc(",
        "enc[",
        "vault:",
        "env:",
        "file:",
        "ref:",
        "secret:",
        "arn:",
        "process.",
        "os.",
        "env.",
        "config.",
        "secrets.",
        "/run/secrets",
        "op://",
    ];
    let filled_later = [
        "change-me",
        "changeme",
        "change_me",
        "change this",
        "changethis",
        "your-",
        "your_",
        "yourpass",
        "yoursecret",
        "yourtoken",
        "example",
        "placeholder",
        "dummy",
        "redacted",
        "replace",
        "insert",
        "todo",
        "fixme",
        "xxx",
        "...",
        "…",
        "***",
        "•",
        "not-a-real",
        "fake",
    ];
    let same = text.chars().all(|c| text.starts_with(c));
    nothing.contains(&lower.as_str())
        || same
        || text.contains(' ')
        || text.contains("${")
        || text.contains("{{")
        || text.contains('(')
        || (text.starts_with('%') && text.ends_with('%'))
        || from_elsewhere.iter().any(|start| lower.starts_with(start))
        || filled_later.iter().any(|part| lower.contains(part))
        || is_label(text)
        || is_right(text)
        || is_path(text)
}

/// `Password: "Password"` is a word on the screen.
fn is_label(text: &str) -> bool {
    text.starts_with(char::is_uppercase)
        && words(text).last().is_some_and(|word| is_secret_name(word))
        || !text.is_ascii()
}

/// Commands and workflows ask for rights with the same words.
fn is_right(value: &str) -> bool {
    matches!(
        value,
        "read" | "write" | "admin" | "required" | "optional" | "inherit"
    )
}

/// `/run/secrets/db:ro` says where the secret is. A key can also begin with a
/// slash, but then it has capital letters and digits in it.
fn is_path(value: &str) -> bool {
    let path = ["/", "./", "../", "~/"]
        .iter()
        .any(|start| value.starts_with(start));
    path && !(value.contains(|c: char| c.is_ascii_digit())
        && value.contains(|c: char| c.is_ascii_uppercase()))
}

/// Long, mixed and without a pattern: likely made by a machine.
pub fn looks_random(value: &str) -> bool {
    let digits = value.bytes().filter(u8::is_ascii_digit).count();
    let letters = value.bytes().filter(u8::is_ascii_alphabetic).count();
    value.len() >= 16
        && digits >= 2
        && letters >= 2
        && !value.contains(['/', '\\'])
        && entropy(value) >= 3.3
}
