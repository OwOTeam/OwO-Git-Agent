//! What GitHub itself does against secrets in a repository.

use reqwest::Method;
use serde::Serialize;
use serde_json::Value;

use super::{GitHub, Place};
use crate::error::Result;

/// What GitHub does by itself. None where it does not tell this account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Protection {
    pub private: bool,
    pub scanning: Option<bool>,
    pub push_protection: Option<bool>,
    /// Where the owner can change it.
    pub settings: String,
}

impl GitHub {
    /// Only owners and administrators get to know the two settings.
    pub async fn protection(&self, place: &Place) -> Result<Protection> {
        let answer = self.read(self.at(Method::GET, place, "")).await?;
        let is_on = |name: &str| -> Option<bool> {
            let status = answer["security_and_analysis"][name]["status"].as_str();
            status.map(|status| status == "enabled")
        };
        Ok(Protection {
            private: answer["private"] != Value::Bool(false),
            scanning: is_on("secret_scanning"),
            push_protection: is_on("secret_scanning_push_protection"),
            settings: format!(
                "https://github.com/{}/{}/settings/security_analysis",
                place.0, place.1
            ),
        })
    }
}
