//! The files opened lately, from the list Windows keeps itself. It is empty when
//! the user turned that off in Windows.

use std::{
    env, fs,
    path::{Component, Path, PathBuf, Prefix},
    time::SystemTime,
};

use windows::{
    core::{Interface, HSTRING},
    Win32::{
        Storage::FileSystem::{GetDriveTypeW, WIN32_FIND_DATAW},
        System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ},
        UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH},
    },
};

use super::com::ComGuard;

/// Shortcuts looked at, as many of them lead nowhere by now.
const LOOKED_AT: usize = 60;
/// From `winbase.h`.
const DRIVE_FIXED: u32 = 3;

/// Files that are still there, latest first.
pub fn recent_files(most: usize) -> Vec<PathBuf> {
    let Some(folder) = env::var_os("APPDATA") else {
        return Vec::new();
    };
    let folder = Path::new(&folder).join("Microsoft\\Windows\\Recent");
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut links: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .filter(|(_, path)| {
            path.extension()
                .is_some_and(|end| end.eq_ignore_ascii_case("lnk"))
        })
        .collect();
    links.sort_by(|a, b| b.cmp(a));
    let _com = ComGuard::new();
    let mut found: Vec<PathBuf> = Vec::new();
    for (_, link) in links.into_iter().take(LOOKED_AT) {
        let Ok(path) = target(&link) else { continue };
        if on_this_computer(&path) && path.is_file() && !found.contains(&path) {
            found.push(path);
        }
        if found.len() == most {
            break;
        }
    }
    found
}

/// Where a shortcut leads, without looking for a file that has moved.
fn target(link: &Path) -> windows::core::Result<PathBuf> {
    unsafe {
        let shortcut: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = shortcut.cast()?;
        file.Load(&HSTRING::from(link), STGM_READ)?;
        let mut path = [0u16; 1024];
        let mut data = WIN32_FIND_DATAW::default();
        shortcut.GetPath(&mut path, &mut data, SLGP_RAWPATH.0 as u32)?;
        let length = path.iter().position(|unit| *unit == 0).unwrap_or(0);
        Ok(String::from_utf16_lossy(&path[..length]).into())
    }
}

/// Drives elsewhere can take minutes to say that they are not there.
fn on_this_computer(path: &Path) -> bool {
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return false;
    };
    let root = HSTRING::from(format!("{}:\\", char::from(letter)));
    unsafe { GetDriveTypeW(&root) == DRIVE_FIXED }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_no_drive_that_is_elsewhere() {
        assert!(on_this_computer(Path::new("C:\\a.txt")));
        assert!(!on_this_computer(Path::new("\\\\server\\share\\a.txt")));
        assert!(!on_this_computer(Path::new("a.txt")));
        assert!(!on_this_computer(Path::new("")));
    }

    #[test]
    #[ignore = "reads the list of this account, and prints only how long it is"]
    fn reads_the_list() {
        println!("{} recent files", recent_files(10).len());
    }
}
