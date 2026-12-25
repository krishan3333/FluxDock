//! Detects games, videos and presentations that fill the dock's monitor.

use std::mem::size_of;

use windows::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY},
    UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, IsZoomed, GWL_STYLE, WS_CAPTION,
    },
};

use super::enumerate::{is_ours, is_shell_surface};

/// Whether the active window is fullscreen on the primary monitor. `None` when
/// that says nothing new, such as in the middle of switching windows.
pub fn foreground_is_fullscreen() -> Option<bool> {
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() || is_ours(window) {
        return None;
    }
    if is_shell_surface(window) {
        return Some(false); // The desktop itself fills the screen.
    }
    let mut frame = RECT::default();
    let mut monitor = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetWindowRect(window, &mut frame).ok()?;
        let primary = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        if !GetMonitorInfoW(primary, &mut monitor).as_bool() {
            return None;
        }
        let style = GetWindowLongPtrW(window, GWL_STYLE) as u32;
        let maximized = IsZoomed(window).as_bool() && style & WS_CAPTION.0 == WS_CAPTION.0;
        Some(fills(&frame, &monitor.rcMonitor, maximized))
    }
}

/// With an auto-hiding taskbar an ordinary maximised window also covers the
/// whole monitor; its title bar gives it away.
fn fills(window: &RECT, monitor: &RECT, maximized: bool) -> bool {
    !maximized
        && window.left <= monitor.left
        && window.top <= monitor.top
        && window.right >= monitor.right
        && window.bottom >= monitor.bottom
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: RECT = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };

    #[test]
    fn only_windows_covering_the_monitor_are_fullscreen() {
        assert!(fills(&MONITOR, &MONITOR, false));
        let above_taskbar = RECT {
            bottom: 1004,
            ..MONITOR
        };
        assert!(!fills(&above_taskbar, &MONITOR, false));
        let second_monitor = RECT {
            left: 1920,
            right: 3840,
            ..MONITOR
        };
        assert!(!fills(&second_monitor, &MONITOR, false));
    }

    #[test]
    fn maximized_windows_are_not_fullscreen() {
        let maximized = RECT {
            left: -8,
            top: -8,
            right: 1928,
            bottom: 1088,
        };
        assert!(!fills(&maximized, &MONITOR, true));
    }
}
