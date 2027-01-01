//! Events sent to the UI. Names and payloads mirror `src/services/dock.ts`.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::{
    applications::{DockSnapshot, LauncherApp},
    calendar::SoonView,
    clipboard::ClipView,
    dock::{DockState, PreferenceSnapshot, Surroundings},
    gauges::{Language, Speed},
    island::{Battery, InUse, MediaView, TimerView, Volume},
    news::News,
    notifications::{Counts, NoticesView},
    platform::{screen, user},
    shelf::ItemView,
    system::{Metrics, Network},
    todos::TodosView,
    tools::ConvertView,
    weather::WeatherView,
};

/// Each window listens only to what it shows.
fn emit(app: &AppHandle, event: &str, payload: impl serde::Serialize + Clone) {
    if let Err(error) = app.emit(event, payload) {
        log::warn!("Could not send {event}: {error}");
    }
}

pub fn news(app: &AppHandle, news: &News) {
    emit(app, "island:news", news);
}

pub fn snapshot(app: &AppHandle, snapshot: &DockSnapshot) {
    emit(app, "dock:snapshot", snapshot);
}

#[derive(Clone, Serialize)]
pub struct DisplayView {
    id: String,
    number: u32,
    width: i32,
    height: i32,
    primary: bool,
    /// The dock is on this one.
    current: bool,
}

pub fn display_list(state: &DockState) -> Vec<DisplayView> {
    let displays = screen::displays();
    let preferred = state.preferences().display;
    let current = screen::choose(&displays, preferred.as_deref());
    displays
        .iter()
        .map(|display| DisplayView {
            id: display.id.clone(),
            number: display.number,
            width: display.area.width,
            height: display.area.height,
            primary: display.primary,
            current: current == Some(display),
        })
        .collect()
}

pub fn displays(app: &AppHandle) {
    emit(
        app,
        "dock:displays",
        display_list(&app.state::<DockState>()),
    );
}

/// The global shortcut was pressed.
pub fn toggle_launcher(app: &AppHandle) {
    emit(app, "launcher:toggle", ());
}

/// So was the one of the hub.
pub fn toggle_hub(app: &AppHandle) {
    emit(app, "hub:toggle", ());
}

/// The window switcher opens, or moves on to the next window.
pub fn switch_windows(app: &AppHandle) {
    emit(app, "switcher:next", ());
}

/// Shows what is selected in File Explorer.
pub fn preview_file(app: &AppHandle) {
    emit(app, "preview:toggle", ());
}

/// Alt+Shift and a digit: the application at that place in the dock, from 1.
pub fn app_number(app: &AppHandle, number: u8) {
    emit(app, "dock:app-number", number);
}

/// The clipboard history's global shortcut was pressed.
pub fn toggle_clipboard(app: &AppHandle) {
    emit(app, "clipboard:toggle", ());
}

pub fn clips(app: &AppHandle, clips: &[ClipView]) {
    emit(app, "clipboard:clips", clips);
}

pub fn todos(app: &AppHandle, todos: &TodosView) {
    emit(app, "todos:changed", todos);
}

pub fn shelf(app: &AppHandle, items: &[ItemView]) {
    emit(app, "shelf:items", items);
}

/// So many of the files that were just dropped did not fit.
pub fn shelf_full(app: &AppHandle, left_out: usize) {
    emit(app, "shelf:full", left_out);
}

/// The other program did not say which files it had.
pub fn shelf_unread(app: &AppHandle) {
    emit(app, "shelf:unread", ());
}

#[derive(Clone, Serialize)]
struct Point {
    x: f32,
    y: f32,
}

/// Another program holds files over the dock, here in physical pixels.
pub fn files_over(app: &AppHandle, x: f32, y: f32) {
    emit(app, "dock:files-over", Point { x, y });
}

#[derive(Clone, Serialize)]
struct Landed {
    ticket: u32,
    #[serde(flatten)]
    at: Point,
}

/// They were dropped there and wait for `finish_drop`.
pub fn files_dropped(app: &AppHandle, ticket: u32, x: f32, y: f32) {
    let at = Point { x, y };
    emit(app, "dock:files-dropped", Landed { ticket, at });
}

/// They were dropped or went elsewhere.
pub fn files_left(app: &AppHandle) {
    emit(app, "dock:files-left", ());
}

pub fn in_use(app: &AppHandle, in_use: &InUse) {
    emit(app, "island:in-use", in_use);
}

pub fn awake(app: &AppHandle, awake: bool) {
    emit(app, "island:awake", awake);
}

/// Something went into the Recycle Bin or came out of it.
pub fn bin(app: &AppHandle, full: bool) {
    emit(app, "dock:bin", full);
}

pub fn badges(app: &AppHandle, counts: &Counts) {
    emit(app, "dock:badges", counts);
}

pub fn language(app: &AppHandle, language: &Language) {
    emit(app, "gauges:language", language);
}

pub fn speed(app: &AppHandle, speed: Speed) {
    emit(app, "gauges:speed", speed);
}

/// Something else took the keyboard.
pub fn close_launcher(app: &AppHandle) {
    emit(app, "launcher:close", ());
}

pub fn installed(app: &AppHandle, apps: &[LauncherApp]) {
    emit(app, "launcher:apps", apps);
}

pub fn metrics(app: &AppHandle, metrics: Metrics) {
    emit(app, "system:metrics", metrics);
}

pub fn network(app: &AppHandle, network: Option<Network>) {
    emit(app, "system:network", network);
}

pub fn weather(app: &AppHandle, weather: &WeatherView) {
    emit(app, "weather:view", weather);
}

/// Every change, unlike `battery`, which is only for news.
pub fn battery_level(app: &AppHandle, battery: Battery) {
    emit(app, "system:battery", battery);
}

/// The clock jumped, or its format may have changed.
pub fn clock(app: &AppHandle) {
    emit(app, "system:clock", user::region());
}

pub fn preferences(app: &AppHandle, preferences: &PreferenceSnapshot) {
    emit(app, "dock:preferences", preferences);
}

pub fn converting(app: &AppHandle, view: &ConvertView) {
    emit(app, "tools:converting", view);
}

/// Another picture is on the desktop.
pub fn wallpapers(app: &AppHandle) {
    emit(app, "wallpapers:changed", ());
}

pub fn surroundings(app: &AppHandle, surroundings: Surroundings) {
    emit(app, "dock:surroundings", surroundings);
}

/// The user asked for it in the settings window.
pub fn edit(app: &AppHandle) {
    emit(app, "dock:edit", ());
}

/// The pointer came close to an auto-hiding dock, or went away again.
pub fn near(app: &AppHandle, near: bool) {
    emit(app, "dock:near", near);
}

pub fn backdrop(app: &AppHandle, native: bool) {
    emit(app, "dock:backdrop", native);
}

pub fn pointer_left(app: &AppHandle) {
    emit(app, "dock:pointer-left", ());
}

pub fn pressed_outside(app: &AppHandle) {
    emit(app, "dock:pressed-outside", ());
}

/// Lets the UI stop work nobody can see.
pub fn visibility(app: &AppHandle, visible: bool) {
    emit(app, "dock:visibility", visible);
}

pub fn volume(app: &AppHandle, volume: Option<Volume>) {
    emit(app, "island:volume", volume);
}

pub fn microphone(app: &AppHandle, muted: Option<bool>) {
    emit(app, "island:microphone", muted);
}

pub fn level(app: &AppHandle, level: f32) {
    emit(app, "island:level", level);
}

pub fn media(app: &AppHandle, media: Option<MediaView>) {
    emit(app, "island:media", media);
}

/// Another program began or stopped to play. Whoever shows them asks for them.
pub fn media_sources(app: &AppHandle) {
    emit(app, "music:sources", ());
}

/// Events of the calendars the user follows were added, changed or removed.
pub fn calendars(app: &AppHandle) {
    emit(app, "calendar:changed", ());
}

/// An event begins soon.
pub fn event_soon(app: &AppHandle, event: &SoonView) {
    emit(app, "calendar:soon", event);
}

pub fn battery(app: &AppHandle, battery: Battery) {
    emit(app, "island:battery", battery);
}

pub fn notifications(app: &AppHandle, notices: &NoticesView) {
    emit(app, "island:notifications", notices);
}

pub fn timer(app: &AppHandle, timer: TimerView) {
    emit(app, "island:timer", timer);
}
