//! Files of the program itself: project list, settings, keys.

mod files;
mod keyring;
mod locate;
mod more;
mod registry;
mod scan;
mod secrets;
mod sublime;
mod typed;

pub use files::{Home, read_json, write_json, write_private};
pub use keyring::{Answer, Keyring, Refusal};
pub use locate::{Dropped, locate};
pub use more::{
    MoreOfTask, read_settings, second, second_of_record as second_of_task, write_second,
    write_settings,
};
pub(crate) use more::{
    PlanTier, read_plans, read_terminal_shell, second_of_record as second_of_chat, write_plan_tier,
    write_plans, write_terminal_shell,
};
pub use registry::{Registry, new_entry};
pub use scan::{is_repository, scan_for_repositories};
pub use secrets::{KeyPlace, SecretStore, UNREADABLE};
pub use sublime::{SublimeProjects, sublime_merge_projects, sublime_session_exists};
pub use typed::typed_folder;
