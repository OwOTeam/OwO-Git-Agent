//! A service on the internet, as an entry describes it.

use std::net::IpAddr;

use super::form::{Form, Piece, Text};
use super::text::{is_plain, is_value};
use super::{Input, Refusal, Remote, Way, names};
use crate::address::split;
use crate::picture::{is_local_name, is_public};

const LONGEST: usize = 2_000;

pub(super) fn way(remote: &Remote) -> Result<Way, Refusal> {
    match remote.transport.as_str() {
        "streamable-http" => {}
        "sse" => return Err(Refusal::OldWay),
        _ => return Err(Refusal::OtherKind),
    }
    if !is_value(&remote.url) {
        return Err(Refusal::BadAddress);
    }
    let mut form = Form::default();
    let whole = Input {
        required: true,
        value: Some(remote.url.clone()),
        variables: remote.variables.clone(),
        ..Input::default()
    };
    let address = form.text("address", &whole, "");
    if form.is_secret(&address) {
        return Err(Refusal::SecretInSight);
    }
    // With something harmless where the user fills in the rest.
    let example = address.iter().map(|piece| match piece {
        Piece::Fixed(text) => text.as_str(),
        Piece::Asked(_) => "x.example",
    });
    if !is_fine(&example.collect::<String>()) {
        return Err(Refusal::BadAddress);
    }
    let headers = headers(&remote.headers, &mut form)?;
    Ok(Way::Address {
        settings: form.done()?,
        address,
        headers,
    })
}

fn headers(inputs: &[Input], form: &mut Form) -> Result<Vec<(String, Text)>, Refusal> {
    let mut headers = Vec::<(String, Text)>::new();
    for input in inputs {
        let same = |(name, _): &(String, Text)| name.eq_ignore_ascii_case(&input.name);
        let fits = names::is_own_header(&input.name) && !headers.iter().any(same);
        if !fits || !input.value.as_deref().is_none_or(is_value) {
            if input.required {
                return Err(Refusal::Arguments);
            }
            continue;
        }
        let text = form.text("header", input, &input.name);
        headers.push((input.name.clone(), text));
    }
    Ok(headers)
}

/// Encrypted, on the internet, and read by every program in the same way.
pub(super) fn is_fine(url: &str) -> bool {
    let Some(parts) = split(url) else {
        return false;
    };
    let host = parts.host.trim_matches(['[', ']']);
    let public = match host.parse::<IpAddr>() {
        Ok(number) => is_public(number),
        // Browsers read numbers such as `127.1` or `0x7f.1` as addresses, too.
        Err(_) => !is_local_name(host) && !ends_in_a_number(host),
    };
    let plain = is_plain(url) && !url.contains(char::is_whitespace) && url.len() <= LONGEST;
    parts.scheme == Some("https") && parts.clear && parts.user.is_none() && public && plain
}

fn ends_in_a_number(host: &str) -> bool {
    let last = host
        .trim_end_matches('.')
        .rsplit('.')
        .next()
        .unwrap_or(host);
    last.starts_with(|c: char| c.is_ascii_digit())
}

/// Who answers there: the name in small letters, and the port. `None` for a
/// command, and as long as the name is not known.
pub fn server_of(url: &str) -> Option<(String, String)> {
    let parts = split(url).filter(|parts| parts.scheme == Some("https") && parts.clear)?;
    let port = parts.port.unwrap_or("443");
    Some((parts.host.to_ascii_lowercase(), port.to_owned()))
}

/// A page to look at. Whether it is any good is up to the reader.
pub(super) fn is_page(url: &str) -> bool {
    is_fine(url) && !url.contains(['"', '\'', '<', '>', '`'])
}
