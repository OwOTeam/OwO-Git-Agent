//! The one error type that leaves this crate.

use std::fmt;

pub type Result<T> = std::result::Result<T, EngineError>;

/// `code` is stable and translated by the interface. `detail` is the original
/// text, shown on request so that nothing is hidden from the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineError {
    pub code: &'static str,
    pub detail: String,
    /// Safe path suggestions kept separate even for names with commas or newlines.
    pub(crate) choices: Vec<String>,
}

impl EngineError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        EngineError {
            code,
            detail: detail.into(),
            choices: Vec::new(),
        }
    }

    /// For work beside the server that crashed or was stopped. The error of the task repeats the words of the crash, and
    /// these can hold what was being read just then, so they go neither to the interface nor into the log.
    pub fn broken(code: &'static str, error: &tokio::task::JoinError) -> Self {
        let what = if error.is_panic() {
            "crashed"
        } else {
            "was stopped"
        };
        EngineError::new(code, format!("the work {what}"))
    }

    /// For failures that have no cause worth showing.
    pub fn code(code: &'static str) -> Self {
        EngineError::new(code, "")
    }
}

impl fmt::Display for EngineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.detail.is_empty() {
            formatter.write_str(self.code)
        } else {
            write!(formatter, "{}: {}", self.code, self.detail)
        }
    }
}

impl std::error::Error for EngineError {}

impl From<std::io::Error> for EngineError {
    fn from(error: std::io::Error) -> Self {
        EngineError::new("io_failed", error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::EngineError;

    #[tokio::test]
    async fn the_words_of_a_crash_stay_out_of_the_error() {
        let read = String::from("what somebody wrote");
        let work = tokio::task::spawn_blocking(move || panic!("cannot read {read}"));
        let error = work.await.expect_err("it crashes");
        assert!(error.to_string().contains("somebody"));
        assert_eq!(
            EngineError::broken("io_failed", &error).to_string(),
            "io_failed: the work crashed"
        );
    }
}
