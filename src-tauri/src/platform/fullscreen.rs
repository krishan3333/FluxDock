//! Detects games, videos and presentations that fill a monitor.

use std::mem::size_of;

use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        MONITOR_DEFAULTTONULL,
    },
    UI::WindowsAndMessaging::{
        GetForegroundWindow, GetTopWindow, GetWindow, GetWindowLongPtrW, GetWindowRect, IsIconic,
        IsZoomed, GWL_STYLE, GW_HWNDNEXT, WS_CAPTION,
    },
};

use super::{
    enumerate::{is_application, is_ours, is_shell_surface},
    hwnd,
};

/// Whether something fullscreen covers the monitor the dock is on. `None` when
/// that cannot be told, such as in the middle of switching windows.
pub fn covers_monitor_of(dock: HWND) -> Option<bool> {
    let active = unsafe { GetForegroundWindow() };
    if active.is_invalid() || is_ours(active) {
        return None;
    }
    let monitor = unsafe { MonitorFromWindow(dock, MONITOR_DEFAULTTONEAREST) };
    let area = monitor_area(monitor)?;
    if !is_shell_surface(active) && window_fills(active, &area) {
        return Some(true);
    }
    // The active window may be on another monitor while a video plays on this
    // one, so what counts is the frontmost application here.
    Some(frontmost_application(monitor).is_some_and(|window| window_fills(window, &area)))
}

/// Whether this window of another program fills the monitor it is on, whichever
/// that is.
pub(super) fn fills_its_monitor(window: HWND) -> bool {
    if window.is_invalid() || is_ours(window) || is_shell_surface(window) {
        return false;
    }
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
    monitor_area(monitor).is_some_and(|area| window_fills(window, &area))
}

/// Whether the active window, or the one that was active before the dock took the
/// keyboard (or zero), may be a game. It can be on any monitor.
pub fn is_in_use(before: i64) -> bool {
    fills_its_monitor(unsafe { GetForegroundWindow() }) || fills_its_monitor(hwnd(before))
}

fn monitor_area(monitor: HMONITOR) -> Option<RECT> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let found = unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool();
    found.then_some(info.rcMonitor)
}

fn frontmost_application(monitor: HMONITOR) -> Option<HWND> {
    let mut next = unsafe { GetTopWindow(None) };
    while let Ok(window) = next {
        if window.is_invalid() {
            break;
        }
        let here = unsafe {
            !IsIconic(window).as_bool()
                && MonitorFromWindow(window, MONITOR_DEFAULTTONULL) == monitor
        };
        if here && is_application(window) {
            return Some(window);
        }
        next = unsafe { GetWindow(window, GW_HWNDNEXT) };
    }
    None
}

fn window_fills(window: HWND, monitor: &RECT) -> bool {
    let mut frame = RECT::default();
    unsafe {
        if GetWindowRect(window, &mut frame).is_err() {
            return false;
        }
        let style = GetWindowLongPtrW(window, GWL_STYLE) as u32;
        let maximized = IsZoomed(window).as_bool() && style & WS_CAPTION.0 == WS_CAPTION.0;
        fills(&frame, monitor, maximized)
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
