//! Which programs use the microphone or the camera right now.
//!
//! Windows writes this down for its own privacy settings, and tells when that
//! changes. Nothing is recorded or opened here.

use std::{path::Path, thread, time::Duration};

use windows::{
    core::HSTRING,
    Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE},
        System::{
            Registry::{
                RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER,
                KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME,
            },
            Threading::{CreateEventW, WaitForSingleObject, INFINITE},
        },
    },
};

use super::{com::ComGuard, identity::Resolver, registry, tray_apps};
use crate::{island::InUse, utils::Result};

const STORE: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore";
/// Ordinary programs are listed below this, by their path.
const PROGRAMS: &str = "NonPackaged";
/// Several values change together.
const SETTLE: Duration = Duration::from_millis(150);

/// Calls `handler` now and after every change, on a thread of its own.
pub fn watch(handler: impl Fn(InUse) + Send + 'static) -> Result<()> {
    thread::Builder::new()
        .name("privacy".into())
        .spawn(move || {
            let _com = ComGuard::new();
            if let Err(error) = run(handler) {
                log::warn!("Use of the microphone and camera will go unnoticed: {error}");
            }
        })?;
    Ok(())
}

fn run(handler: impl Fn(InUse)) -> Result<()> {
    let mut resolver = Resolver::default();
    unsafe {
        let mut key = HKEY::default();
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(STORE),
            None,
            KEY_NOTIFY,
            &mut key,
        )
        .ok()?;
        let changed: HANDLE = CreateEventW(None, false, false, None)?;
        loop {
            // Asked for before reading, so that no change falls in between.
            let filter = REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME;
            let status = RegNotifyChangeKeyValue(key, true, filter, Some(changed), true);
            if status != ERROR_SUCCESS {
                let _ = CloseHandle(changed);
                let _ = RegCloseKey(key);
                return Ok(status.ok()?);
            }
            handler(InUse {
                microphone: users("microphone", &mut resolver),
                camera: users("webcam", &mut resolver),
            });
            WaitForSingleObject(changed, INFINITE);
            thread::sleep(SETTLE);
        }
    }
}

/// The names of the programs that use it, each once.
fn users(device: &str, resolver: &mut Resolver) -> Vec<String> {
    let device = format!("{STORE}\\{device}");
    let programs = format!("{device}\\{PROGRAMS}");
    let mut names: Vec<String> = Vec::new();
    for key in registry::subkeys(&device) {
        if key != PROGRAMS && in_use(&format!("{device}\\{key}")) {
            names.push(package_name(&key, resolver));
        }
    }
    for key in registry::subkeys(&programs) {
        if !in_use(&format!("{programs}\\{key}")) {
            continue;
        }
        let path = key.replace('#', "\\");
        // A program that crashed never says that it has stopped.
        if tray_apps::is_running(Path::new(&path)) {
            names.extend(
                resolver
                    .resolve(None, Some(path.into()))
                    .map(|app| app.name),
            );
        }
    }
    names.sort();
    names.dedup();
    names
}

fn in_use(key: &str) -> bool {
    let time = |name| registry::long_number(key, name);
    is_open(time("LastUsedTimeStart"), time("LastUsedTimeStop"))
}

/// It has started, and not stopped since.
fn is_open(start: Option<u64>, stop: Option<u64>) -> bool {
    start.is_some_and(|start| start != 0) && stop == Some(0)
}

/// Most packages call their application `App`.
fn package_name(family: &str, resolver: &mut Resolver) -> String {
    let id = format!("{family}!App");
    match resolver.resolve(Some(id.clone()), None) {
        Some(app) if app.name != id => app.name,
        _ => plain_name(family),
    }
}

/// `Microsoft.WindowsCamera_8wekyb3d8bbwe` becomes `WindowsCamera`.
fn plain_name(family: &str) -> String {
    let name = family.split('_').next().unwrap_or(family);
    name.rsplit('.').next().unwrap_or(name).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_is_in_use_until_it_was_stopped() {
        assert!(is_open(Some(5), Some(0)));
        assert!(!is_open(Some(5), Some(6)));
        assert!(!is_open(Some(0), Some(0)));
        assert!(!is_open(None, None) && !is_open(Some(5), None));
    }

    #[test]
    fn packages_have_a_readable_name() {
        assert_eq!(
            plain_name("Microsoft.WindowsCamera_8wekyb3d8bbwe"),
            "WindowsCamera"
        );
        assert_eq!(plain_name("Something"), "Something");
    }

    #[test]
    fn reads_this_computer() {
        let mut resolver = Resolver::default();
        for device in ["microphone", "webcam"] {
            println!("{device}: {:?}", users(device, &mut resolver));
        }
    }
}
