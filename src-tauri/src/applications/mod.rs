//! Applications and their windows, independent of how Windows reports them.

mod catalog;
mod library;
mod model;

pub use catalog::{
    application_id, build_snapshot, primary_action, reorder, Arrangement, PrimaryAction,
};
pub use library::{is_worth_listing, remember, LauncherApp, Library};
pub use model::{AppIdentity, DockApp, DockSnapshot, LaunchTarget, RunningWindow, WindowInfo};
