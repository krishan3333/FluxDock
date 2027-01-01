//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Opens files with an application of the user's choice.

use std::path::{Path, PathBuf};

use windows::{
    core::{w, HSTRING},
    Win32::{
        Storage::EnhancedStorage::{PKEY_Link_Arguments, PKEY_Link_TargetParsingPath},
        System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER},
        UI::Shell::{
            ApplicationActivationManager, Common::ITEMIDLIST, IApplicationActivationManager,
            ILFree, SHCreateShellItemArrayFromIDLists, SHParseDisplayName,
        },
    },
};

use super::{
    actions,
    com::ComGuard,
    identity::{property, shell_item, EXPLORER},
};
use crate::{
    applications::LaunchTarget,
    utils::{Error, Result},
};

/// Showing a file in its folder opens a window for each folder.
const MOST_FOLDERS: usize = 5;

/// Only whole paths are given to a program, never anything it could take for an
/// option or for the end of a name.
fn is_sound(path: &Path) -> bool {
    let text = path.to_string_lossy();
    path.is_absolute() && !text.contains(|sign: char| sign.is_control() || sign == '"')
}

/// One argument, written the way programs for Windows read them.
fn quoted(path: &Path) -> String {
    let path = path.to_string_lossy();
    // These would otherwise take the quote after them along.
    let slashes = path.len() - path.trim_end_matches('\\').len();
    format!("\"{path}{}\"", "\\".repeat(slashes))
}

fn arguments(files: &[PathBuf]) -> String {
    let files: Vec<String> = files.iter().map(|file| quoted(file)).collect();
    files.join(" ")
}

/// `running` is the program of one of its windows, if it has any. Blocks.
pub fn open(target: &LaunchTarget, running: Option<PathBuf>, files: &[PathBuf]) -> Result<()> {
    if files.is_empty() || !files.iter().all(|file| is_sound(file)) {
        return Err(Error::OpenWith);
    }
    let _com = ComGuard::new();
    match target {
        LaunchTarget::AppUserModelId(id) if id == EXPLORER => show(files),
        LaunchTarget::AppUserModelId(id) if id.contains('!') => {
            activate(id, files).map_err(|error| {
                log::warn!("{id} did not open the files: {error}");
                Error::OpenWith
            })
        }
        LaunchTarget::AppUserModelId(_) => {
            let item = shell_item(target)?;
            // A web page that looks like an application, or a tool with a task.
            if property(&item, &PKEY_Link_Arguments).is_some() {
                return Err(Error::OpenWith);
            }
            let program = property(&item, &PKEY_Link_TargetParsingPath)
                .map(PathBuf::from)
                .filter(|program| program.is_file())
                .or(running)
                .ok_or(Error::OpenWith)?;
            actions::run(&program, &arguments(files))
        }
        LaunchTarget::Executable(program) => actions::run(program, &arguments(files)),
    }
}

/// Folders open, and files are shown where they are.
fn show(files: &[PathBuf]) -> Result<()> {
    let mut shown: Vec<&Path> = Vec::new();
    for file in files {
        if file.is_dir() {
            actions::open_item(file)?;
        } else if let Some(folder) = file.parent().filter(|folder| !shown.contains(folder)) {
            actions::show_in_folder(file)?;
            shown.push(folder);
        }
        if shown.len() >= MOST_FOLDERS {
            break;
        }
    }
    Ok(())
}

/// Hands files to a Store application.
fn activate(id: &str, files: &[PathBuf]) -> windows::core::Result<()> {
    struct Places(Vec<*mut ITEMIDLIST>);
    impl Drop for Places {
        fn drop(&mut self) {
            for &place in &self.0 {
                unsafe { ILFree(Some(place)) };
            }
        }
    }
    let mut places = Places(Vec::new());
    unsafe {
        for file in files {
            let mut place = std::ptr::null_mut();
            SHParseDisplayName(&HSTRING::from(file.as_path()), None, &mut place, 0, None)?;
            places.0.push(place);
        }
        let list: Vec<_> = places.0.iter().map(|place| place.cast_const()).collect();
        let items = SHCreateShellItemArrayFromIDLists(&list)?;
        let manager: IApplicationActivationManager =
            CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)?;
        manager.ActivateForFile(&HSTRING::from(id), &items, w!("open"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_stays_one_argument() {
        let files = ["C:\\my files\\a.txt", "D:\\"].map(PathBuf::from);
        assert_eq!(arguments(&files), "\"C:\\my files\\a.txt\" \"D:\\\\\"");
    }

    #[test]
    fn only_whole_paths_are_given_to_programs() {
        let sound = |path: &str| is_sound(Path::new(path));
        assert!(sound("C:\\a.txt") && sound("\\\\server\\share\\a.txt"));
        for bad in ["-switch", "a.txt", "C:a.txt", "C:\\a\" /evil", "C:\\a\nb"] {
            assert!(!sound(bad), "{bad}");
            let program = LaunchTarget::Executable("C:\\never started.exe".into());
            assert!(open(&program, None, &[bad.into()]).is_err());
        }
    }

    #[test]
    fn a_program_gets_the_file() {
        let folder = std::env::temp_dir().join(format!("fluxdock with {}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("copy it.cmd");
        std::fs::write(&program, "@copy %1 \"%~dp0done.txt\" >nul\r\n").unwrap();
        let file = folder.join("a file.txt");
        std::fs::write(&file, "sample").unwrap();
        open(&LaunchTarget::Executable(program), None, &[file]).unwrap();
        let done = folder.join("done.txt");
        let arrived = (0..500).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(40));
            std::fs::read(&done).is_ok_and(|text| text == b"sample")
        });
        assert!(arrived);
        std::thread::sleep(std::time::Duration::from_millis(300));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
