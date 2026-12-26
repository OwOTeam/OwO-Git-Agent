//! Everything that touches the outside world: `git` processes, files and
//! language models. The rules live in `owo-git-domain`; this crate feeds them.
//!
//! For Go readers: `async fn` returns a future that runs when awaited, a bit
//! like calling a function in a goroutine and waiting for it. `?` replaces
//! `if err != nil { return err }`.

pub mod agents;
pub mod ai;
pub mod archive;
pub mod chatgpt;
pub mod error;
pub mod follow;
pub mod git;
pub mod github;
pub mod gpg;
pub mod hidden;
pub mod hold;
mod journal;
mod keyed;
pub mod language;
pub mod ledger;
pub mod mcp;
pub mod measure;
mod one_thread;
pub mod packages;
mod pictures;
pub mod queue;
pub mod skills;
pub mod space;
pub mod speak;
pub mod store;
pub mod talks;
mod terminal;
mod transfer;
mod tree;
pub mod true_path;
pub mod update;
pub mod workspace;
pub mod zone;

pub use error::{EngineError, Result};
