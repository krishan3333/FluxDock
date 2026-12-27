//! Installed applications, from the shell's Applications folder.
//!
//! The shell builds this folder from the Start Menu shortcuts of the user and
//! the computer, plus every Store and web application.

use std::path::{Path, PathBuf};

use windows::core::Interface;
use windows::Win32::{
    Storage::EnhancedStorage::{PKEY_Link_Arguments, PKEY_Link_TargetParsingPath},
    UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItem2,
        SHGetKnownFolderItem, KF_FLAG_DEFAULT, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    },
};

use super::{
    com::{take_string, ComGuard},
    identity::{property, shell_item, start_menu_identity},
};
use crate::{
    applications::{is_worth_listing, AppIdentity, LaunchTarget},
    utils::Result,
};

/// Everything the user could launch, in no particular order. Slow: it asks the
/// shell about hundreds of shortcuts.
pub fn installed() -> Result<Vec<AppIdentity>> {
    let _com = ComGuard::new();
    let mut apps = Vec::new();
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut next = [None];
            // Reports the end with a success code and an empty slot.
            if items.Next(&mut next, None).is_err() {
                break;
            }
            let [Some(item)] = next else { break };
            apps.extend(item.cast().ok().and_then(|item| describe(&item)));
        }
    }
    Ok(apps)
}

/// The application with this AppUserModelID, if it can be started.
pub fn find(id: &str) -> Option<AppIdentity> {
    if id.is_empty() {
        return None; // The shell would answer with the folder itself.
    }
    let _com = ComGuard::new();
    describe(&shell_item(&LaunchTarget::AppUserModelId(id.to_owned())).ok()?)
}

fn describe(item: &IShellItem2) -> Option<AppIdentity> {
    let name = unsafe { item.GetDisplayName(SIGDN_NORMALDISPLAY) }
        .ok()
        .and_then(take_string)?;
    let id = unsafe { item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) }
        .ok()
        .and_then(take_string)?;
    let target = property(item, &PKEY_Link_TargetParsingPath);
    if !is_worth_listing(&name, target.as_deref()) {
        return None;
    }
    // A program started without arguments is known by its path, the same way
    // its windows are, so that the dock and the launcher agree on what it is.
    let executable = target.map(PathBuf::from).filter(|path| {
        is_program(path) && path.is_file() && property(item, &PKEY_Link_Arguments).is_none()
    });
    Some(start_menu_identity(id, name, executable))
}

fn is_program(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_applications_on_this_computer() {
        let apps = installed().unwrap();
        assert!(apps.len() > 10, "only {} found", apps.len());
        assert!(apps.iter().all(|app| !app.name.is_empty()));
        assert!(apps
            .iter()
            .any(|app| app.id == "app:microsoft.windows.explorer"));
    }

    #[test]
    fn finds_one_by_its_id() {
        let explorer = find("Microsoft.Windows.Explorer").unwrap();
        assert_eq!(explorer.id, "app:microsoft.windows.explorer");
        assert!(find("Nothing.Like.This").is_none());
        assert!(find("").is_none());
    }
}
