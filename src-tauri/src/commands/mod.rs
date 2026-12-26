//! What the UI can ask for. Commands are thin: they validate and delegate.
//!
//! `async` on a synchronous function moves it off the main thread.

use std::{
    sync::{atomic::Ordering, PoisonError},
    thread,
};

use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{ipc::Response, AppHandle, Manager, State};

use crate::{
    applications::{primary_action, DockSnapshot, LaunchTarget, LauncherApp, PrimaryAction},
    dock::{refresh_surroundings, window, DockState, PreferenceSnapshot, Surroundings},
    events::{self, DisplayView},
    island::{Island, IslandView, MediaAction, TimerAction},
    platform::{
        actions::{self, SystemPage},
        hit_test::Region,
        icon_worker, notify_area, power, startup,
        thumbnails::{self, Preview, SourceSize},
        user,
        watcher::Watcher,
        wifi,
    },
    settings::{self, DockPreferences},
    system::{
        self, BatteryDetails, RadioName, Radios, System, SystemView, TrayApp, TrayClick,
        WifiNetwork,
    },
    tray,
    utils::{logger, Error, Result},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialState {
    snapshot: DockSnapshot,
    #[serde(flatten)]
    preferences: PreferenceSnapshot,
    native_backdrop: bool,
    surroundings: Surroundings,
    displays: Vec<DisplayView>,
}

/// Read by both windows.
#[tauri::command(async)]
pub fn dock_state(state: State<DockState>) -> InitialState {
    let preferences = state
        .changing
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .snapshot(state.preferences());
    InitialState {
        snapshot: state.snapshot(),
        preferences,
        native_backdrop: state.has_native_backdrop(),
        surroundings: state.look_around(false).0,
        displays: events::display_list(&state),
    }
}

#[tauri::command]
pub fn dock_ready(app: AppHandle) {
    log::info!("The dock is ready");
    window::change_visibility(&app, |visibility| visibility.ready = true);
}

#[tauri::command]
pub fn set_dock_regions(
    app: AppHandle,
    watcher: State<Watcher>,
    regions: Vec<Region>,
    near: Option<Region>,
) {
    window::set_regions(&app, regions, near);
    watcher.check_pointer();
}

/// Returns PNG bytes rather than JSON.
#[tauri::command(async)]
pub fn app_icon(state: State<DockState>, system: State<System>, id: String) -> Result<Response> {
    if let Some(picture) = notify_area::picture(&id) {
        return Ok(Response::new(picture?));
    }
    let target = state
        .identity(&id)
        .or_else(|_| system.tray_app(&id))?
        .target;
    Ok(Response::new(icon_worker::icon_png(&target)?))
}

/// Launches, focuses, minimises or cycles, depending on the application.
#[tauri::command(async)]
pub fn activate_app(
    app: AppHandle,
    state: State<DockState>,
    watcher: State<Watcher>,
    id: String,
) -> Result<()> {
    match primary_action(&state.app(&id)?) {
        PrimaryAction::Launch => start(&app, &state, &id, false),
        PrimaryAction::Activate(handle) => bring_forward(*watcher, handle),
        PrimaryAction::Minimize(handle) => actions::minimize(handle),
    }
}

fn bring_forward(watcher: Watcher, handle: i64) -> Result<()> {
    let result = actions::focus(handle);
    watcher.check_foreground();
    result
}

#[tauri::command(async)]
pub fn launch_app(
    app: AppHandle,
    state: State<DockState>,
    id: String,
    elevated: bool,
) -> Result<()> {
    start(&app, &state, &id, elevated)
}

/// Uses its own thread because an administrator prompt can block for minutes.
fn start(app: &AppHandle, state: &DockState, id: &str, elevated: bool) -> Result<()> {
    launch(id, state.identity(id)?.target, elevated)?;
    state.launched(app, id)
}

fn launch(id: &str, target: LaunchTarget, elevated: bool) -> Result<()> {
    let name = id.to_owned();
    let launch = thread::Builder::new()
        .name("launcher".into())
        .spawn(move || {
            actions::launch(&target, elevated)
                .inspect_err(|error| log::warn!("Could not start {name}: {error}"))
        })?;
    launch.join().unwrap_or(Ok(()))
}

/// Programs that use the notification area, running ones first.
#[tauri::command(async)]
pub fn tray_apps(system: State<System>) -> Result<Vec<TrayApp>> {
    system.tray_apps()
}

/// Brings a program's window forward, or starts it. Most programs that already
/// run answer that by showing themselves.
#[tauri::command(async)]
pub fn open_tray_app(
    state: State<DockState>,
    system: State<System>,
    watcher: State<Watcher>,
    id: String,
) -> Result<()> {
    let target = system.tray_app(&id)?.target;
    let open = state.app(&id).ok();
    match open.as_ref().and_then(|app| app.windows.first()) {
        Some(window) => bring_forward(*watcher, window.handle),
        None => launch(&id, target, false),
    }
}

/// Clicks a program's own icon, which opens its own menu or window.
#[tauri::command(async)]
pub fn click_tray_icon(id: String, click: TrayClick) -> Result<()> {
    notify_area::click(&id, click)
}

/// For programs whose own menu cannot be reached.
#[tauri::command(async)]
pub fn end_tray_app(system: State<System>, id: String) -> Result<()> {
    system.end_tray_app(&id)
}

#[tauri::command(async)]
pub fn close_app(state: State<DockState>, id: String) -> Result<()> {
    let app = state.app(&id)?;
    app.windows
        .iter()
        .try_for_each(|window| actions::close(window.handle))
}

#[tauri::command(async)]
pub fn focus_window(state: State<DockState>, watcher: State<Watcher>, handle: i64) -> Result<()> {
    state.check_window(handle)?;
    bring_forward(*watcher, handle)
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
pub fn reorder_apps(app: AppHandle, state: State<DockState>, ids: Vec<String>) -> Result<()> {
    state.reorder_apps(&app, &ids)
}

#[tauri::command(async)]
pub fn set_excluded(
    app: AppHandle,
    state: State<DockState>,
    id: String,
    excluded: bool,
) -> Result<()> {
    state.set_excluded(&app, &id, excluded)
}

/// Changes the named fields only.
#[tauri::command(async)]
pub fn set_preferences(
    app: AppHandle,
    change: Map<String, Value>,
    revision: u64,
) -> Result<PreferenceSnapshot> {
    change_preferences(&app, ChangeSource::Window(revision), |preferences| {
        Ok(preferences.with(change)?)
    })
}

#[tauri::command(async)]
pub fn reset_preferences(app: AppHandle) -> Result<PreferenceSnapshot> {
    change_preferences(&app, ChangeSource::Reset, |_| {
        startup::set_enabled(false)?;
        Ok(DockPreferences::default())
    })
}

pub enum ChangeSource {
    Window(u64),
    Tray,
    Reset,
}

pub fn change_preferences(
    app: &AppHandle,
    source: ChangeSource,
    edit: impl FnOnce(&DockPreferences) -> Result<DockPreferences>,
) -> Result<PreferenceSnapshot> {
    let state = app.state::<DockState>();
    let mut version = state
        .changing
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let old = state.preferences();
    if matches!(source, ChangeSource::Window(revision) if !version.accepts(revision)) {
        return Ok(version.snapshot(old));
    }
    let reset = matches!(source, ChangeSource::Reset);
    let mut new = edit(&old)?;
    let save = |preferences: &DockPreferences| state.set_preferences(app, preferences.clone());
    if new.launcher_shortcut != old.launcher_shortcut {
        let shortcut = new.launcher_shortcut.parse()?;
        match app
            .state::<Watcher>()
            .with_shortcut(shortcut, || save(&new))
        {
            Ok(()) => state.shortcut_ready.store(true, Ordering::Relaxed),
            // Keep the existing binding if another app has the default.
            Err(Error::ShortcutTaken) if reset => {
                new.launcher_shortcut.clone_from(&old.launcher_shortcut);
                save(&new)?;
            }
            Err(error) => return Err(error),
        }
    } else {
        save(&new)?;
    }
    version.advance(reset);
    let snapshot = version.snapshot(new.clone());
    events::preferences(app, &snapshot);

    if new.always_on_top != old.always_on_top {
        window::set_always_on_top(app, new.always_on_top);
        tray::sync(app, new.always_on_top);
    }
    if new.tray != old.tray {
        notify_area::set_active(new.tray);
    }
    if new.hide_in_fullscreen != old.hide_in_fullscreen {
        let over_fullscreen = !new.hide_in_fullscreen;
        window::change_visibility(app, move |visibility| {
            visibility.over_fullscreen = over_fullscreen;
        });
    }
    if new.uses_blur() != old.uses_blur() {
        window::refresh_backdrop(app);
    }
    if new.display != old.display {
        window::refresh_screen(app);
    }
    if new.needs_wallpaper() != old.needs_wallpaper()
        || (new.display, new.theme, new.accent_source)
            != (old.display, old.theme, old.accent_source)
    {
        refresh_surroundings(app);
    }
    Ok(snapshot)
}

/// Lets the user rearrange the dock.
#[tauri::command]
pub fn edit_dock(app: AppHandle) {
    events::edit(&app);
}

#[tauri::command]
pub fn open_settings(app: AppHandle) {
    settings::window::open(&app);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    launch_on_startup: bool,
    version: String,
}

#[tauri::command(async)]
pub fn settings_state(app: AppHandle) -> SettingsView {
    SettingsView {
        launch_on_startup: startup::is_enabled(),
        version: app.package_info().version.to_string(),
    }
}

/// The settings page has drawn itself.
#[tauri::command(async)]
pub fn settings_ready(app: AppHandle) {
    settings::window::reveal(&app);
}

#[tauri::command(async)]
pub fn set_launch_on_startup(enabled: bool) -> Result<()> {
    startup::set_enabled(enabled)
}

#[tauri::command(async)]
pub fn open_log(app: AppHandle) -> Result<()> {
    actions::open_file(&logger::path(&app.path().app_log_dir()?))
}

/// The preview size of each window, or `null` where there is none.
#[tauri::command(async)]
pub fn preview_sizes(state: State<DockState>, handles: Vec<i64>) -> Vec<Option<SourceSize>> {
    let size = |handle: i64| {
        state.check_window(handle).ok()?;
        thumbnails::source_size(state.regions.window()?, handle)
    };
    handles.into_iter().map(size).collect()
}

/// Shows live previews at these places; an empty list hides them.
#[tauri::command]
pub fn show_previews(app: AppHandle, state: State<DockState>, mut previews: Vec<Preview>) {
    previews.retain(|preview| state.check_window(preview.handle).is_ok());
    window::show_previews(&app, previews);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherView {
    apps: Vec<LauncherApp>,
    /// Identifiers, latest first.
    recent: Vec<String>,
    user_name: String,
    /// False while another program holds the global shortcut.
    shortcut_ready: bool,
}

/// Answers from memory when it can. A newer list follows as an event.
#[tauri::command(async)]
pub fn launcher_state(app: AppHandle, state: State<DockState>) -> Result<LauncherView> {
    let (mut apps, recent) = state.installed();
    if apps.is_empty() {
        state.refresh_library(&app)?;
        apps = state.installed().0;
    } else {
        thread::spawn(move || {
            if let Err(error) = app.state::<DockState>().refresh_library(&app) {
                log::warn!("Could not list the installed applications: {error}");
            }
        });
    }
    Ok(LauncherView {
        apps,
        recent,
        user_name: user::display_name(),
        shortcut_ready: state.shortcut_ready.load(Ordering::Relaxed),
    })
}

/// Returns the picture's own bytes; empty when there is none.
#[tauri::command(async)]
pub fn user_picture() -> Response {
    Response::new(user::picture().unwrap_or_default())
}

#[tauri::command]
pub fn take_focus(app: AppHandle) {
    window::take_focus(&app);
}

#[tauri::command]
pub fn release_focus(app: AppHandle, give_back: bool) {
    window::release_focus(&app, give_back);
}

/// Minimises everything, or brings it all back.
#[tauri::command(async)]
pub fn show_desktop() -> Result<()> {
    actions::show_desktop()
}

#[tauri::command(async)]
pub fn open_page(page: SystemPage) -> Result<()> {
    actions::open_page(page)
}

#[tauri::command(async)]
pub fn system_state(system: State<System>) -> SystemView {
    system.view()
}

#[tauri::command]
pub fn set_monitoring(watcher: State<Watcher>, on: bool) {
    watcher.set_monitoring(on);
}

/// Signal strength changes without notice, so the widget asks now and then.
#[tauri::command(async)]
pub fn refresh_network(app: AppHandle) {
    system::refresh_network(&app);
}

/// `null` when Windows does not let programs see them.
#[tauri::command(async)]
pub fn wifi_networks(scan: bool) -> Result<Option<Vec<WifiNetwork>>> {
    wifi::networks(scan)
}

#[tauri::command(async)]
pub fn connect_wifi(name: String) -> Result<()> {
    wifi::connect(&name)
}

#[tauri::command(async)]
pub fn radios() -> Result<Radios> {
    wifi::radios()
}

#[tauri::command(async)]
pub fn switch_radio(name: RadioName, on: bool) -> Result<()> {
    wifi::switch_radio(name, on)
}

#[tauri::command(async)]
pub fn battery_details() -> Option<BatteryDetails> {
    power::battery_details()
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
