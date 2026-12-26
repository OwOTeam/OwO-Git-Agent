//! Whether the user has given a repository a star, and giving or taking it back.

use reqwest::Method;
use reqwest::header::CONTENT_LENGTH;

use super::{GitHub, Place};
use crate::error::{EngineError, Result};

impl GitHub {
    pub async fn has_star(&self, place: &Place) -> Result<bool> {
        match self.send(self.starred(Method::GET, place)).await {
            Ok(_) => Ok(true),
            // That is how GitHub says no.
            Err(error) if error.code == "github_not_found" => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Doing it twice changes nothing.
    pub async fn set_star(&self, place: &Place, on: bool) -> Result<()> {
        let method = if on { Method::PUT } else { Method::DELETE };
        // GitHub asks for this header here, although there is no body.
        let request = self.starred(method, place).header(CONTENT_LENGTH, 0);
        match self.send(request).await {
            Ok(_) => Ok(()),
            // Tokens that may not do it are told that there is nothing.
            Err(error) if error.code == "github_not_found" => {
                Err(EngineError::new("github_refused", error.detail))
            }
            Err(error) => Err(error),
        }
    }

    fn starred(&self, method: Method, (owner, name): &Place) -> reqwest::RequestBuilder {
        self.request(method, &format!("/user/starred/{owner}/{name}"))
    }
}
