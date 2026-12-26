use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::LauncherApp;

/// How an application is started.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "value")]
pub enum LaunchTarget {
    /// An entry in the shell's Applications folder (Store and web apps).
    AppUserModelId(String),
    Executable(PathBuf),
}

/// What makes an application the same one across windows and restarts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppIdentity {
    pub id: String,
    pub name: String,
    pub target: LaunchTarget,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    /// Window handles fit in 32 bits, so this is exact in JavaScript.
    pub handle: i64,
    pub title: String,
    pub minimized: bool,
    pub active: bool,
    /// It asked for the user while something else was active.
    pub attention: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningWindow {
    pub app: AppIdentity,
    pub window: WindowInfo,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockApp {
    /// The application's identifier; one icon per window appends `|handle`.
    pub id: String,
    pub name: String,
    pub pinned: bool,
    pub active: bool,
    pub attention: bool,
    /// Most recently used first.
    pub windows: Vec<WindowInfo>,
}

/// Everything the dock draws. The icons are in the order they stand in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockSnapshot {
    pub apps: Vec<DockApp>,
    /// Applications the user removed from the dock, by name.
    pub hidden: Vec<LauncherApp>,
}
