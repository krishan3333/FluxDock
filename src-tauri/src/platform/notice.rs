//! A plain message for when the dock itself cannot show one.

use windows::{
    core::{w, HSTRING},
    Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND},
};

/// Waits until the user has closed it.
pub fn show(text: &str) {
    let style = MB_OK | MB_ICONWARNING | MB_SETFOREGROUND;
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("FluxDock"), style) };
}
