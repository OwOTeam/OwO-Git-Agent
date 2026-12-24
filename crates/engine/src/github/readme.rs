//! What GitHub shows on the first page of a repository, and the pictures in it.

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use reqwest::Method;
use reqwest::header::{ACCEPT, HeaderMap, HeaderValue};
use serde::Serialize;

use super::{GitHub, Place, text};
use crate::error::{EngineError, Result};

/// A picture in a text, not a film.
const MAX_BYTES: u64 = 20_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Readme {
    /// GitHub also finds it in `docs` and `.github`.
    pub path: String,
    pub text: String,
}

impl GitHub {
    /// `None` if the repository has none.
    pub async fn readme(&self, place: &Place) -> Result<Option<Readme>> {
        let request = self.at(Method::GET, place, "/readme");
        let found = match self.read(request).await {
            Err(error) if error.code == "github_not_found" => return Ok(None),
            found => found?,
        };
        // Broken into lines, as in a mail.
        let mut content = text(&found["content"]);
        content.retain(|letter| !letter.is_ascii_whitespace());
        let bytes = BASE64_STANDARD
            .decode(content)
            .map_err(|error| EngineError::new("github_failed", error.to_string()))?;
        Ok(Some(Readme {
            path: text(&found["path"]),
            text: String::from_utf8_lossy(&bytes).into_owned(),
        }))
    }

    /// The bytes of a file on the default branch.
    pub async fn file(&self, place: &Place, path: &str) -> Result<Vec<u8>> {
        // The address of the picture was written by somebody else. It must not
        // lead to another part of the interface, which gets the token as well.
        let bad = |part: &str| matches!(part, "" | "." | "..");
        if path.split('/').any(bad) {
            return Err(EngineError::new("bad_path", path));
        }
        let parts: Vec<String> = path.split('/').map(encode).collect();
        let raw = HeaderValue::from_static("application/vnd.github.raw+json");
        let request = self
            .at(
                Method::GET,
                place,
                &format!("/contents/{}", parts.join("/")),
            )
            .headers(HeaderMap::from_iter([(ACCEPT, raw)]));
        let mut response = self.send(request).await?;
        let mut bytes = Vec::new();
        while let Some(piece) = response.chunk().await.map_err(super::connection_error)? {
            bytes.extend_from_slice(&piece);
            if bytes.len() as u64 > MAX_BYTES {
                return Err(EngineError::new("too_large", path));
            }
        }
        Ok(bytes)
    }
}

/// Everything that means something in an address, also `?`, `#` and `%`.
fn encode(part: &str) -> String {
    let mut encoded = String::new();
    for byte in part.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}
