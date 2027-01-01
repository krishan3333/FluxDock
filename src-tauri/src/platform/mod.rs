//! Everything that talks to Windows. The rest of the application uses the plain
//! types exposed here and never calls the Win32 or WinRT APIs itself.

pub mod accessibility;
pub mod actions;
pub mod airplane;
pub mod apps_folder;
mod attention;
pub mod audio;
pub mod awake;
pub mod backdrop;
pub mod bluetooth;
pub mod brightness;
pub mod clipboard;
pub mod clock;
mod com;
pub mod dark_mode;
pub mod ddc;
pub mod drop_target;
pub mod energy;
mod enumerate;
mod fullscreen;
pub mod hit_test;
pub mod http;
pub mod icon_worker;
mod icons;
pub mod identity;
pub mod media;
mod metrics;
pub mod mixer;
pub mod network;
pub mod night_light;
pub mod notice;
pub mod notifications;
pub mod notify_area;
pub mod power;
pub mod privacy;
pub mod projecting;
pub mod quiet;
mod registry;
pub mod screen;
pub mod secret;
pub mod sharing;
pub mod startup;
pub mod theme;
pub mod thumbnails;
pub mod tray_apps;
pub mod user;
pub mod watcher;
pub mod webview;
pub mod wifi;
mod wnf;

use windows::Win32::Foundation::HWND;

/// Converts the integer handle used by the rest of the application.
fn hwnd(handle: i64) -> HWND {
    HWND(handle as isize as *mut _)
}

fn handle(hwnd: HWND) -> i64 {
    hwnd.0 as isize as i64
}
