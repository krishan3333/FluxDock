//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! The applications installed lately. Windows does not say when one came, so it
//! is read from what an installation leaves behind: a shortcut in the Start
//! menu, or the folder in which an application from the Store keeps its data.

use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use windows::{
    core::w,
    Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD},
};

use crate::applications::LauncherApp;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const NEW_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const MOST: usize = 6;
/// A link that leads back to its own folder would never end.
const DEEPEST: u32 = 4;

/// Identifiers, latest first. Reads a few hundred file dates.
pub fn installed_lately(apps: &[LauncherApp]) -> Vec<String> {
    let folder = |name: &str| env::var_os(name).map(PathBuf::from);
    let mut shortcuts = HashMap::new();
    for root in [folder("ProgramData"), folder("APPDATA")]
        .into_iter()
        .flatten()
    {
        let menu = root.join("Microsoft\\Windows\\Start Menu\\Programs");
        read_shortcuts(&menu, DEEPEST, &mut shortcuts);
    }
    let packages = folder("LOCALAPPDATA").map(|root| root.join("Packages"));
    let since = |app: &LauncherApp| {
        let id = app.id.rsplit_once(':').map_or(&*app.id, |(_, id)| id);
        match id.split_once('!') {
            Some((family, _)) => created(&packages.as_ref()?.join(family)),
            None => shortcuts.get(&app.name.to_lowercase()).copied(),
        }
    };
    newest(apps, since, SystemTime::now(), windows_installed())
}

fn created(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.created().ok()
}

fn read_shortcuts(folder: &Path, deeper: u32, found: &mut HashMap<String, SystemTime>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() {
            if deeper > 0 {
                read_shortcuts(&path, deeper - 1, found);
            }
        } else if path
            .extension()
            .is_some_and(|end| end.eq_ignore_ascii_case("lnk"))
        {
            let at = entry.metadata().and_then(|data| data.created());
            if let (Some(name), Ok(at)) = (path.file_stem(), at) {
                found.insert(name.to_string_lossy().to_lowercase(), at);
            }
        }
    }
}

/// Everything that came with Windows is as old as that.
fn windows_installed() -> SystemTime {
    let (mut seconds, mut size) = (0u32, 4u32);
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            w!("InstallDate"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut seconds).cast()),
            Some(&mut size),
        )
    };
    if read.is_ok() {
        UNIX_EPOCH + Duration::from_secs(seconds.into())
    } else {
        UNIX_EPOCH
    }
}

fn newest(
    apps: &[LauncherApp],
    since: impl Fn(&LauncherApp) -> Option<SystemTime>,
    now: SystemTime,
    windows: SystemTime,
) -> Vec<String> {
    let first = (now - NEW_FOR).max(windows + DAY);
    let mut found: Vec<_> = apps
        .iter()
        .filter_map(|app| Some((since(app)?, app)))
        .filter(|(at, _)| *at >= first)
        .collect();
    found.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    found.truncate(MOST);
    found.into_iter().map(|(_, app)| app.id.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_come_first_and_old_ones_not_at_all() {
        let app = |name: &str| LauncherApp {
            id: name.to_lowercase(),
            name: name.into(),
        };
        let now = UNIX_EPOCH + DAY * 20_000;
        let apps = ["Editor", "Old", "Game", "Unknown"].map(app);
        let ages = HashMap::from([("Editor", 3), ("Game", 1), ("Old", 90)]);
        let since = |app: &LauncherApp| ages.get(&*app.name).map(|days| now - DAY * *days);
        assert_eq!(newest(&apps, since, now, UNIX_EPOCH), ["game", "editor"]);
        // On a computer set up two days ago, only what came after that is new.
        assert_eq!(newest(&apps, since, now, now - DAY * 2), ["game"]);
        let many: Vec<_> = (0..20).map(|index| app(&format!("a{index}"))).collect();
        assert_eq!(newest(&many, |_| Some(now), now, UNIX_EPOCH).len(), MOST);
    }
}
