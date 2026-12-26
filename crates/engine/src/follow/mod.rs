//! Hearing of the steps of agents that the user has started elsewhere
//! (ADR-0060): what their hooks say, the entry in their settings, and how the
//! program of the hook finds this service.

mod ear;
mod entry;
mod event;
mod news;
mod tell;

pub use ear::Ear;
pub(crate) use entry::hold::VERB as HOLD;
pub(crate) use entry::{Hook, Purpose, entries, file_of, look, refuse, set};
pub use entry::{HookState, HookView};
pub use event::step;
pub(crate) use news::News;
pub use news::NewsView;
pub use tell::answer_hook;
pub(crate) use tell::{agent_named, now};
