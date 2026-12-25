//! Submodules: what is there, getting them to the commit that the project
//! notes, and not taking them back by accident (DESIGN 5.66).

mod change;
mod turn;
mod view;
mod walk;

pub use change::{Updated, Wanted};
pub use turn::Turn;
pub use view::SubmoduleView;
pub use walk::{Walk, Way};
