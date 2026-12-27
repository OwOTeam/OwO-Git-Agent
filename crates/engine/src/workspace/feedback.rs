//! Feedback goes only to the same repository as the star.

use owo_git_domain::feedback::{self, Draft, Invalid, Issue, Platform};

use super::{Workspace, github::own_place};
use crate::error::{EngineError, Result};
use crate::update::REPOSITORY;

const SYSTEM: &str = if cfg!(target_os = "linux") {
    "Linux"
} else if cfg!(target_os = "windows") {
    "Windows"
} else if cfg!(target_os = "macos") {
    "macOS"
} else {
    std::env::consts::OS
};

pub const FEEDBACK_PLATFORM: Platform = Platform {
    system: SYSTEM,
    arch: std::env::consts::ARCH,
};

pub fn preview_feedback(draft: &Draft) -> Result<Issue> {
    feedback::prepare(draft, FEEDBACK_PLATFORM).map_err(|error| {
        let detail = match error {
            Invalid::Required(field) => format!("required:{field}"),
            Invalid::TooLong(field, over) => format!("long:{field}:{over}"),
            Invalid::Secret(field) => format!("secret:{field}"),
            Invalid::Input => return EngineError::code("bad_request"),
        };
        EngineError::new("bad_request", detail)
    })
}

impl Workspace {
    pub async fn publish_feedback(&self, draft: &Draft, login: &str) -> Result<String> {
        let issue = preview_feedback(draft)?;
        let github = self.feedback_client().await?;
        let account = github
            .account()
            .await
            .map_err(|error| EngineError::code(error.code))?;
        if login.is_empty() || !account.login.eq_ignore_ascii_case(login) {
            return Err(EngineError::code("github_token_rejected"));
        }
        let number = github.create_feedback(&own_place(), &issue).await?;
        Ok(format!("https://github.com/{REPOSITORY}/issues/{number}"))
    }
}
