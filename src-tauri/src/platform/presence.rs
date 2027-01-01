//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//! Which application the user has in front, and whether anyone is there at all.

use std::{
    collections::{HashMap, HashSet},
    mem::size_of,
    path::{Path, PathBuf},
    time::Duration,
};

use windows::Win32::{
    Foundation::HWND,
    System::{
        Power::{CallNtPowerInformation, SystemExecutionState, ES_DISPLAY_REQUIRED},
        SystemInformation::GetTickCount,
    },
    UI::{
        Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
        WindowsAndMessaging::{
            GetAncestor, GetForegroundWindow, GetWindowThreadProcessId, GA_ROOTOWNER,
        },
    },
};

use super::{
    com::ComGuard,
    enumerate::{class_name, is_ours, is_shell_surface},
    identity::{process_details, Resolver},
    processes::Processes,
};
use crate::applications::{AppIdentity, LaunchTarget};

/// Parts of Windows, and the lock screen: nobody uses an application there.
const NOT_APPS: [&str; 8] = [
    "lockapp.exe",
    "logonui.exe",
    "searchhost.exe",
    "searchapp.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "textinputhost.exe",
    "screenclippinghost.exe",
];
/// Folders. Everything else of Explorer is the desktop and the taskbar.
const FOLDERS: [&str; 2] = ["CabinetWClass", "ExploreWClass"];

/// An application the user has in front.
#[derive(Clone, Debug, PartialEq)]
pub struct InFront {
    pub app: AppIdentity,
    /// The file it runs from, by which it is found again in the background.
    /// `None` where that would find something else: parts of Windows, and web
    /// apps, which run inside their browser.
    pub file: Option<String>,
}

pub struct Presence {
    /// For asking the shell about names.
    _com: ComGuard,
    resolver: Resolver,
    processes: Processes,
    /// The last window that was looked at. Most of the time it is still that one.
    last: Option<((isize, u32), InFront)>,
}

impl Presence {
    /// Stays on the thread that makes it.
    pub fn new() -> Self {
        Self {
            _com: ComGuard::new(),
            resolver: Resolver::default(),
            processes: Processes::default(),
            last: None,
        }
    }

    pub fn in_front(&mut self) -> Option<InFront> {
        let window = unsafe { GetForegroundWindow() };
        // A dialog belongs to the window that opened it.
        let window = unsafe { GetAncestor(window, GA_ROOTOWNER) };
        if window.is_invalid() || is_ours(window) || is_shell_surface(window) {
            return None;
        }
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        let key = (window.0 as isize, process);
        if let Some((_, known)) = self.last.as_ref().filter(|(last, _)| *last == key) {
            return Some(known.clone());
        }
        let found = self.identify(window, process)?;
        self.last = Some((key, found.clone()));
        Some(found)
    }

    fn identify(&mut self, window: HWND, process: u32) -> Option<InFront> {
        let (path, package) = process_details(process);
        // Some games let nobody look at them, but their name is no secret.
        let path = path.or_else(|| self.image(process))?;
        let file = file_name(&path)?;
        if !is_application(&file, &class_name(window)) {
            return None;
        }
        let app = self
            .resolver
            .for_window(window)
            .or_else(|| self.resolver.resolve(None, Some(path.clone())))?;
        let itself = match &app.target {
            LaunchTarget::Executable(_) => true,
            LaunchTarget::AppUserModelId(id) => {
                package.is_some_and(|package| package.eq_ignore_ascii_case(id))
            }
        };
        let file = (itself && !is_windows_own(&path)).then_some(file);
        Some(InFront { app, file })
    }

    fn image(&mut self, number: u32) -> Option<PathBuf> {
        let list = self.processes.list();
        let process = list.into_iter().find(|process| process.id.number == number);
        process.map(|process| process.image.into())
    }

    /// Which of the known applications run, with a window or without. `known`
    /// maps their files to their names.
    pub fn running(&mut self, known: &HashMap<String, String>) -> HashSet<String> {
        let mut found = HashSet::new();
        if known.is_empty() {
            return found;
        }
        for process in self.processes.list() {
            let Some(name) = known.get(&process.image.to_lowercase()) else {
                continue;
            };
            if found.contains(name) {
                continue;
            }
            // Two programs may have files of the same name.
            let (path, package) = process_details(process.id.number);
            let named = path.and_then(|path| self.resolver.resolve(package, Some(path)));
            let name = named.map_or_else(|| name.clone(), |app| app.name);
            if known.values().any(|other| *other == name) {
                found.insert(name);
            }
        }
        found
    }
}

fn file_name(path: &Path) -> Option<String> {
    Some(path.file_name()?.to_string_lossy().to_lowercase())
}

fn is_application(file: &str, class: &str) -> bool {
    match file {
        "explorer.exe" => FOLDERS.contains(&class),
        _ => !NOT_APPS.contains(&file),
    }
}

/// These run all the time, or sleep after they were closed.
fn is_windows_own(path: &Path) -> bool {
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let path = path.to_string_lossy().to_lowercase();
    path.starts_with(&format!("{}\\", windows.to_lowercase()))
}

/// How long ago a key or the mouse was last used.
pub fn idle() -> Duration {
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe {
        if !GetLastInputInfo(&mut last).as_bool() {
            return Duration::ZERO;
        }
        // Both start again at zero every 49 days.
        Duration::from_millis(GetTickCount().wrapping_sub(last.dwTime).into())
    }
}

/// Something keeps the screen on, such as a video, a game or a call.
pub fn keeps_screen_on() -> bool {
    let mut state = 0u32;
    let status = unsafe {
        CallNtPowerInformation(
            SystemExecutionState,
            None,
            0,
            Some((&raw mut state).cast()),
            size_of::<u32>() as u32,
        )
    };
    status.is_ok() && state & ES_DISPLAY_REQUIRED.0 != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_own_surfaces_are_no_applications() {
        assert!(is_application("explorer.exe", "CabinetWClass"));
        assert!(!is_application(
            "explorer.exe",
            "XamlExplorerHostIslandWindow"
        ));
        assert!(!is_application("lockapp.exe", "ApplicationFrameWindow"));
        assert!(is_application("game.exe", "Game"));
        assert!(is_windows_own(Path::new("C:\\WINDOWS\\explorer.exe")));
        assert!(!is_windows_own(Path::new("C:\\Windows.old\\a.exe")));
    }

    #[test]
    fn only_known_programs_that_run_are_found() {
        let ours = std::env::current_exe().unwrap();
        let mut presence = Presence::new();
        let name = presence.resolver.resolve(None, Some(ours.clone()));
        let name = name.unwrap().name;
        let file = file_name(&ours).unwrap();
        let known = HashMap::from([
            (file, name.clone()),
            ("no such program.exe".into(), "Gone".into()),
        ]);
        assert_eq!(presence.running(&known), HashSet::from([name]));
        assert!(presence.running(&HashMap::new()).is_empty());
    }

    #[test]
    fn reads_this_computer() {
        println!("{:?} {}", idle(), keeps_screen_on());
        println!("{:?}", Presence::new().in_front());
    }
}
