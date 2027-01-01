//! Things the dock does to other applications.

use std::{
    mem::size_of,
    os::windows::process::CommandExt,
    path::Path,
    process::Command,
    thread,
    time::{Duration, Instant},
};

use serde::Deserialize;
use windows::{
    core::{w, Error as NativeError, HSTRING, PCWSTR},
    Win32::{
        Foundation::{CloseHandle, ERROR_CANCELLED, LPARAM, WPARAM},
        System::{
            Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
            Power::SetSuspendState,
            Shutdown::LockWorkStation,
            Threading::{OpenProcess, TerminateProcess, CREATE_NO_WINDOW, PROCESS_TERMINATE},
        },
        UI::{
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE,
                KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LWIN,
                VK_MENU, VK_RETURN, VK_RWIN, VK_SHIFT, VK_V,
            },
            Shell::{
                Common::ITEMIDLIST, ILFree, IShellDispatch4, SHOpenFolderAndSelectItems,
                SHParseDisplayName, Shell, ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_IDLIST,
                SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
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

/// How long to wait for a window to come back and for keys to be let go.
const PASTE_PATIENCE: Duration = Duration::from_millis(700);

/// Presses Ctrl+V in this window once it has the keyboard again. Does nothing if
/// something else came forward: a paste must never end up in the wrong place.
pub fn paste_into(handle: i64) -> Result<()> {
    let started = Instant::now();
    let held = || {
        // Enter chose the text, and would otherwise be typed along with it.
        [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_RETURN]
            .iter()
            .any(|key| unsafe { GetAsyncKeyState(key.0.into()) } < 0)
    };
    while foreground() != Some(handle) || held() {
        if started.elapsed() > PASTE_PATIENCE {
            return Err(Error::Refused);
        }
        thread::sleep(Duration::from_millis(10));
    }
    let key = |key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let down = KEYBD_EVENT_FLAGS::default();
    let keys = [
        key(VK_CONTROL, down),
        key(VK_V, down),
        key(VK_V, KEYEVENTF_KEYUP),
        key(VK_CONTROL, KEYEVENTF_KEYUP),
    ];
    let sent = unsafe { SendInput(&keys, size_of::<INPUT>() as i32) };
    if sent == keys.len() as u32 {
        Ok(())
    } else {
        Err(Error::Refused)
    }
}

/// Whether a key that global shortcuts begin with is held down.
pub fn holds_modifier() -> bool {
    [VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
        .iter()
        .any(|key| unsafe { GetAsyncKeyState(key.0.into()) } < 0)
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

/// Opens the folder it is in, with it selected.
pub fn show_in_folder(path: &Path) -> Result<()> {
    with_item(path, |item| unsafe {
        Ok(SHOpenFolderAndSelectItems(item, None, 0)?)
    })
}

/// Opens exactly this file or folder, as a double-click in File Explorer would.
/// From its path alone, Windows may start `Setup.exe` in place of `Setup`.
pub fn open_item(path: &Path) -> Result<()> {
    let directory = path.parent().map(HSTRING::from);
    with_item(path, |item| {
        execute(SHELLEXECUTEINFOW {
            fMask: SEE_MASK_IDLIST,
            lpIDList: item.cast_mut().cast(),
            lpDirectory: directory
                .as_ref()
                .map_or(PCWSTR::null(), |directory| PCWSTR(directory.as_ptr())),
            ..Default::default()
        })
    })
}

/// Fails if it does not exist.
fn with_item(path: &Path, action: impl FnOnce(*const ITEMIDLIST) -> Result<()>) -> Result<()> {
    let _com = ComGuard::new();
    let mut item = std::ptr::null_mut();
    unsafe {
        SHParseDisplayName(&HSTRING::from(path), None, &mut item, 0, None)?;
        let result = action(item);
        ILFree(Some(item));
        result
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Screenshot {
    Area,
    Window,
}

/// Lets Windows' own Snipping Tool take it. The user can still change to the
/// whole screen there; the protocol has no way to begin with that.
/// See learn.microsoft.com/windows/apps/develop/launch/launch-snipping-tool
pub fn screenshot(kind: Screenshot) -> Result<()> {
    open(&HSTRING::from(snip_address(kind)), None, false)
}

fn snip_address(kind: Screenshot) -> String {
    let mode = match kind {
        Screenshot::Area => "rectangle",
        Screenshot::Window => "window",
    };
    format!(
        "ms-screenclip://capture/image?{mode}&enabledModes=SnippingAllModes&auto-save\
         &user-agent=FluxDock"
    )
}

/// Parts of Windows the widgets and the launcher lead to.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SystemPage {
    About,
    Accessibility,
    Account,
    Apps,
    Battery,
    Bluetooth,
    Camera,
    /// The list of screens and speakers Windows can play to.
    Cast,
    ColorFilters,
    Colors,
    DateTime,
    DefaultApps,
    Display,
    Documents,
    Downloads,
    Hotspot,
    Keyboard,
    Language,
    /// Which programs may know where the computer is.
    Location,
    Microphone,
    Mixer,
    Mouse,
    Music,
    NearbySharing,
    Network,
    NightLight,
    Notifications,
    /// Which programs may read them.
    NotificationAccess,
    NotificationSettings,
    Pictures,
    Printers,
    Privacy,
    QuickSettings,
    Sound,
    StartupApps,
    Storage,
    TaskManager,
    Update,
    Vpn,
    Wallpaper,
    /// The list Windows shows itself, which can ask for a password.
    Wifi,
}

pub fn open_page(page: SystemPage) -> Result<()> {
    let address = match page {
        SystemPage::About => "ms-settings:about",
        SystemPage::Accessibility => "ms-settings:easeofaccess",
        SystemPage::Account => "ms-settings:yourinfo",
        SystemPage::Apps => "ms-settings:appsfeatures",
        SystemPage::Battery => "ms-settings:powersleep",
        SystemPage::Bluetooth => "ms-settings:bluetooth",
        SystemPage::Camera => "ms-settings:privacy-webcam",
        SystemPage::Cast => "ms-settings-connectabledevices:devicediscovery",
        SystemPage::ColorFilters => "ms-settings:easeofaccess-colorfilter",
        SystemPage::Colors => "ms-settings:colors",
        SystemPage::DateTime => "ms-settings:dateandtime",
        SystemPage::DefaultApps => "ms-settings:defaultapps",
        SystemPage::Display => "ms-settings:display",
        SystemPage::Documents => "shell:Personal",
        SystemPage::Downloads => "shell:Downloads",
        SystemPage::Hotspot => "ms-settings:network-mobilehotspot",
        SystemPage::Keyboard => "ms-settings:typing",
        SystemPage::Language => "ms-settings:regionlanguage",
        SystemPage::Location => "ms-settings:privacy-location",
        SystemPage::Microphone => "ms-settings:privacy-microphone",
        SystemPage::Mixer => "ms-settings:apps-volume",
        SystemPage::Mouse => "ms-settings:mousetouchpad",
        SystemPage::Music => "shell:My Music",
        SystemPage::NearbySharing => "ms-settings:crossdevice",
        SystemPage::Network => "ms-settings:network-status",
        SystemPage::NightLight => "ms-settings:nightlight",
        SystemPage::Notifications => "ms-actioncenter:",
        SystemPage::NotificationAccess => "ms-settings:privacy-notifications",
        SystemPage::NotificationSettings => "ms-settings:notifications",
        SystemPage::Pictures => "shell:My Pictures",
        SystemPage::Printers => "ms-settings:printers",
        SystemPage::Privacy => "ms-settings:privacy",
        SystemPage::QuickSettings => "ms-actioncenter:controlcenter/&showFooter=true",
        SystemPage::Sound => "ms-settings:sound",
        SystemPage::StartupApps => "ms-settings:startupapps",
        SystemPage::Storage => "ms-settings:storagesense",
        SystemPage::TaskManager => "shell:System\\taskmgr.exe",
        SystemPage::Update => "ms-settings:windowsupdate",
        SystemPage::Vpn => "ms-settings:network-vpn",
        SystemPage::Wallpaper => "ms-settings:personalization-background",
        SystemPage::Wifi => "ms-availablenetworks:",
    };
    open(&HSTRING::from(address), None, false)
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PowerAction {
    Lock,
    Sleep,
    Hibernate,
    SignOut,
    Restart,
    ShutDown,
}

/// Programs with unsaved work are asked first, as from the Start menu.
pub fn power(action: PowerAction) -> Result<()> {
    let shut_down = |how: &[&str]| -> Result<()> {
        let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        Command::new(Path::new(&windows).join("System32\\shutdown.exe"))
            .args(how)
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()?;
        Ok(())
    };
    match action {
        PowerAction::Lock => Ok(unsafe { LockWorkStation() }?),
        PowerAction::Sleep => unsafe { SetSuspendState(false, false, false) }
            .then_some(())
            .ok_or(Error::Refused),
        PowerAction::Hibernate => unsafe { SetSuspendState(true, false, false) }
            .then_some(())
            .ok_or(Error::Refused),
        PowerAction::SignOut => shut_down(&["/l"]),
        PowerAction::Restart => shut_down(&["/r", "/t", "0"]),
        PowerAction::ShutDown => shut_down(&["/s", "/t", "0"]),
    }
}

/// Opens an address made by `utils::address`, in the program chosen for it.
pub fn open_address(address: &str) -> Result<()> {
    open(&HSTRING::from(address), None, false)
}

/// Starts a program with something to open.
pub(super) fn run(program: &Path, arguments: &str) -> Result<()> {
    let (file, arguments) = (HSTRING::from(program), HSTRING::from(arguments));
    let directory = program.parent().map(HSTRING::from);
    execute(SHELLEXECUTEINFOW {
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(arguments.as_ptr()),
        lpDirectory: directory
            .as_ref()
            .map_or(PCWSTR::null(), |directory| PCWSTR(directory.as_ptr())),
        ..Default::default()
    })
}

/// Opens a file in whatever program the user chose for its type.
pub fn open_file(path: &Path) -> Result<()> {
    open(&HSTRING::from(path), None, false)
}

fn open(file: &HSTRING, directory: Option<HSTRING>, elevated: bool) -> Result<()> {
    let _com = ComGuard::new();
    execute(SHELLEXECUTEINFOW {
        lpVerb: if elevated {
            w!("runas")
        } else {
            PCWSTR::null()
        },
        lpFile: PCWSTR(file.as_ptr()),
        lpDirectory: directory
            .as_ref()
            .map_or(PCWSTR::null(), |directory| PCWSTR(directory.as_ptr())),
        ..Default::default()
    })
}

fn execute(mut info: SHELLEXECUTEINFOW) -> Result<()> {
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask |= SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    info.nShow = SW_SHOWNORMAL.0;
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
    fn asks_for_one_kind_of_screenshot() {
        assert_eq!(
            snip_address(Screenshot::Window),
            "ms-screenclip://capture/image?window&enabledModes=SnippingAllModes&auto-save\
             &user-agent=FluxDock"
        );
        assert!(snip_address(Screenshot::Area).contains("?rectangle&"));
    }

    #[test]
    fn opens_nothing_but_the_very_item() {
        let folder = std::env::temp_dir().join(format!("fluxdock open {}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let name = "it's 100% (odd) & ^new";
        let program = folder.join(format!("{name}.cmd"));
        std::fs::write(&program, "@echo x> ran.txt\r\n").unwrap();
        let ran = folder.join("ran.txt");
        let wait = |tries: u32| {
            (0..tries).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(40));
                ran.exists()
            })
        };
        assert!(open_item(&folder.join(name)).is_err());
        assert!(!wait(50));
        // In its own folder, as in File Explorer.
        open_item(&program).unwrap();
        // A busy computer may take a while to start it.
        assert!(wait(500));
        std::thread::sleep(std::time::Duration::from_millis(300));
        std::fs::remove_dir_all(&folder).unwrap();
    }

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
