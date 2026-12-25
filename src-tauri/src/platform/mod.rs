//! Everything that talks to Windows. The rest of the application uses the plain
//! types exposed here and never calls the Win32 or WinRT APIs itself.

pub mod actions;
pub mod audio;
pub mod backdrop;
mod com;
mod enumerate;
mod fullscreen;
pub mod hit_test;
pub mod icons;
pub mod identity;
pub mod media;
mod power;
pub mod screen;
pub mod watcher;

use windows::Win32::Foundation::HWND;

/// Converts the integer handle used by the rest of the application.
fn hwnd(handle: i64) -> HWND {
    HWND(handle as isize as *mut _)
}

fn handle(hwnd: HWND) -> i64 {
    hwnd.0 as isize as i64
}
