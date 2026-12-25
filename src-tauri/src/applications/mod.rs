//! Applications and their windows, independent of how Windows reports them.

mod catalog;
mod model;

pub use catalog::{build_snapshot, primary_action, reorder, PrimaryAction};
pub use model::{AppIdentity, DockApp, DockSnapshot, LaunchTarget, RunningWindow, WindowInfo};
