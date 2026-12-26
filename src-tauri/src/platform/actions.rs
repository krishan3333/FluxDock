//! Things the dock does to other applications.

use std::{mem::size_of, path::Path};

use serde::Deserialize;
use windows::{
    core::{w, Error as NativeError, HSTRING, PCWSTR},
    Win32::{
        Foundation::{CloseHandle, ERROR_CANCELLED, LPARAM, WPARAM},
        System::{
            Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
            Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE},
        },
        UI::{
            Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_MOUSE},
            Shell::{
                IShellDispatch4, Shell, ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC,
                SHELLEXECUTEINFOW,
            },
            WindowsAndMessaging::{
                AllowSetForegroundWindow, GetForegroundWindow, GetLastActivePopup, IsIconic,
                IsWindow, PostMessageW, SetForegroundWindow, ShowWindowAsync, SwitchToThisWindow,
                SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, WM_CLOSE,
            },
        },
    },
};

use super::{com::ComGuard, enumerate::is_ours, handle, hwnd};
use crate::{
    applications::LaunchTarget,
    utils::{Error, Result},
};

/// The window that currently receives the keyboard, unless it is ours.
pub fn foreground() -> Option<i64> {
    let window = unsafe { GetForegroundWindow() };
    (!window.is_invalid() && !is_ours(window)).then(|| handle(window))
}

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
        claim_input();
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

/// Windows only lets the process that received the last input change the
/// foreground, and the click went to the WebView's process. An empty input
/// event, which moves and presses nothing, makes it ours.
fn claim_input() {
    let nothing = INPUT {
        r#type: INPUT_MOUSE,
        ..Default::default()
    };
    unsafe { SendInput(&[nothing], size_of::<INPUT>() as i32) };
}

/// Lets another program come to the front by itself, as after a click on it.
pub(super) fn allow_foreground(process: u32) {
    unsafe {
        if AllowSetForegroundWindow(process).is_err() {
            claim_input();
            let _ = AllowSetForegroundWindow(process);
        }
    }
}

/// Ends a process without asking it, as Task Manager does.
pub(super) fn end_process(id: u32) -> Result<()> {
    unsafe {
        let process = OpenProcess(PROCESS_TERMINATE, false, id)?;
        let result = TerminateProcess(process, 1);
        let _ = CloseHandle(process);
        Ok(result?)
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

/// Minimises every window, or brings them all back.
pub fn show_desktop() -> Result<()> {
    let _com = ComGuard::new();
    unsafe {
        let shell: IShellDispatch4 = CoCreateInstance(&Shell, None, CLSCTX_INPROC_SERVER)?;
        Ok(shell.ToggleDesktop()?)
    }
}

/// Starts an application the way double-clicking it would, or as administrator.
/// Blocks, possibly for as long as an administrator prompt is open.
pub fn launch(target: &LaunchTarget, elevated: bool) -> Result<()> {
    let (file, directory) = match target {
        LaunchTarget::AppUserModelId(id) => {
            (HSTRING::from(format!("shell:AppsFolder\\{id}")), None)
        }
        LaunchTarget::Executable(path) => (
            HSTRING::from(path.as_path()),
            path.parent().map(HSTRING::from),
        ),
    };
    open(&file, directory, elevated)
}

/// Parts of Windows the widgets and the launcher lead to.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SystemPage {
    Account,
    Battery,
    Bluetooth,
    DateTime,
    /// Which programs may know where the computer is.
    Location,
    Mixer,
    Network,
    Notifications,
    QuickSettings,
    Sound,
    TaskManager,
    /// The list Windows shows itself, which can ask for a password.
    Wifi,
}

pub fn open_page(page: SystemPage) -> Result<()> {
    let address = match page {
        SystemPage::Account => "ms-settings:yourinfo",
        SystemPage::Battery => "ms-settings:powersleep",
        SystemPage::Bluetooth => "ms-settings:bluetooth",
        SystemPage::DateTime => "ms-settings:dateandtime",
        SystemPage::Location => "ms-settings:privacy-location",
        SystemPage::Mixer => "ms-settings:apps-volume",
        SystemPage::Network => "ms-settings:network-status",
        SystemPage::Notifications => "ms-actioncenter:",
        SystemPage::QuickSettings => "ms-actioncenter:controlcenter/&showFooter=true",
        SystemPage::Sound => "ms-settings:sound",
        SystemPage::TaskManager => "shell:System\\taskmgr.exe",
        SystemPage::Wifi => "ms-availablenetworks:",
    };
    open(&HSTRING::from(address), None, false)
}

/// Opens a file in whatever program the user chose for its type.
pub fn open_file(path: &Path) -> Result<()> {
    open(&HSTRING::from(path), None, false)
}

fn open(file: &HSTRING, directory: Option<HSTRING>, elevated: bool) -> Result<()> {
    let _com = ComGuard::new();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: if elevated {
            w!("runas")
        } else {
            PCWSTR::null()
        },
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ends_a_process() {
        let mut child = std::process::Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        end_process(child.id()).unwrap();
        assert_eq!(child.wait().unwrap().code(), Some(1));
    }
}
