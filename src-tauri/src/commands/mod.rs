//! What the UI can ask for. Commands are thin: they validate and delegate.
//!
//! `async` on a synchronous function moves it off the main thread.

use std::{
    sync::{atomic::Ordering, mpsc, PoisonError},
    thread,
};

use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{ipc::Response, AppHandle, Manager, State};

use crate::{
    activity,
    applications::{primary_action, DockSnapshot, LaunchTarget, LauncherApp, PrimaryAction},
    calendar,
    clipboard::{ClipView, Clipboard, Content},
    dock::{refresh_surroundings, window, DockState, OpenWindow, PreferenceSnapshot, Surroundings},
    events::{self, DisplayView},
    files::Files,
    island::{Island, IslandView, MediaAction, TimerAction},
    music::Lyrics,
    notifications::{self, Access, NoticesView, Notifications},
    platform::{
        actions::{self, PowerAction, Screenshot, SystemPage},
        awake, brightness, clipboard as board,
        hit_test::Region,
        icon_worker, mixer, new_apps, notifications as native_notifications, notify_area, power,
        startup,
        thumbnails::{self, Preview, SourceSize},
        user,
        watcher::{Hotkey, Watcher},
        wifi,
    },
    recycle_bin, screen_time,
    settings::{self, DockPreferences},
    shelf::{ItemView, Shelf},
    shortcuts,
    system::{
        self, BatteryDetails, MixerView, RadioName, Radios, System, SystemView, TrayApp, TrayClick,
        WifiNetwork,
    },
    todos::{TodoAction, Todos, TodosView},
    tray,
    utils::{
        address::{address, Place},
        logger, Error, Result,
    },
    wallpapers,
    weather::{self, Weather, WeatherPlace, WeatherView},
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
pub fn app_icon(
    state: State<DockState>,
    system: State<System>,
    notifications: State<Notifications>,
    app: AppHandle,
    shelf: State<Shelf>,
    files: State<Files>,
    id: String,
) -> Result<Response> {
    if let Some(id) = id.strip_prefix("found:").and_then(|id| id.parse().ok()) {
        let file = LaunchTarget::Executable(files.path(id)?);
        return Ok(Response::new(icon_worker::icon_png(&file)?));
    }
    if let Some(id) = id.strip_prefix("shelf:").and_then(|id| id.parse().ok()) {
        let file = LaunchTarget::Executable(shelf.existing(&app, id)?);
        return Ok(Response::new(icon_worker::icon_png(&file)?));
    }
    if let Some(picture) = notify_area::picture(&id) {
        return Ok(Response::new(picture?));
    }
    let target = state
        .identity(&id)
        .or_else(|_| system.tray_app(&id))
        .or_else(|_| system.mixer().app(&id))
        .or_else(|_| notifications.app(&id))
        .or_else(|_| screen_time::identity(&app, &id))
        .or_else(|_| activity::identity(&app, &id))?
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
    show_app(&state, &watcher, &id, target)
}

pub fn show_app(
    state: &DockState,
    watcher: &Watcher,
    id: &str,
    target: LaunchTarget,
) -> Result<()> {
    match state.window_of(id) {
        Some(handle) => bring_forward(*watcher, handle),
        None => launch(id, target, false),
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
    // Setting the same keys again is another try to get them.
    let again = app.state::<DockState>().to_try_again(&change);
    change_preferences(&app, ChangeSource::Window(revision, again), |preferences| {
        Ok(preferences.with(change)?)
    })
}

#[tauri::command(async)]
pub fn reset_preferences(app: AppHandle) -> Result<PreferenceSnapshot> {
    change_preferences(&app, ChangeSource::Reset, |now| {
        startup::set_enabled(false)?;
        Ok(DockPreferences {
            // A shorter time would delete what was counted.
            screen_time_keep: now.screen_time_keep,
            ..DockPreferences::default()
        })
    })
}

pub enum ChangeSource {
    /// With the revision it knows, and the shortcuts to try again.
    Window(u64, Vec<Hotkey>),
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
    if matches!(source, ChangeSource::Window(revision, _) if !version.accepts(revision)) {
        return Ok(version.snapshot(old));
    }
    let reset = matches!(source, ChangeSource::Reset);
    let again = match source {
        ChangeSource::Window(_, again) => again,
        ChangeSource::Tray | ChangeSource::Reset => Vec::new(),
    };
    let mut new = edit(&old)?;
    let save = |preferences: &DockPreferences| {
        shortcuts::save_with(app, &old, preferences, &again, &|| {
            save_with_clipboard_shortcut(app, &state, &old, preferences, &again)
        })
    };
    if new.launcher_shortcut != old.launcher_shortcut || again.contains(&Hotkey::Launcher) {
        let shortcut = new.launcher_shortcut.parse()?;
        match app
            .state::<Watcher>()
            .with_shortcut(Hotkey::Launcher, shortcut, || save(&new))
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
    if new.clipboard != old.clipboard {
        app.state::<Clipboard>().set_active(app, new.clipboard);
    }
    if new.app_numbers != old.app_numbers {
        app.state::<Watcher>().set_numbers(new.app_numbers);
    }
    if new.island != old.island || new.badges != old.badges {
        notifications::refresh(app);
        crate::news::refresh(app);
    }
    if new.bin != old.bin {
        recycle_bin::refresh(app);
    }
    if new.remember_shelf != old.remember_shelf {
        app.state::<Shelf>().set_remembered(app, new.remember_shelf);
    }
    if new.tray != old.tray {
        notify_area::set_active(new.tray);
    }
    if new.screen_time != old.screen_time {
        screen_time::set_active(app, new.screen_time);
    }
    if new.calendar_reminders && !old.calendar_reminders {
        calendar::recheck(app);
    }
    if old.lyrics && !new.lyrics {
        app.state::<Lyrics>().forget();
    }
    if (new.online_wallpapers, new.daily_wallpaper) != (old.online_wallpapers, old.daily_wallpaper)
    {
        wallpapers::follow(app);
    }
    if new.weather_place != old.weather_place {
        weather::set_place(app, new.weather_place.as_ref());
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

/// The shortcut of the clipboard history belongs to the dock only while that is
/// on. Turning it on works without the shortcut; choosing a taken one does not.
fn save_with_clipboard_shortcut(
    app: &AppHandle,
    state: &DockState,
    old: &DockPreferences,
    new: &DockPreferences,
    again: &[Hotkey],
) -> Result<()> {
    let save = || state.set_preferences(app, new.clone());
    let watcher = app.state::<Watcher>();
    let ready = &state.clipboard_shortcut_ready;
    if new.clipboard_shortcut != old.clipboard_shortcut {
        new.clipboard_shortcut.parse::<settings::Shortcut>()?;
    }
    let before = old.active_clipboard_shortcut();
    match new.active_clipboard_shortcut() {
        now if now == before && !again.contains(&Hotkey::Clipboard) => save(),
        None => {
            save()?;
            watcher.release_shortcut(Hotkey::Clipboard);
            Ok(())
        }
        Some(text) => match watcher.with_shortcut(Hotkey::Clipboard, text.parse()?, save) {
            Err(Error::ShortcutTaken) if before.is_none() => {
                ready.store(false, Ordering::Relaxed);
                save()
            }
            result => {
                if result.is_ok() {
                    ready.store(true, Ordering::Relaxed);
                }
                result
            }
        },
    }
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
    clipboard_shortcut_ready: bool,
    hub_shortcut_ready: bool,
    switcher_shortcut_ready: bool,
    preview_shortcut_ready: bool,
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
    let ready = |hotkey| state.is_ready(hotkey).load(Ordering::Relaxed);
    Ok(LauncherView {
        apps,
        recent,
        user_name: user::display_name(),
        shortcut_ready: ready(Hotkey::Launcher),
        clipboard_shortcut_ready: ready(Hotkey::Clipboard),
        hub_shortcut_ready: ready(Hotkey::Hub),
        switcher_shortcut_ready: ready(Hotkey::Switcher),
        preview_shortcut_ready: ready(Hotkey::Preview),
    })
}

/// The identifiers of those that were installed lately, latest first.
#[tauri::command(async)]
pub fn new_apps(state: State<DockState>) -> Vec<String> {
    new_apps::installed_lately(&state.installed().0)
}

/// Every open window, the one used last first.
#[tauri::command(async)]
pub fn open_windows(state: State<DockState>) -> Vec<OpenWindow> {
    state.open_windows()
}

/// Whether the keys of the shortcut that was just pressed are still down.
#[tauri::command]
pub fn shortcut_held() -> bool {
    actions::holds_modifier()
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
pub fn weather_state(weather: State<Weather>) -> WeatherView {
    weather.view()
}

/// Does nothing, and says so, while the weather is off, hidden or recent enough.
#[tauri::command(async)]
pub fn refresh_weather(app: AppHandle) -> bool {
    weather::refresh(&app)
}

/// Sends the typed name to the weather service, which knows where places are.
#[tauri::command(async)]
pub fn find_places(app: AppHandle, name: String) -> Result<Vec<WeatherPlace>> {
    weather::find_places(&app, &name)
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

/// Keeps the computer and its screen on, until told otherwise or the dock ends.
#[tauri::command(async)]
pub fn keep_awake(app: AppHandle, on: bool) -> Result<()> {
    awake::set(on)?;
    events::awake(&app, on);
    Ok(())
}

#[tauri::command(async)]
pub fn todos(todos: State<Todos>) -> TodosView {
    todos.view()
}

#[tauri::command(async)]
pub fn change_todos(todos: State<Todos>, action: TodoAction) -> Result<()> {
    todos.apply(action)
}

#[tauri::command(async)]
pub fn power(action: PowerAction) -> Result<()> {
    actions::power(action)
}

/// Searches somewhere, or opens a site.
#[tauri::command(async)]
pub fn open_place(place: Place, text: String) -> Result<()> {
    actions::open_address(&address(place, &text)?)
}

#[tauri::command(async)]
pub fn copy_text(text: String) -> Result<()> {
    board::write(&Content::Text(text))
}

#[tauri::command(async)]
pub fn clips(clipboard: State<Clipboard>) -> Vec<ClipView> {
    clipboard.view()
}

/// Returns PNG bytes rather than JSON.
#[tauri::command(async)]
pub fn clip_picture(clipboard: State<Clipboard>, id: u64) -> Result<Response> {
    Ok(Response::new(clipboard.picture(id)?.to_vec()))
}

/// Copies one again and, if asked to, pastes it where the user was typing.
/// Returns whether it was pasted.
#[tauri::command(async)]
pub fn use_clip(
    app: AppHandle,
    state: State<DockState>,
    clipboard: State<Clipboard>,
    id: u64,
    paste: bool,
) -> Result<bool> {
    let target = state.return_to.load(Ordering::Relaxed);
    let may_be_in_a_game = state.may_be_in_a_game(); // While the target is known.
    let copied = clipboard.copy(&app, id);
    window::release_focus(&app, true);
    copied?;
    // Games may take made-up key presses for cheating.
    if !paste || target == 0 || may_be_in_a_game {
        return Ok(false);
    }
    let pasted = actions::paste_into(target);
    if let Err(error) = &pasted {
        log::info!("Copied without pasting: {error}");
    }
    Ok(pasted.is_ok())
}

#[tauri::command(async)]
pub fn pin_clip(app: AppHandle, clipboard: State<Clipboard>, id: u64, pinned: bool) -> Result<()> {
    clipboard.set_pinned(&app, id, pinned)
}

#[tauri::command(async)]
pub fn remove_clip(app: AppHandle, clipboard: State<Clipboard>, id: u64) -> Result<()> {
    clipboard.remove(&app, id)
}

#[tauri::command(async)]
pub fn clear_clips(app: AppHandle, clipboard: State<Clipboard>) -> Result<()> {
    clipboard.clear(&app)
}

/// The latest few, while the user wants them.
#[tauri::command(async)]
pub fn notifications(notifications: State<Notifications>) -> NoticesView {
    notifications.view()
}

/// Shows the application it came from. Windows does not let other programs open
/// the message itself; one from no known application leads to Windows' own list.
#[tauri::command(async)]
pub fn open_notification(
    app: AppHandle,
    state: State<DockState>,
    watcher: State<Watcher>,
    notifications: State<Notifications>,
    id: String,
) -> Result<()> {
    match notifications.sender(&id)? {
        Some(sender) => show_app(&state, &watcher, &sender.id, sender.target)?,
        None => actions::open_page(SystemPage::Notifications)?,
    }
    notifications.remove(&app, &id);
    Ok(())
}

/// Only here; Windows keeps its own list.
#[tauri::command(async)]
pub fn clear_notifications(app: AppHandle, notifications: State<Notifications>) {
    notifications.clear(&app);
}

/// Whether Windows lets the dock read notifications. `ask` lets Windows put the
/// question to the user first, if it has one.
#[tauri::command(async)]
pub fn notification_access(app: AppHandle, ask: bool) -> Result<Access> {
    if ask {
        let (done, answer) = mpsc::channel();
        // Windows wants this on the thread of a window.
        app.run_on_main_thread(move || {
            if let Err(error) = native_notifications::ask(done) {
                log::warn!("Windows did not ask about notifications: {error}");
            }
        })?;
        native_notifications::wait_for_answer(&answer)?;
    }
    native_notifications::access()
}

/// Looks whether the files are still there. Every change is an event as well.
#[tauri::command(async)]
pub fn shelf(app: AppHandle, shelf: State<Shelf>) -> Vec<ItemView> {
    shelf.refresh(&app)
}

/// Opens a file or folder on the shelf as a double-click in File Explorer would.
#[tauri::command(async)]
pub fn open_shelved(app: AppHandle, shelf: State<Shelf>, id: u64) -> Result<()> {
    actions::open_item(&shelf.existing(&app, id)?)
}

#[tauri::command(async)]
pub fn show_shelved(app: AppHandle, shelf: State<Shelf>, id: u64) -> Result<()> {
    actions::show_in_folder(&shelf.existing(&app, id)?)
}

/// Copies one, or all without an `id`. Returns how many were missing.
#[tauri::command(async)]
pub fn copy_shelved(app: AppHandle, shelf: State<Shelf>, id: Option<u64>) -> Result<usize> {
    shelf.copy(&app, id)
}

/// Forgets one, or all without an `id`. The files themselves are left alone.
#[tauri::command(async)]
pub fn remove_shelved(app: AppHandle, shelf: State<Shelf>, id: Option<u64>) {
    shelf.remove(&app, id);
}

#[tauri::command(async)]
pub fn screenshot(kind: Screenshot) -> Result<()> {
    actions::screenshot(kind)
}

#[tauri::command(async)]
pub fn mixer(system: State<System>) -> Result<MixerView> {
    system.mixer().view()
}

#[tauri::command(async)]
pub fn set_app_volume(system: State<System>, id: String, level: u8) -> Result<()> {
    system.mixer().set_level(&id, level)
}

#[tauri::command(async)]
pub fn set_app_muted(system: State<System>, id: String, muted: bool) -> Result<()> {
    system.mixer().set_muted(&id, muted)
}

/// Sends the sound of all programs to another device.
#[tauri::command(async)]
pub fn set_output(id: String) -> Result<()> {
    mixer::set_output(&id)
}

/// `null` when the screen has none that programs can change.
#[tauri::command(async)]
pub fn brightness() -> Option<u8> {
    brightness::level()
}

#[tauri::command(async)]
pub fn set_brightness(level: u8) -> Result<()> {
    brightness::set_level(level)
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
