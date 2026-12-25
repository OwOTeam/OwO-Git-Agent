//! Hearing of the steps of agents that the user has started elsewhere
//! (ADR-0060): what their hooks say, the entry in their settings, and how the
//! program of the hook finds this service.

mod ear;
mod entry;
mod event;

pub use ear::Ear;
pub use entry::{HookState, HookView};
pub(crate) use entry::{look, set};
pub use event::step;
