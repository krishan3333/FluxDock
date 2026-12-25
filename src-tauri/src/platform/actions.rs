//! Things the dock does to other applications.

use std::mem::size_of;

use windows::{
    core::{Error as NativeError, HSTRING, PCWSTR},
    Win32::{
        Foundation::{ERROR_CANCELLED, LPARAM, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_MOUSE},
            Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW},
            WindowsAndMessaging::{
                GetForegroundWindow, GetLastActivePopup, IsIconic, IsWindow, PostMessageW,
                SetForegroundWindow, ShowWindowAsync, SwitchToThisWindow, SW_MINIMIZE, SW_RESTORE,
                SW_SHOWNORMAL, WM_CLOSE,
            },
        },
    },
};

use super::{com::ComGuard, hwnd};
use crate::{
    applications::LaunchTarget,
    utils::{Error, Result},
};

/// Restores a window if needed and brings it to the front.
pub fn focus(handle: i64) -> Result<()> {
    let window = hwnd(handle);
    unsafe {
        if !IsWindow(Some(window)).as_bool() {
            return Err(Error::WindowGone);
        }
        if IsIconic(window).as_bool() {
            let _ = ShowWindowAsync(window, SW_RESTORE);
        }
        // A window blocked by a dialog cannot be used; the dialog can.
        let popup = GetLastActivePopup(window);
        let target = if popup.is_invalid() { window } else { popup };

        if SetForegroundWindow(target).as_bool() {
            return Ok(());
        }
        // Windows only lets the process that received the last input change the
        // foreground, and the click went to the WebView's process. An empty
        // input event, which moves and presses nothing, makes it ours.
        let nothing = INPUT {
            r#type: INPUT_MOUSE,
            ..Default::default()
        };
        SendInput(&[nothing], size_of::<INPUT>() as i32);
        if SetForegroundWindow(target).as_bool() {
            return Ok(());
        }
        SwitchToThisWindow(target, true);
        if GetForegroundWindow() == target {
            Ok(())
        } else {
            Err(Error::Refused)
        }
    }
}

pub fn minimize(handle: i64) -> Result<()> {
    let window = hwnd(handle);
    unsafe {
        if !IsWindow(Some(window)).as_bool() {
            return Err(Error::WindowGone);
        }
        let _ = ShowWindowAsync(window, SW_MINIMIZE);
    }
    Ok(())
}

/// Asks a window to close. It may still prompt to save or refuse.
pub fn close(handle: i64) -> Result<()> {
    unsafe { PostMessageW(Some(hwnd(handle)), WM_CLOSE, WPARAM(0), LPARAM(0)) }?;
    Ok(())
}

/// Starts an application the way double-clicking it would. Blocks, possibly for
/// as long as an administrator prompt is open.
pub fn launch(target: &LaunchTarget) -> Result<()> {
    let _com = ComGuard::new();
    let (file, directory) = match target {
        LaunchTarget::AppUserModelId(id) => {
            (HSTRING::from(format!("shell:AppsFolder\\{id}")), None)
        }
        LaunchTarget::Executable(path) => (
            HSTRING::from(path.as_path()),
            path.parent().map(HSTRING::from),
        ),
    };
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpFile: PCWSTR(file.as_ptr()),
        lpDirectory: directory
            .as_ref()
            .map_or(PCWSTR::null(), |directory| PCWSTR(directory.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    match unsafe { ShellExecuteExW(&mut info) } {
        // The user declined the administrator prompt.
        Err(error) if error == NativeError::from(ERROR_CANCELLED) => Ok(()),
        result => Ok(result?),
    }
}
