//! Events sent to the UI. Names and payloads mirror `src/services/dock.ts`.

use tauri::{AppHandle, Emitter};

use crate::{
    applications::DockSnapshot,
    island::{Battery, MediaView, TimerView, Volume},
    settings::DockPreferences,
};

fn emit(app: &AppHandle, event: &str, payload: impl serde::Serialize + Clone) {
    if let Err(error) = app.emit_to("dock", event, payload) {
        log::warn!("Could not send {event}: {error}");
    }
}

pub fn snapshot(app: &AppHandle, snapshot: &DockSnapshot) {
    emit(app, "dock:snapshot", snapshot);
}

pub fn preferences(app: &AppHandle, preferences: DockPreferences) {
    emit(app, "dock:preferences", preferences);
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

pub fn battery(app: &AppHandle, battery: Battery) {
    emit(app, "island:battery", battery);
}

pub fn timer(app: &AppHandle, timer: TimerView) {
    emit(app, "island:timer", timer);
}
