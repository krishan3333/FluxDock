//! Everything that talks to Windows. The rest of the application uses the plain
//! types exposed here and never calls the Win32 or WinRT APIs itself.

pub mod actions;
pub mod apps_folder;
mod attention;
pub mod audio;
pub mod awake;
pub mod backdrop;
pub mod brightness;
pub mod capture;
pub mod clipboard;
pub mod clock;
pub mod color_picker;
mod com;
pub mod drop_target;
mod enumerate;
pub mod file_dialog;
mod fullscreen;
pub mod hit_test;
pub mod http;
pub mod icon_worker;
mod icons;
pub mod identity;
pub mod libre_office;
pub mod media;
mod metrics;
pub mod mixer;
pub mod network;
pub mod notice;
pub mod notifications;
pub mod notify_area;
pub mod ocr;
pub mod office;
pub mod pdf_pages;
pub mod picture;
pub mod power;
pub mod privacy;
mod registry;
pub mod screen;
pub mod secret;
pub mod startup;
pub mod theme;
pub mod thumbnails;
pub mod transcode;
pub mod tray_apps;
pub mod user;
pub mod wallpaper;
pub mod watcher;
pub mod webview;
pub mod wifi;

use windows::Win32::Foundation::HWND;

/// Converts the integer handle used by the rest of the application.
fn hwnd(handle: i64) -> HWND {
    HWND(handle as isize as *mut _)
}

fn handle(hwnd: HWND) -> i64 {
    hwnd.0 as isize as i64
}
