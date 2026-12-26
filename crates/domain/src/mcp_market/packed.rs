//! How the headers of a service are kept: as one text in the keyring.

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
fn credential(name: &str, value: &str) -> String {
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
