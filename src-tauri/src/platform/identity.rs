//! Works out which application a window or shortcut belongs to.

use std::{
    collections::HashMap,
    ffi::c_void,
    fs,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};

use windows::{
    core::{w, HSTRING, PWSTR},
    Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, HWND, PROPERTYKEY},
        Storage::{
            EnhancedStorage::{
                PKEY_AppUserModel_ID, PKEY_Link_Arguments, PKEY_Link_TargetParsingPath,
            },
            FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
            Packaging::Appx::GetApplicationUserModelId,
        },
        System::{
            Com::StructuredStorage::PropVariantToStringAlloc,
            Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
        UI::{
            Shell::{
                IShellItem2,
                PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
                SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY,
            },
            WindowsAndMessaging::GetWindowThreadProcessId,
        },
    },
};

use super::com::{take_string, ComGuard};
use crate::applications::{AppIdentity, LaunchTarget};

pub(super) const EXPLORER: &str = "Microsoft.Windows.Explorer";

type Clues = (Option<String>, Option<PathBuf>);

/// Identifies applications, remembering answers because the shell is slow.
#[derive(Default)]
pub struct Resolver {
    known: HashMap<Clues, Option<AppIdentity>>,
}

impl Resolver {
    pub fn for_window(&mut self, hwnd: HWND) -> Option<AppIdentity> {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        let (executable, package_id) = process_details(pid);
        let model_id = window_model_id(hwnd).or(package_id);
        self.resolve(model_id, executable)
    }

    pub(super) fn resolve(
        &mut self,
        id: Option<String>,
        executable: Option<PathBuf>,
    ) -> Option<AppIdentity> {
        self.known
            .entry((id, executable))
            .or_insert_with_key(|(id, executable)| identify(id.as_deref(), executable.as_deref()))
            .clone()
    }
}

fn identify(model_id: Option<&str>, executable: Option<&Path>) -> Option<AppIdentity> {
    let file_name = executable
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().to_lowercase());
    let model_id = match file_name.as_deref() {
        Some("explorer.exe") => Some(EXPLORER),
        _ => model_id,
    };

    let mut shell_name = None;
    if let Some(id) = model_id {
        if let Ok(item) = shell_item(&LaunchTarget::AppUserModelId(id.to_owned())) {
            let name = unsafe { item.GetDisplayName(SIGDN_NORMALDISPLAY) }
                .ok()
                .and_then(take_string);
            // An ordinary program is better identified by its executable: some
            // of its windows may not carry an id. An id that starts something
            // else, such as a web app hosted by a browser, stands by itself.
            let is_plain_program = property(&item, &PKEY_Link_Arguments).is_none()
                && property(&item, &PKEY_Link_TargetParsingPath)
                    .is_some_and(|target| same_path(Path::new(&target), executable));
            if !is_plain_program {
                return Some(AppIdentity {
                    id: format!("app:{}", id.to_lowercase()),
                    name: name.unwrap_or_else(|| id.to_owned()),
                    target: LaunchTarget::AppUserModelId(id.to_owned()),
                });
            }
            shell_name = name;
        }
    }

    // A frame whose application is not known yet; a later event will name it.
    if file_name.as_deref() == Some("applicationframehost.exe") {
        return None;
    }
    let executable = executable?;
    Some(AppIdentity {
        id: format!("exe:{}", executable.to_string_lossy().to_lowercase()),
        name: shell_name
            .or_else(|| file_description(executable))
            .or_else(|| Some(executable.file_stem()?.to_string_lossy().into_owned()))?,
        target: LaunchTarget::Executable(executable.to_owned()),
    })
}

/// Names a Start Menu entry the way `identify` names its windows.
/// `executable` is given only when the entry simply starts that program.
pub(super) fn start_menu_identity(
    model_id: String,
    name: String,
    executable: Option<PathBuf>,
) -> AppIdentity {
    match executable.filter(|_| model_id != EXPLORER) {
        Some(path) => AppIdentity {
            id: format!("exe:{}", path.to_string_lossy().to_lowercase()),
            name,
            target: LaunchTarget::Executable(path),
        },
        None => AppIdentity {
            id: format!("app:{}", model_id.to_lowercase()),
            name,
            target: LaunchTarget::AppUserModelId(model_id),
        },
    }
}

fn same_path(a: &Path, b: Option<&Path>) -> bool {
    b.is_some_and(|b| a.as_os_str().eq_ignore_ascii_case(b.as_os_str()))
}

/// The shell's representation of an application, used for its name and icon.
pub(super) fn shell_item(target: &LaunchTarget) -> windows::core::Result<IShellItem2> {
    let name = match target {
        LaunchTarget::AppUserModelId(id) => HSTRING::from(format!("shell:AppsFolder\\{id}")),
        LaunchTarget::Executable(path) => HSTRING::from(path.as_path()),
    };
    unsafe { SHCreateItemFromParsingName(&name, None) }
}

pub(super) fn property(item: &IShellItem2, key: &PROPERTYKEY) -> Option<String> {
    unsafe { item.GetString(key) }.ok().and_then(take_string)
}

pub(super) fn window_model_id(hwnd: HWND) -> Option<String> {
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
        let value = store.GetValue(&PKEY_AppUserModel_ID).ok()?;
        PropVariantToStringAlloc(&value).ok().and_then(take_string)
    }
}

struct Process(HANDLE);

impl Drop for Process {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Executable path and, for packaged processes, the AppUserModelID.
pub(super) fn process_details(pid: u32) -> (Option<PathBuf>, Option<String>) {
    let Ok(process) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
    else {
        return (None, None);
    };
    let process = Process(process);

    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    let executable = unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut length,
        )
    }
    .ok()
    .map(|()| std::ffi::OsString::from_wide(&path[..length as usize]).into());

    let mut id = [0u16; 256];
    let mut length = id.len() as u32;
    let status =
        unsafe { GetApplicationUserModelId(process.0, &mut length, Some(PWSTR(id.as_mut_ptr()))) };
    let model_id = (status == ERROR_SUCCESS && length > 1)
        .then(|| String::from_utf16_lossy(&id[..length as usize - 1]));

    (executable, model_id)
}

/// The friendly name a program gives itself in its version information.
fn file_description(path: &Path) -> Option<String> {
    let path = HSTRING::from(path);
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()).ok()?;

        let mut value: *mut c_void = std::ptr::null_mut();
        let mut length = 0;
        let block = data.as_ptr().cast();
        if !VerQueryValueW(
            block,
            w!("\\VarFileInfo\\Translation"),
            &mut value,
            &mut length,
        )
        .as_bool()
            || length < 4
        {
            return None;
        }
        let [language, codepage] = value.cast::<[u16; 2]>().read_unaligned();
        let query = HSTRING::from(format!(
            "\\StringFileInfo\\{language:04x}{codepage:04x}\\FileDescription"
        ));
        if !VerQueryValueW(block, &query, &mut value, &mut length).as_bool() || length == 0 {
            return None;
        }
        let text = std::slice::from_raw_parts(value.cast::<u16>(), length as usize);
        let text = String::from_utf16_lossy(text);
        let text = text.trim_matches(|c: char| c == '\0' || c.is_whitespace());
        (!text.is_empty()).then(|| text.to_owned())
    }
}

/// File Explorer plus whatever the user pinned to the Windows taskbar, so the
/// dock is useful the first time it opens. Read only.
pub fn initial_pins() -> Vec<AppIdentity> {
    let _com = ComGuard::new();
    let mut resolver = Resolver::default();
    let mut pins: Vec<_> = resolver
        .resolve(Some(EXPLORER.to_owned()), None)
        .into_iter()
        .collect();

    let shortcuts = std::env::var_os("APPDATA")
        .map(|roaming| {
            Path::new(&roaming).join("Microsoft/Internet Explorer/Quick Launch/User Pinned/TaskBar")
        })
        .and_then(|directory| fs::read_dir(directory).ok());
    for entry in shortcuts.into_iter().flatten().flatten() {
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
        {
            continue;
        }
        let Some(app) = shortcut_target(&mut resolver, &path) else {
            continue;
        };
        if !pins.iter().any(|pin| pin.id == app.id) {
            pins.push(app);
        }
    }
    pins
}

fn shortcut_target(resolver: &mut Resolver, shortcut: &Path) -> Option<AppIdentity> {
    let item: IShellItem2 =
        unsafe { SHCreateItemFromParsingName(&HSTRING::from(shortcut), None) }.ok()?;
    let executable = property(&item, &PKEY_Link_TargetParsingPath)
        .map(PathBuf::from)
        .filter(|path| path.is_file());
    let app = resolver.resolve(property(&item, &PKEY_AppUserModel_ID), executable)?;
    // The dock does not store arguments, so a shortcut that needs them would
    // start the wrong thing.
    let needs_arguments = property(&item, &PKEY_Link_Arguments).is_some();
    (!needs_arguments || matches!(app.target, LaunchTarget::AppUserModelId(_))).then_some(app)
}
