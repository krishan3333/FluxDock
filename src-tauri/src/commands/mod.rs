//! What the UI can ask for. Commands are thin: they validate and delegate.
//!
//! `async` on a synchronous function moves it off the main thread.

use std::thread;

use serde::Serialize;
use tauri::{ipc::Response, AppHandle, State};

use crate::{
    applications::{primary_action, DockSnapshot, PrimaryAction},
    dock::{window, DockState},
    events,
    island::{Island, IslandView, MediaAction, TimerAction},
    platform::{actions, hit_test::Region, icons, watcher::Watcher},
    settings::DockPreferences,
    tray,
    utils::Result,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialState {
    snapshot: DockSnapshot,
    preferences: DockPreferences,
    native_backdrop: bool,
}

#[tauri::command]
pub fn dock_state(state: State<DockState>) -> InitialState {
    InitialState {
        snapshot: state.snapshot(),
        preferences: state.preferences(),
        native_backdrop: state.has_native_backdrop(),
    }
}

#[tauri::command]
pub fn dock_ready(app: AppHandle) {
    log::info!("The dock is ready");
    window::change_visibility(&app, |visibility| visibility.ready = true);
}

#[tauri::command]
pub fn set_dock_regions(app: AppHandle, watcher: State<Watcher>, regions: Vec<Region>) {
    window::set_regions(&app, regions);
    watcher.check_pointer();
}

/// Returns PNG bytes rather than JSON.
#[tauri::command(async)]
pub fn app_icon(state: State<DockState>, id: String) -> Result<Response> {
    let target = state.identity(&id)?.target;
    Ok(Response::new(icons::icon_png(&target)?))
}

/// Launches, focuses, minimises or cycles, depending on the application.
#[tauri::command(async)]
pub fn activate_app(state: State<DockState>, id: String) -> Result<()> {
    match primary_action(&state.app(&id)?) {
        PrimaryAction::Launch => start(&state, &id),
        PrimaryAction::Activate(handle) => actions::focus(handle),
        PrimaryAction::Minimize(handle) => actions::minimize(handle),
    }
}

#[tauri::command(async)]
pub fn launch_app(state: State<DockState>, id: String) -> Result<()> {
    start(&state, &id)
}

/// Uses its own thread because an administrator prompt can block for minutes.
fn start(state: &DockState, id: &str) -> Result<()> {
    let app = state.identity(id)?;
    let launch = thread::Builder::new()
        .name("launcher".into())
        .spawn(move || {
            actions::launch(&app.target)
                .inspect_err(|error| log::warn!("Could not start {}: {error}", app.id))
        })?;
    launch.join().unwrap_or(Ok(()))
}

#[tauri::command(async)]
pub fn close_app(state: State<DockState>, id: String) -> Result<()> {
    let app = state.app(&id)?;
    app.windows
        .iter()
        .try_for_each(|window| actions::close(window.handle))
}

#[tauri::command(async)]
pub fn focus_window(state: State<DockState>, handle: i64) -> Result<()> {
    state.check_window(handle)?;
    actions::focus(handle)
}

#[tauri::command(async)]
pub fn close_window(state: State<DockState>, handle: i64) -> Result<()> {
    state.check_window(handle)?;
    actions::close(handle)
}

#[tauri::command(async)]
pub fn set_pinned(app: AppHandle, state: State<DockState>, id: String, pinned: bool) -> Result<()> {
    state.set_pinned(&app, &id, pinned)
}

#[tauri::command(async)]
pub fn reorder_pins(app: AppHandle, state: State<DockState>, ids: Vec<String>) -> Result<()> {
    state.reorder_pins(&app, &ids)
}

#[tauri::command(async)]
pub fn set_preferences(app: AppHandle, preferences: DockPreferences) -> Result<()> {
    apply_preferences(&app, preferences)
}

/// Shared by the dock's menu and the tray.
pub fn apply_preferences(app: &AppHandle, preferences: DockPreferences) -> Result<()> {
    use tauri::Manager;
    app.state::<DockState>().set_preferences(app, preferences)?;
    window::set_always_on_top(app, preferences.always_on_top);
    tray::sync(app, preferences);
    Ok(())
}

#[tauri::command]
pub fn island_state(island: State<Island>) -> IslandView {
    island.view()
}

/// Returns the picture's own bytes; empty when there is none.
#[tauri::command]
pub fn media_artwork(island: State<Island>) -> Response {
    Response::new(
        island
            .artwork()
            .map_or_else(Vec::new, |bytes| bytes.to_vec()),
    )
}

#[tauri::command]
pub fn control_media(island: State<Island>, action: MediaAction) {
    island.media.act(action);
}

#[tauri::command]
pub fn set_volume(island: State<Island>, level: u8) {
    island.audio.set_volume(level);
}

#[tauri::command]
pub fn set_muted(island: State<Island>, muted: bool) {
    island.audio.set_muted(muted);
}

#[tauri::command]
pub fn set_metering(island: State<Island>, on: bool) {
    island.audio.set_metering(on);
}

#[tauri::command]
pub fn control_timer(app: AppHandle, island: State<Island>, action: TimerAction) {
    events::timer(&app, island.timer.apply(action));
}

#[tauri::command]
pub fn restart_app(app: AppHandle) {
    log::info!("Restarting");
    app.request_restart();
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}
