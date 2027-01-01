//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! The file that is selected in File Explorer or on the desktop.

use std::path::PathBuf;

use windows::{
    core::{w, Interface, Result},
    Win32::{
        Foundation::HWND,
        System::{
            Com::{CoCreateInstance, IDispatch, IServiceProvider, CLSCTX_LOCAL_SERVER},
            Variant::VARIANT,
        },
        UI::{
            Shell::{
                IFolderView, IShellBrowser, IShellItemArray, IShellWindows, IWebBrowserApp,
                SID_STopLevelBrowser, ShellWindows, CSIDL_DESKTOP, SIGDN_FILESYSPATH,
                SVGIO_SELECTION, SWC_DESKTOP, SWFO_NEEDDISPATCH,
            },
            WindowsAndMessaging::{FindWindowExW, GetClassNameW, GetForegroundWindow},
        },
    },
};

use super::com::{take_string, ComGuard};

/// The first selected file or folder in the window in front, when that one
/// shows files.
pub fn selected() -> Option<PathBuf> {
    let window = unsafe { GetForegroundWindow() };
    let desktop = match class_of(window).as_str() {
        "CabinetWClass" => false,
        "Progman" | "WorkerW" => true,
        _ => return None,
    };
    let _com = ComGuard::new();
    let path = unsafe {
        let browser = browser_of(window, desktop)
            .inspect_err(|error| log::warn!("File Explorer did not answer: {error}"))
            .ok()?;
        let view: IFolderView = browser.QueryActiveShellView().ok()?.cast().ok()?;
        // Fails when nothing is selected.
        let items: IShellItemArray = view.Items(SVGIO_SELECTION).ok()?;
        items.GetItemAt(0).ok()?.GetDisplayName(SIGDN_FILESYSPATH)
    };
    path.ok().and_then(take_string).map(PathBuf::from)
}

fn class_of(window: HWND) -> String {
    let mut name = [0u16; 64];
    let length = unsafe { GetClassNameW(window, &mut name) }.max(0) as usize;
    String::from_utf16_lossy(&name[..length])
}

unsafe fn browser_of(explorer: HWND, desktop: bool) -> Result<IShellBrowser> {
    let top_browser = |window: &IDispatch| -> Result<IShellBrowser> {
        window
            .cast::<IServiceProvider>()?
            .QueryService(&SID_STopLevelBrowser)
    };
    let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
    if desktop {
        let mut handle = 0;
        let window = windows.FindWindowSW(
            &VARIANT::from(CSIDL_DESKTOP as i32),
            &VARIANT::default(),
            SWC_DESKTOP,
            &mut handle,
            SWFO_NEEDDISPATCH,
        )?;
        return top_browser(&window);
    }
    // One entry for each tab; the one in front is the first of its children.
    let tab = FindWindowExW(Some(explorer), None, w!("ShellTabWindowClass"), None).ok();
    for index in 0..windows.Count()? {
        let Ok(window) = windows.Item(&VARIANT::from(index)) else {
            continue;
        };
        let handle = window.cast::<IWebBrowserApp>().and_then(|app| app.HWND());
        if !handle.is_ok_and(|handle| handle.0 == explorer.0 as isize) {
            continue;
        }
        let browser = top_browser(&window)?;
        if tab.is_none() || browser.GetWindow().ok() == tab {
            return Ok(browser);
        }
    }
    Err(windows::core::Error::from_hresult(
        windows::Win32::Foundation::E_FAIL,
    ))
}
