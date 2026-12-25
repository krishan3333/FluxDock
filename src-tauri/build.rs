/// Every command the UI may call. Listing them here makes Tauri deny anything
/// that is not also granted in `capabilities/dock.json`.
const COMMANDS: &[&str] = &[
    "dock_state",
    "dock_ready",
    "set_dock_regions",
    "app_icon",
    "activate_app",
    "launch_app",
    "close_app",
    "focus_window",
    "close_window",
    "set_pinned",
    "reorder_pins",
    "set_preferences",
    "island_state",
    "media_artwork",
    "control_media",
    "set_volume",
    "set_muted",
    "set_metering",
    "control_timer",
    "restart_app",
    "quit_app",
];

fn main() {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("failed to run the Tauri build script");
}
