//! Who may use the service (ADR-0004).
//!
//! Every program and every web page on this computer can reach a local port.
//! So each request needs a secret token, and must be addressed to and come
//! from this service itself.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use owo_git_engine::store::{Home, write_private};
use owo_git_engine::{EngineError, Result};

use crate::api::{ApiError, App};

const CODE_LIFETIME: Duration = Duration::from_secs(600);

pub struct Access {
    token: String,
    /// One-time codes. A link shows up in the process list and the browser
    /// history, so it must not contain the token itself.
    codes: Mutex<Vec<(String, Instant)>>,
}

impl Access {
    /// The token is kept, so that an open window still works after a restart.
    pub fn load(home: &Home) -> Result<Self> {
        let token = match read_token(home)? {
            Some(token) => token,
            None => {
                let token = random_hex()?;
                write_private(&home.data.join("token"), token.as_bytes())?;
                token
            }
        };
        Ok(Access {
            token,
            codes: Mutex::default(),
        })
    }

    pub fn link(&self, port: u16, project: Option<&str>) -> Result<String> {
        let code = random_hex()?;
        self.codes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((code.clone(), Instant::now() + CODE_LIFETIME));
        let project = project
            .map(|id| format!("&project={id}"))
            .unwrap_or_default();
        Ok(format!("http://127.0.0.1:{port}/#code={code}{project}"))
    }

    /// Exchanges a code for the token. Each code works once.
    pub fn redeem(&self, code: &str) -> Option<&str> {
        let mut codes = self.codes.lock().unwrap_or_else(PoisonError::into_inner);
        codes.retain(|(_, end)| *end > Instant::now());
        let index = codes.iter().position(|(known, _)| same(known, code))?;
        codes.remove(index);
        Some(&self.token)
    }

    pub fn accepts(&self, headers: &HeaderMap) -> bool {
        headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .is_some_and(|token| same(token, &self.token))
    }
}

pub fn read_token(home: &Home) -> Result<Option<String>> {
    match std::fs::read_to_string(home.data.join("token")) {
        Ok(token) if token.len() == 64 => Ok(Some(token)),
        Ok(_) => Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Lets only signed-in requests through to the API.
pub async fn require_token(State(app): State<App>, request: Request, next: Next) -> Response {
    if app.access.accepts(request.headers()) {
        next.run(request).await
    } else {
        ApiError(EngineError::code("signed_out")).into_response()
    }
}

/// Checks the address of every request and adds protective headers.
///
/// A web page can point its own domain at 127.0.0.1 to get around the
/// browser's rules. The `Host` header then still names that domain.
pub async fn check_address(State(app): State<App>, request: Request, next: Next) -> Response {
    if !is_for_us(request.headers(), app.port) {
        return ApiError(EngineError::code("foreign_address")).into_response();
    }
    let mut response = next.run(request).await;
    for (name, value) in [
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; \
             object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        ),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
    ] {
        response
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    response
}

fn is_for_us(headers: &HeaderMap, port: u16) -> bool {
    let ours = |address: &str| {
        ["127.0.0.1", "localhost", "[::1]"]
            .iter()
            .any(|host| address == format!("{host}:{port}"))
    };
    let text = |name| headers.get(name).map(|value: &HeaderValue| value.to_str());
    let host_ok = matches!(text(header::HOST), Some(Ok(host)) if ours(host));
    let origin_ok = match text(header::ORIGIN) {
        // Only requests from other places or with a body carry one.
        None => true,
        Some(Ok(origin)) => origin.strip_prefix("http://").is_some_and(ours),
        Some(Err(_)) => false,
    };
    host_ok && origin_ok
}

/// Takes the same time wherever the first difference is.
fn same(left: &str, right: &str) -> bool {
    left.len() == right.len()
        && left
            .bytes()
            .zip(right.bytes())
            .fold(0, |difference, (a, b)| difference | (a ^ b))
            == 0
}

pub fn random_hex() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes)
        .map_err(|error| EngineError::new("no_random", error.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_works_once_and_is_not_the_token() {
        let folder = tempfile::tempdir().unwrap();
        let home = Home::isolated_in(folder.path());
        let access = Access::load(&home).unwrap();
        let link = access.link(1, Some("abc")).unwrap();
        let code = link
            .split("code=")
            .nth(1)
            .unwrap()
            .split('&')
            .next()
            .unwrap();
        assert!(!link.contains(&access.token) && link.ends_with("&project=abc"));
        assert_eq!(access.redeem(code), Some(access.token.as_str()));
        assert_eq!(access.redeem(code), None);
        assert_eq!(access.redeem(""), None);
        assert_eq!(Access::load(&home).unwrap().token, access.token);
    }

    #[test]
    fn refuses_other_domains_and_pages() {
        let check = |host: &'static str, origin: Option<&'static str>| {
            let mut headers = HeaderMap::new();
            headers.insert(header::HOST, HeaderValue::from_static(host));
            if let Some(origin) = origin {
                headers.insert(header::ORIGIN, HeaderValue::from_static(origin));
            }
            is_for_us(&headers, 7421)
        };
        assert!(check("127.0.0.1:7421", None));
        assert!(check("localhost:7421", Some("http://localhost:7421")));
        assert!(!check("evil.example:7421", None));
        assert!(!check("127.0.0.1:7421", Some("https://evil.example")));
        assert!(!check("127.0.0.1:7421", Some("http://127.0.0.1:3000")));
        assert!(!check("127.0.0.1:7421", Some("null")));
    }
}
