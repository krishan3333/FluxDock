//! The dock itself: its state and its window.

mod state;
pub mod window;

pub use state::{DockState, OpenWindow, PreferenceSnapshot, Surroundings, Visibility};

use std::thread;

use tauri::{AppHandle, Manager};

use crate::{events, settings};

/// Follows the Windows theme and the wallpaper. Works in the background.
pub fn refresh_surroundings(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        // The settings offer the wallpaper's colour before it is chosen.
        let wanted = settings::window::is_open(&app);
        let (surroundings, changed) = app.state::<DockState>().look_around(wanted);
        if changed {
            events::surroundings(&app, surroundings);
        }
        settings::window::refresh_theme(&app);
    });
}
