//! The types with which version 1.0.0 reads its files, copied from its tag. It
//! refuses what it does not know, and a failed update goes back to it. They must
//! never follow the current ones: a test that only passes with a change in here
//! has found a file that 1.0.0 cannot open.

pub mod board;
pub mod found;
pub mod services;
pub mod settings;
pub mod talk;
pub mod work;

use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File<T> {
    pub schema_version: u32,
    pub content: T,
}
