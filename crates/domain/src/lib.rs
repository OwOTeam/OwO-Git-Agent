//! Pure rules of OwO! Git Agent.
//!
//! Nothing here reads a file, starts a process or opens a connection, so every
//! rule can be tested with plain strings. For Go readers: think of this crate
//! as an `internal/domain` package that imports only the standard library.

pub mod advice;
pub mod blame;
pub mod board;
pub mod codes;
pub mod conflict;
pub mod contributors;
pub mod credit;
pub mod diff;
pub mod edit;
pub mod failure;
pub mod history;
pub mod labels;
pub mod logo;
pub mod model;
pub mod prices;
pub mod prompt;
pub mod quota;
pub mod redact;
pub mod reflog;
pub mod release;
pub mod remote;
pub mod signature;
pub mod signing_key;
pub mod skill;
pub mod status;
pub mod storage;
pub mod tidy;
pub mod time;
pub mod usage;
pub mod wiki;
pub mod workflow;
