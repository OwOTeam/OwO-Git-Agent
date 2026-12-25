//! Files of the program itself: project list, settings, keys.

mod files;
mod locate;
mod registry;
mod scan;
mod secrets;
mod sublime;
mod typed;

pub use files::{Home, read_json, write_json, write_private};
pub use locate::{Dropped, locate};
pub use registry::{Registry, new_entry};
pub(crate) use scan::is_generated;
pub use scan::scan_for_repositories;
pub use secrets::{KeyPlace, SecretStore};
pub use sublime::{sublime_merge_projects, sublime_session_exists};
pub use typed::typed_folder;
