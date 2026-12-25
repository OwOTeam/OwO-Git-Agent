//! Addresses in `.gitmodules`. Git can be told to start a program with one, so
//! only four kinds are allowed, and each is shown in full before any contact.

use serde::Serialize;

use super::Problem;

/// The same kinds for `GIT_ALLOW_PROTOCOL`, whatever the settings say.
pub const PROTOCOLS: &str = "https:ssh:http:git";

/// Where a submodule comes from, as the user sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Address {
    /// What is really contacted. Without a password.
    pub url: String,
    pub host: String,
    /// Nobody else can read or change what comes from there.
    pub encrypted: bool,
}

/// Turns `../lib.git` into a complete address the way Git does. `remote` is the
/// address of the project.
pub fn resolve(url: &str, remote: Option<&str>) -> Result<String, Problem> {
    if !url.starts_with("./") && !url.starts_with("../") {
        return Ok(url.to_owned());
    }
    let mut base = remote.ok_or(Problem::NoRemote)?;
    base = base.strip_suffix('/').unwrap_or(base);
    let mut rest = url;
    let mut between = '/';
    loop {
        if let Some(after) = rest.strip_prefix("../") {
            rest = after;
            // `git@host:lib.git` has no slash in front of its last part.
            let at = base.rfind('/').or_else(|| {
                between = ':';
                base.rfind(':')
            });
            base = &base[..at.ok_or(Problem::Incomplete)?];
        } else if let Some(after) = rest.strip_prefix("./") {
            rest = after;
        } else {
            break;
        }
    }
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    Ok(format!("{base}{between}{rest}"))
}

/// Checks a complete address and takes it apart.
pub fn read_address(url: &str) -> Result<Address, Problem> {
    let lower = url.to_ascii_lowercase();
    // A line break that is written as a code comes back later.
    let hidden = ["%0a", "%0d", "%00"]
        .iter()
        .any(|code| lower.contains(code));
    if url.is_empty() || url.starts_with('-') || url.contains(char::is_control) || hidden {
        return Err(Problem::Odd);
    }
    // `ext::sh -c …` starts `git-remote-ext`, and other names other programs.
    // In `ssh://[::1]/x`, it is only a number.
    let outside = url.split_once('[').map_or(url, |(before, _)| before);
    if outside.contains("::") {
        return Err(Problem::Program);
    }
    let (encrypted, place, path) = match url.split_once("://") {
        Some((scheme, rest)) => {
            let encrypted = match scheme {
                "https" | "ssh" => true,
                "http" | "git" => false,
                "file" => return Err(Problem::Local),
                _ => return Err(Problem::Kind),
            };
            let (place, path) = rest.split_once('/').ok_or(Problem::Incomplete)?;
            (encrypted, place, path)
        }
        None if is_local(url) => return Err(Problem::Local),
        None if url.contains('[') => return Err(Problem::Kind),
        // `git@host:path`, which is short for SSH.
        None => {
            let (place, path) = url.split_once(':').ok_or(Problem::Local)?;
            // What is left of `https://…` after too many `../`.
            if ["https", "http", "ssh", "git", "file"].contains(&place) {
                return Err(Problem::Incomplete);
            }
            (true, place, path)
        }
    };
    let user_ends = place.rfind('@').map_or(0, |at| at + 1);
    let host = host_of(&place[user_ends..]);
    if place.starts_with('-') || host.starts_with('-') {
        return Err(Problem::Program);
    }
    if host.is_empty() || host == "." || path.trim_matches('/').is_empty() {
        return Err(Problem::Incomplete);
    }
    // Letters of other alphabets can look like those of a known host.
    let plain = |c: char| c.is_ascii_alphanumeric() || ".-_[]:".contains(c);
    if !host.chars().all(plain) || url.contains(char::is_whitespace) {
        return Err(Problem::Odd);
    }
    Ok(Address {
        url: crate::remote::without_password(url).0,
        host: host.to_ascii_lowercase(),
        encrypted,
    })
}

/// Whether both lead to the same place. The name of a user in front makes no
/// difference for a website.
pub fn is_same(one: &str, other: &str) -> bool {
    let short = |url: &str| match url.split_once("://") {
        Some((scheme, rest)) if scheme.starts_with("http") => {
            let end = rest.find('/').unwrap_or(rest.len());
            let from = rest[..end].rfind('@').map_or(0, |at| at + 1);
            format!("{scheme}://{}", &rest[from..])
        }
        _ => url.to_owned(),
    };
    short(one) == short(other)
}

/// Without the port.
fn host_of(place: &str) -> &str {
    if place.starts_with('[') {
        return place.split_inclusive(']').next().unwrap_or(place);
    }
    place.split(':').next().unwrap_or(place)
}

/// A path, as Git decides it: nothing with a colon before the first slash. A
/// single letter in front of the colon is a disk of Windows.
fn is_local(url: &str) -> bool {
    let before = url.split(['/', '\\']).next().unwrap_or_default();
    match before.split_once(':') {
        None => true,
        Some((disk, _)) => disk.len() == 1 && disk.starts_with(|c: char| c.is_ascii_alphabetic()),
    }
}
