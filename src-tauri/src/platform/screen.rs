//! Monitor geometry.

use std::mem::size_of;

use windows::{
    core::{BOOL, PCWSTR},
    Win32::{
        Foundation::{LPARAM, RECT},
        Graphics::Gdi::{
            EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, DISPLAY_DEVICEW, HDC,
            HMONITOR, MONITORINFO, MONITORINFOEXW,
        },
        UI::{
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            WindowsAndMessaging::{EDD_GET_DEVICE_INTERFACE_NAME, MONITORINFOF_PRIMARY},
        },
    },
};

/// The full monitor including the taskbar area, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenArea {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    /// Belongs to the monitor and its connector, so it survives unplugging.
    pub id: String,
    /// The number Windows Settings shows for it.
    pub number: u32,
    pub primary: bool,
    pub area: ScreenArea,
}

/// Every connected display, in the order of their numbers.
pub fn displays() -> Vec<Display> {
    let mut displays: Vec<_> = handles().into_iter().filter_map(describe).collect();
    displays.sort_by_key(|display| display.number);
    displays
}

fn handles() -> Vec<HMONITOR> {
    let mut monitors: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM(&raw mut monitors as isize),
        );
    }
    monitors
}

/// A part of the desktop, as the calls about the screen behind it want it.
pub(super) struct Monitor {
    pub handle: HMONITOR,
    /// Such as `\\.\DISPLAY1`.
    pub adapter: String,
    /// The same as of its `Display`.
    pub id: String,
}

pub(super) fn monitors() -> Vec<Monitor> {
    let describe = |handle| {
        let device = information(handle)?.szDevice;
        let adapter = text(&device);
        Some(Monitor {
            handle,
            id: device_path(&device).unwrap_or_else(|| adapter.clone()),
            adapter,
        })
    };
    handles().into_iter().filter_map(describe).collect()
}

/// The preferred display if it is connected, otherwise the primary one.
pub fn choose<'a>(displays: &'a [Display], preferred: Option<&str>) -> Option<&'a Display> {
    displays
        .iter()
        .find(|display| Some(display.id.as_str()) == preferred)
        .or_else(|| displays.iter().find(|display| display.primary))
        .or_else(|| displays.first())
}

unsafe extern "system" fn collect(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    monitors: LPARAM,
) -> BOOL {
    // SAFETY: `handles` passes a pointer to a vector that outlives the call.
    let monitors = unsafe { &mut *(monitors.0 as *mut Vec<HMONITOR>) };
    monitors.push(monitor);
    true.into()
}

fn information(monitor: HMONITOR) -> Option<MONITORINFOEXW> {
    let mut info = MONITORINFOEXW {
        monitorInfo: MONITORINFO {
            cbSize: size_of::<MONITORINFOEXW>() as u32,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) }
        .as_bool()
        .then_some(info)
}

fn describe(monitor: HMONITOR) -> Option<Display> {
    let info = information(monitor)?;
    let (mut dpi, mut dpi_y) = (96, 96);
    unsafe {
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
    }
    let adapter = text(&info.szDevice); // Such as \\.\DISPLAY1
    let frame = info.monitorInfo.rcMonitor;
    Some(Display {
        id: device_path(&info.szDevice).unwrap_or_else(|| adapter.clone()),
        number: adapter
            .trim_start_matches(|c: char| !c.is_ascii_digit())
            .parse()
            .unwrap_or(0),
        primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        area: ScreenArea {
            x: frame.left,
            y: frame.top,
            width: frame.right - frame.left,
            height: frame.bottom - frame.top,
            scale: f64::from(dpi) / 96.0,
        },
    })
}

fn device_path(adapter: &[u16]) -> Option<String> {
    let mut device = DISPLAY_DEVICEW {
        cb: size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    let found = unsafe {
        EnumDisplayDevicesW(
            PCWSTR(adapter.as_ptr()),
            0,
            &mut device,
            EDD_GET_DEVICE_INTERFACE_NAME,
        )
    };
    Some(text(&device.DeviceID)).filter(|id| found.as_bool() && !id.is_empty())
}

pub(super) fn text(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(number: u32, primary: bool) -> Display {
        Display {
            id: format!("monitor-{number}"),
            number,
            primary,
            area: ScreenArea {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                scale: 1.0,
            },
        }
    }

    #[test]
    fn falls_back_to_the_primary_display_while_the_chosen_one_is_away() {
        let both = [display(1, false), display(2, true)];
        let number = |displays: &[Display], id| choose(displays, id).map(|d| d.number);
        assert_eq!(number(&both, None), Some(2));
        assert_eq!(number(&both, Some("monitor-1")), Some(1));
        assert_eq!(number(&both, Some("unplugged")), Some(2));
        assert_eq!(number(&both[..1], None), Some(1));
        assert_eq!(number(&[], None), None);
    }

    #[test]
    fn lists_the_real_displays() {
        let displays = displays();
        assert_eq!(displays.iter().filter(|d| d.primary).count(), 1);
        assert!(displays.iter().all(|d| d.number > 0 && d.area.width > 0));
    }
}
