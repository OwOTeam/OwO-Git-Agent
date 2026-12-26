//! How what the user filled in is kept: as one text in the keyring.

use serde::{Deserialize, Serialize};

use super::text::is_plain;
use super::{Answers, Wrong};

const AUTHORIZATION: &str = "Authorization";
const BEARER: &str = "Bearer ";

/// The text, and the names of the headers in it. A token alone is kept as it
/// is, without a name: version 1.0.0 knows nothing else, and can go on with it.
pub fn pack(headers: &[(String, String)]) -> (String, Vec<String>) {
    let headers: Vec<(&str, String)> = headers
        .iter()
        .map(|(name, value)| (name.as_str(), credential(name, value)))
        .collect();
    if let [(name, value)] = &headers[..]
        && name.eq_ignore_ascii_case(AUTHORIZATION)
        && let Some(token) = value.strip_prefix(BEARER)
    {
        return (token.to_owned(), Vec::new());
    }
    let lines = headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}"));
    let names = headers.iter().map(|(name, _)| (*name).to_owned());
    (lines.collect::<Vec<_>>().join("\n"), names.collect())
}

/// The headers to send. What does not look like `pack` left it was entered by
/// hand in the meantime, and is a token.
pub fn unpack(secret: &str, names: &[String]) -> Vec<(String, String)> {
    let line = |line: &str| {
        let (name, value) = line.split_once(": ")?;
        let known = names.iter().any(|known| known == name);
        known.then(|| (name.to_owned(), value.to_owned()))
    };
    let headers: Option<Vec<_>> = secret.lines().map(line).collect();
    match headers {
        _ if secret.is_empty() => Vec::new(),
        Some(headers) => headers,
        None => vec![(AUTHORIZATION.to_owned(), format!("{BEARER}{secret}"))],
    }
}

/// People paste a token with or without the word in front of it.
pub(super) fn credential(name: &str, value: &str) -> String {
    if !name.eq_ignore_ascii_case(AUTHORIZATION) {
        return value.to_owned();
    }
    let mut token = value;
    while let Some(rest) = token
        .get(..BEARER.len())
        .filter(|start| start.eq_ignore_ascii_case(BEARER))
        .and_then(|_| token.get(BEARER.len()..))
    {
        token = rest.trim_start();
    }
    match token == value && value.contains(' ') {
        // Another way, such as `Basic …`.
        true => value.to_owned(),
        false => format!("{BEARER}{token}"),
    }
}

/// A variable or a header that can be filled in anew later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    /// What the entry puts around the answer, such as `Bearer `.
    pub before: String,
    pub after: String,
}

/// Lines such as `NAME=value`.
pub(super) fn lines(variables: &[(String, String)]) -> String {
    let lines = variables
        .iter()
        .map(|(name, value)| format!("{name}={value}"));
    lines.collect::<Vec<_>>().join("\n")
}

/// Puts new answers among the pairs that are kept. The keys are the names of
/// the fields; an empty answer takes the old one away.
fn change(
    mut kept: Vec<(String, String)>,
    fields: &[Field],
    answers: &Answers,
) -> Result<Vec<(String, String)>, Wrong> {
    for (name, answer) in answers {
        let answer = answer.trim();
        let field = fields.iter().find(|field| field.name == *name);
        let Some(field) = field.filter(|_| is_plain(answer)) else {
            return Err(Wrong::Invalid(name.clone()));
        };
        kept.retain(|(known, _)| known != name);
        if !answer.is_empty() {
            let value = format!("{}{answer}{}", field.before, field.after);
            kept.push((name.clone(), value));
        }
    }
    Ok(kept)
}

/// The same for a program, whose secret is lines of variables.
pub fn change_variables(
    secret: &str,
    fields: &[Field],
    answers: &Answers,
) -> Result<String, Wrong> {
    let kept = crate::words::variables(secret).unwrap_or_default();
    Ok(lines(&change(kept, fields, answers)?))
}

/// The same for a service. The answer is as in `pack`.
pub fn change_headers(
    secret: &str,
    names: &[String],
    fields: &[Field],
    answers: &Answers,
) -> Result<(String, Vec<String>), Wrong> {
    Ok(pack(&change(unpack(secret, names), fields, answers)?))
}
