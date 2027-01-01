//! Windows' Recycle Bin on the dock. Watched only while it is there.

use std::{
    sync::{Mutex, PoisonError},
    thread,
};

use tauri::{ipc::Response, AppHandle, Manager};

use crate::{
    dock::DockState,
    events,
    platform::bin::{self, Watch},
    utils::Result,
};

#[derive(Default)]
pub struct RecycleBin(Mutex<Option<Watch>>);

/// Follows the preferences. Looking into a large one takes a moment.
pub fn refresh(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || follow(&app));
}

fn follow(app: &AppHandle) {
    let state = app.state::<RecycleBin>();
    let mut watch = state.0.lock().unwrap_or_else(PoisonError::into_inner);
    let on = app.state::<DockState>().preferences().bin;
    if on == watch.is_some() {
        return;
    }
    *watch = None;
    if on {
        let app = app.clone();
        match bin::watch(move || tell(&app)) {
            Ok(started) => *watch = Some(started),
            Err(error) => log::warn!("The Recycle Bin cannot be watched: {error}"),
        }
    }
}

fn tell(app: &AppHandle) {
    match bin::is_full() {
        Ok(full) => events::bin(app, full),
        Err(error) => log::warn!("Could not look into the Recycle Bin: {error}"),
    }
}

#[tauri::command(async)]
pub fn bin_full() -> Result<bool> {
    bin::is_full()
}

/// Returns PNG bytes rather than JSON.
#[tauri::command(async)]
pub fn bin_icon(full: bool) -> Result<Response> {
    Ok(Response::new(bin::icon_png(full)?))
}

#[tauri::command(async)]
pub fn open_bin() -> Result<()> {
    bin::open()
}

/// Windows asks the user first.
#[tauri::command(async)]
pub fn empty_bin() -> Result<()> {
    bin::empty()
}
