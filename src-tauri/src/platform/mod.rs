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
pub mod bin;
pub mod bluetooth;
pub mod brightness;
pub mod capture;
pub mod clipboard;
pub mod clock;
pub mod color_picker;
mod com;
pub mod dark_mode;
pub mod ddc;
pub mod drag_source;
pub mod drives;
pub mod drop_target;
pub mod energy;
mod enumerate;
pub mod file_dialog;
pub mod fullscreen;
pub mod hit_test;
pub mod http;
pub mod icon_worker;
mod icons;
pub mod identity;
pub mod jump_list;
pub mod language;
pub mod libre_office;
pub mod load;
pub mod media;
pub mod metrics;
pub mod mixer;
pub mod network;
pub mod new_apps;
pub mod night_light;
pub mod notice;
pub mod notifications;
pub mod notify_area;
pub mod ocr;
pub mod office;
pub mod open_with;
pub mod pdf_pages;
pub mod picture;
pub mod power;
pub mod presence;
pub mod privacy;
pub mod processes;
pub mod projecting;
pub mod quiet;
pub mod recent_files;
mod registry;
pub mod screen;
pub mod search_index;
pub mod secret;
pub mod selection;
pub mod sharing;
pub mod startup;
pub mod theme;
pub mod thumbnails;
pub mod time_zones;
pub mod traffic;
pub mod transcode;
pub mod tray_apps;
pub mod user;
pub mod wallpaper;
pub mod watcher;
pub mod webview;
pub mod wifi;
pub mod window_programs;
mod wnf;

use windows::Win32::Foundation::HWND;

/// Converts the integer handle used by the rest of the application.
fn hwnd(handle: i64) -> HWND {
    HWND(handle as isize as *mut _)
}

fn handle(hwnd: HWND) -> i64 {
    hwnd.0 as isize as i64
}
