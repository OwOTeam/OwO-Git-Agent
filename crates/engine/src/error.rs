//! The one error type that leaves this crate.

use std::fmt;

pub type Result<T> = std::result::Result<T, EngineError>;

/// `code` is stable and translated by the interface. `detail` is the original
/// text, shown on request so that nothing is hidden from the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineError {
    pub code: &'static str,
    pub detail: String,
}

impl EngineError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        EngineError {
            code,
            detail: detail.into(),
        }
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
