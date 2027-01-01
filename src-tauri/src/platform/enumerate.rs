//! Finds the windows a user would call "open applications".

use std::mem::size_of;

use windows::{
    core::BOOL,
    Win32::{
        Foundation::{HWND, LPARAM},
        Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
        System::Threading::GetCurrentProcessId,
        UI::WindowsAndMessaging::{
            EnumWindows, GetAncestor, GetClassNameW, GetForegroundWindow, GetWindow,
            GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
            IsIconic, IsWindowVisible, GA_ROOTOWNER, GWL_EXSTYLE, GW_OWNER, WS_EX_APPWINDOW,
            WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        },
    },
};

use super::{handle, identity::Resolver};
use crate::applications::{RunningWindow, WindowInfo};

/// Shell surfaces that are visible top-level windows but not applications.
const SHELL_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
];

/// The facts that decide whether a window belongs in a task list.
#[derive(Clone, Copy, Default)]
struct Traits {
    visible: bool,
    cloaked: bool,
    owned: bool,
    tool: bool,
    no_activate: bool,
    /// The window explicitly asks to be listed.
    app_window: bool,
}

impl Traits {
    fn of(hwnd: HWND) -> Self {
        let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
        Self {
            visible: unsafe { IsWindowVisible(hwnd) }.as_bool(),
            cloaked: is_cloaked(hwnd),
            owned: unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|owner| !owner.is_invalid()),
            tool: style & WS_EX_TOOLWINDOW.0 != 0,
            no_activate: style & WS_EX_NOACTIVATE.0 != 0,
            app_window: style & WS_EX_APPWINDOW.0 != 0,
        }
    }

    /// The same rules the Windows taskbar follows.
    fn is_listed(self) -> bool {
        self.visible
            && !self.cloaked
            && (self.app_window || !(self.owned || self.tool || self.no_activate))
    }
}

/// Suspended Store apps and windows on other virtual desktops are "visible" but
/// cloaked by the compositor.
fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        )
    }
    .is_ok()
        && cloaked != 0
}

pub(super) fn title(hwnd: HWND) -> String {
    let length = unsafe { GetWindowTextLengthW(hwnd) };
    let mut buffer = vec![0u16; length.max(0) as usize + 1];
    let copied = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..copied.max(0) as usize])
}

pub(super) fn class_name(hwnd: HWND) -> String {
    let mut buffer = [0u16; 128];
    let copied = unsafe { GetClassNameW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..copied.max(0) as usize])
}

pub(super) fn is_ours(hwnd: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid == unsafe { GetCurrentProcessId() }
}

pub(super) fn is_shell_surface(hwnd: HWND) -> bool {
    SHELL_CLASSES.contains(&class_name(hwnd).as_str())
}

unsafe extern "system" fn collect(hwnd: HWND, windows: LPARAM) -> BOOL {
    // SAFETY: `open_windows` passes a pointer to a vector that outlives the call.
    let windows = unsafe { &mut *(windows.0 as *mut Vec<HWND>) };
    windows.push(hwnd);
    true.into()
}

/// Whether a window would be listed, without working out whose it is.
pub(super) fn is_application(hwnd: HWND) -> bool {
    Traits::of(hwnd).is_listed() && !is_ours(hwnd) && !is_shell_surface(hwnd)
}

/// Remembers the active window while the dock itself has focus.
#[derive(Default)]
pub struct WindowLister {
    resolver: Resolver,
    foreground: Option<HWND>,
}

impl WindowLister {
    /// Open application windows, topmost first.
    pub fn open_windows(&mut self) -> Vec<RunningWindow> {
        let mut handles: Vec<HWND> = Vec::with_capacity(256);
        if let Err(error) = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut handles as isize)) }
        {
            log::warn!("Could not list windows: {error}");
        }

        let foreground = unsafe { GetForegroundWindow() };
        if foreground.is_invalid() || !is_ours(foreground) {
            // A dialog counts as its owner being active.
            let root = unsafe { GetAncestor(foreground, GA_ROOTOWNER) };
            self.foreground = [root, foreground].into_iter().find(|h| !h.is_invalid());
        }

        handles
            .into_iter()
            .filter(|&hwnd| is_application(hwnd))
            .filter_map(|hwnd| {
                let title = title(hwnd);
                if title.is_empty() {
                    return None;
                }
                Some(RunningWindow {
                    app: self.resolver.for_window(hwnd)?,
                    window: WindowInfo {
                        handle: handle(hwnd),
                        title,
                        minimized: unsafe { IsIconic(hwnd) }.as_bool(),
                        active: self.foreground == Some(hwnd),
                        attention: false,
                    },
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Traits;

    const NORMAL: Traits = Traits {
        visible: true,
        cloaked: false,
        owned: false,
        tool: false,
        no_activate: false,
        app_window: false,
    };

    #[test]
    fn ordinary_windows_are_listed() {
        assert!(NORMAL.is_listed());
    }

    #[test]
    fn hidden_cloaked_and_helper_windows_are_not() {
        for traits in [
            Traits {
                visible: false,
                ..NORMAL
            },
            Traits {
                cloaked: true,
                ..NORMAL
            },
            Traits {
                owned: true,
                ..NORMAL
            },
            Traits {
                tool: true,
                ..NORMAL
            },
            Traits {
                no_activate: true,
                ..NORMAL
            },
        ] {
            assert!(!traits.is_listed());
        }
    }

    #[test]
    fn app_window_style_overrides_helper_styles_but_not_visibility() {
        let forced = Traits {
            app_window: true,
            owned: true,
            tool: true,
            ..NORMAL
        };
        assert!(forced.is_listed());
        assert!(!Traits {
            visible: false,
            ..forced
        }
        .is_listed());
    }
}
