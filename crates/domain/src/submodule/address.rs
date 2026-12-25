//! Addresses in `.gitmodules`. Git can be told to start a program with one, so
//! only four kinds are allowed, and each is shown in full before any contact.

use serde::Serialize;

use super::Problem;
use crate::address::{is_local, split, without_password};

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
    let encrypted = match url.split_once("://") {
        Some(("https" | "ssh", _)) => true,
        Some(("http" | "git", _)) => false,
        Some(("file", _)) => return Err(Problem::Local),
        Some(_) => return Err(Problem::Kind),
        None if is_local(url) => return Err(Problem::Local),
        None if url.contains('[') => return Err(Problem::Kind),
        // `git@host:path`, which is short for SSH.
        None => true,
    };
    let parts = split(url).ok_or(Problem::Local)?;
    let short = parts.scheme.is_none();
    // What is left of `https://…` after too many `../`.
    if short && ["https", "http", "ssh", "git", "file"].contains(&parts.host) {
        return Err(Problem::Incomplete);
    }
    if parts.host.starts_with('-') || parts.user.is_some_and(|user| user.starts_with('-')) {
        return Err(Problem::Program);
    }
    if matches!(parts.host, "" | ".") || parts.path.trim_matches('/').is_empty() {
        return Err(Problem::Incomplete);
    }
    if !parts.clear || url.contains(char::is_whitespace) {
        return Err(Problem::Odd);
    }
    Ok(Address {
        url: without_password(url).0,
        host: parts.host.to_ascii_lowercase(),
        encrypted,
    })
}

/// Whether both lead to the same place. The name of a user in front makes no
/// difference for a website.
pub fn is_same(one: &str, other: &str) -> bool {
    let short = |url: &str| match split(url) {
        Some(parts) if parts.clear => match parts.scheme {
            Some(scheme) if scheme.starts_with("http") => {
                let from = parts.user.map_or(0, |user| user.len() + 1);
                format!("{scheme}://{}", &url[scheme.len() + 3 + from..])
            }
            _ => url.to_owned(),
        },
        _ => url.to_owned(),
    };
    short(one) == short(other)
}
