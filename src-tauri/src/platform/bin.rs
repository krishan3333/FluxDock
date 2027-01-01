//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Windows' Recycle Bin. Windows does everything itself, with its own questions;
//! this only asks it to, and hears when something went in or came out.

use std::{
    cell::RefCell,
    mem::size_of,
    path::{Component, Path, PathBuf, Prefix},
    sync::mpsc,
    thread,
};

use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::{
            Com::{CoCreateInstance, CLSCTX_ALL},
            LibraryLoader::GetModuleHandleW,
        },
        UI::{
            Shell::{
                FOLDERID_RecycleBinFolder, FileOperation, IFileOperation, ILFree, IShellItem,
                SHCNRF_ShellLevel, SHChangeNotifyDeregister, SHChangeNotifyEntry,
                SHChangeNotifyRegister, SHCreateItemFromParsingName, SHDefExtractIconW,
                SHEmptyRecycleBinW, SHGetKnownFolderIDList, SHQueryRecycleBinW, FOFX_ADDUNDORECORD,
                FOFX_RECYCLEONDELETE, FOF_ALLOWUNDO, FOF_WANTNUKEWARNING, SHCNE_CREATE,
                SHCNE_DELETE, SHCNE_MKDIR, SHCNE_RENAMEFOLDER, SHCNE_RENAMEITEM, SHCNE_RMDIR,
                SHCNE_UPDATEDIR, SHCNE_UPDATEITEM, SHQUERYRBINFO,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, DispatchMessageW,
                GetMessageW, KillTimer, PostMessageW, PostQuitMessage, RegisterClassW, SetTimer,
                HICON, HWND_MESSAGE, MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE,
                WM_DESTROY, WM_TIMER, WNDCLASSW,
            },
        },
    },
};

use super::{actions, com::ComGuard, handle, hwnd, icons, registry};
use crate::utils::{Error, Result};

/// The pictures the user's theme or icon settings chose for it.
const ICON_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\CLSID\\\
                        {645FF040-5081-101B-9F08-00AA002F954E}\\DefaultIcon";
/// Windows' own ones.
const ICON_FILE: &str = "%SystemRoot%\\System32\\imageres.dll";
const FULL_ICON: i32 = -54;
const EMPTY_ICON: i32 = -55;
const ICON_SIZE: u32 = 96;
/// Where each drive keeps what was thrown away.
const FOLDER: &str = "$Recycle.Bin";
/// Many files deleted at once are one piece of news.
const SETTLE_MS: u32 = 400;

const CHANGED: u32 = WM_APP + 1;
const SETTLE_TIMER: usize = 1;

/// Whether anything is in it, on any drive.
pub fn is_full() -> Result<bool> {
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) }?;
    let items = info.i64NumItems;
    Ok(items > 0)
}

pub fn open() -> Result<()> {
    actions::open_address("shell:RecycleBinFolder")
}

/// Empties it once Windows' own question is answered with yes. Blocks until then.
pub fn empty() -> Result<()> {
    let _com = ComGuard::new();
    if !is_full()? {
        return Ok(());
    }
    // A "no" is an error to Windows, but not to anybody else.
    if let Err(error) = unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), 0) } {
        log::info!("The Recycle Bin was not emptied: {error}");
    }
    Ok(())
}

/// Whether this may be thrown away from here: a whole path to something on a
/// drive, never a drive itself, nor what is in the bin already, because that
/// would be gone for good. Windows leaves out a dot or space at the end of a
/// name, and would take the file beside it.
fn is_recyclable(path: &Path) -> bool {
    let unclear = |part: &std::ffi::OsStr| part.to_string_lossy().ends_with(['.', ' ']);
    let fine = |part: Component| match part {
        Component::Prefix(prefix) => {
            matches!(prefix.kind(), Prefix::Disk(_) | Prefix::UNC(..))
        }
        Component::RootDir => true,
        Component::Normal(name) => !name.eq_ignore_ascii_case(FOLDER) && !unclear(name),
        Component::CurDir | Component::ParentDir => false,
    };
    path.is_absolute()
        && path.file_name().is_some()
        && path.components().all(fine)
        && !unclear(path.as_os_str())
}

/// Moves files into it, all or none. Windows asks first about any it could only
/// delete for good, such as those on a network drive. Blocks meanwhile.
pub fn recycle(paths: &[PathBuf]) -> Result<()> {
    if paths.is_empty() || !paths.iter().all(|path| is_recyclable(path)) {
        return Err(Error::NotRecyclable);
    }
    let _com = ComGuard::new();
    unsafe {
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        operation.SetOperationFlags(
            FOF_ALLOWUNDO | FOF_WANTNUKEWARNING | FOFX_RECYCLEONDELETE | FOFX_ADDUNDORECORD,
        )?;
        for path in paths {
            let item: IShellItem =
                SHCreateItemFromParsingName(&HSTRING::from(path.as_path()), None)?;
            operation.DeleteItem(&item, None)?;
        }
        let done = operation.PerformOperations();
        // The user may have answered one of Windows' questions with no.
        if operation.GetAnyOperationsAborted()?.as_bool() {
            return Ok(());
        }
        Ok(done?)
    }
}

/// Its picture as a PNG.
pub fn icon_png(full: bool) -> Result<Vec<u8>> {
    let (value, index) = if full {
        ("full", FULL_ICON)
    } else {
        ("empty", EMPTY_ICON)
    };
    let chosen = registry::text(ICON_KEY, value).and_then(|value| icon_place(&value));
    let usual = (expand(ICON_FILE), index);
    chosen
        .into_iter()
        .chain([usual])
        .find_map(|(file, index)| {
            extract_icon(Path::new(&file), index, ICON_SIZE)
                .inspect_err(|error| log::warn!("No picture of the Recycle Bin: {error}"))
                .ok()
        })
        .ok_or_else(|| Error::Icon("Windows has none".into()))
}

/// Reads an icon out of a program, library or icon file. None of its code runs.
pub(super) fn extract_icon(file: &Path, index: i32, size: u32) -> Result<Vec<u8>> {
    let mut icon = HICON::default();
    let name = HSTRING::from(file);
    let found = unsafe { SHDefExtractIconW(&name, index, 0, Some(&mut icon), None, size) };
    if found.is_err() || icon.is_invalid() {
        return Err(Error::Icon("the file has none".into()));
    }
    let picture = icons::from_handle(icon);
    unsafe {
        let _ = DestroyIcon(icon);
    }
    icons::encode(&picture?)
}

/// The file and number in a registry value such as `C:\a.dll,-55`.
fn icon_place(value: &str) -> Option<(String, i32)> {
    let numbered = value
        .rsplit_once(',')
        .and_then(|(path, index)| Some((path, index.trim().parse().ok()?)));
    let (path, index) = numbered.unwrap_or((value, 0));
    let path = expand(path.trim().trim_matches('"'));
    (!path.is_empty()).then_some((path, index))
}

/// Fills in variables such as `%SystemRoot%`. Unknown ones stay as they are.
pub(super) fn expand(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        let value = after.split_once('%').and_then(|(name, next)| {
            let value = std::env::var(name).ok().filter(|_| !name.is_empty())?;
            Some((value, next))
        });
        if let Some((value, next)) = value {
            out.push_str(&value);
            rest = next;
        } else {
            out.push('%');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Hears of changes for as long as it lives.
pub struct Watch(i64);

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = unsafe { PostMessageW(Some(hwnd(self.0)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

thread_local! {
    static HANDLER: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Calls `handler` once for a start, and once things settle after every change.
pub fn watch(handler: impl Fn() + Send + 'static) -> Result<Watch> {
    let (sender, started) = mpsc::channel();
    thread::Builder::new()
        .name("recycle-bin".into())
        .spawn(move || {
            let _com = ComGuard::new();
            match listen() {
                Ok((window, registration)) => {
                    handler();
                    HANDLER.set(Some(Box::new(handler)));
                    let _ = sender.send(Ok(Watch(handle(window))));
                    let mut message = MSG::default();
                    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
                        unsafe { DispatchMessageW(&message) };
                    }
                    let _ = unsafe { SHChangeNotifyDeregister(registration) };
                    HANDLER.set(None);
                }
                Err(error) => {
                    let _ = sender.send(Err(error.into()));
                }
            }
        })?;
    started.recv().unwrap_or(Err(Error::Refused))
}

fn listen() -> windows::core::Result<(HWND, u32)> {
    unsafe {
        let class = w!("FluxDockRecycleBin");
        // Fails when it is there already from an earlier time.
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: GetModuleHandleW(None)?.into(),
            lpszClassName: class,
            ..Default::default()
        });
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            None,
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )?;
        register(window)
            .map(|registration| (window, registration))
            .inspect_err(|_| {
                let _ = DestroyWindow(window);
            })
    }
}

unsafe fn register(window: HWND) -> windows::core::Result<u32> {
    let events = SHCNE_CREATE.0
        | SHCNE_DELETE.0
        | SHCNE_MKDIR.0
        | SHCNE_RMDIR.0
        | SHCNE_RENAMEITEM.0
        | SHCNE_RENAMEFOLDER.0
        | SHCNE_UPDATEITEM.0
        | SHCNE_UPDATEDIR.0;
    let folder = SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, 0, None)?;
    let entry = SHChangeNotifyEntry {
        pidl: folder,
        fRecursive: true.into(),
    };
    // What the message points to belongs to Windows and is never read here.
    let id = SHChangeNotifyRegister(window, SHCNRF_ShellLevel, events as i32, CHANGED, 1, &entry);
    ILFree(Some(folder));
    if id == 0 {
        Err(windows::core::Error::from_thread())
    } else {
        Ok(id)
    }
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        CHANGED => {
            SetTimer(Some(window), SETTLE_TIMER, SETTLE_MS, None);
        }
        WM_TIMER => {
            let _ = KillTimer(Some(window), SETTLE_TIMER);
            HANDLER.with_borrow(|handler| {
                if let Some(handler) = handler {
                    handler();
                }
            });
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(window, message, wparam, lparam),
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recyclable(path: &str) -> bool {
        is_recyclable(Path::new(path))
    }

    #[test]
    fn only_files_and_folders_are_thrown_away() {
        assert!(recyclable("C:\\a.txt") && recyclable("D:\\photos\\2024"));
        assert!(recyclable("\\\\server\\share\\a.txt"));
        for drive in ["C:\\", "\\\\server\\share", "\\\\server\\share\\"] {
            assert!(!recyclable(drive), "{drive}");
        }
        for vague in ["", "a.txt", "C:a.txt", "C:\\a\\..", "C:\\a\\..\\b"] {
            assert!(!recyclable(vague), "{vague}");
        }
        for other in ["C:\\report.", "C:\\report ", "C:\\old. \\a.txt"] {
            assert!(!recyclable(other), "{other}");
        }
        assert!(!recyclable("\\\\?\\C:\\a.txt") && !recyclable("\\\\.\\C:\\a"));
    }

    #[test]
    fn what_is_in_the_bin_already_stays_there() {
        assert!(!recyclable("C:\\$Recycle.Bin\\S-1-5-21\\$RABCDEF.txt"));
        assert!(!recyclable(
            "D:\\$RECYCLE.BIN\\S-1-5-21\\$RABCDEF\\in it.txt"
        ));
        assert!(recycle(&["C:\\$Recycle.Bin\\x".into()]).is_err());
        assert!(recycle(&[]).is_err());
    }

    #[test]
    fn an_icon_is_named_by_its_file_and_number() {
        let named = |path: &str, index| Some((path.to_owned(), index));
        assert_eq!(icon_place("C:\\a.dll,-55"), named("C:\\a.dll", -55));
        assert_eq!(
            icon_place("\"C:\\my icons\\b.ico\",0"),
            named("C:\\my icons\\b.ico", 0)
        );
        assert_eq!(icon_place("C:\\b.ico"), named("C:\\b.ico", 0));
        assert_eq!(
            icon_place("C:\\full, blue.ico"),
            named("C:\\full, blue.ico", 0)
        );
        assert_eq!((icon_place(""), icon_place(",0")), (None, None));
    }

    #[test]
    fn variables_are_filled_in() {
        let windows = std::env::var("SystemRoot").unwrap();
        assert_eq!(expand("%SystemRoot%\\a"), format!("{windows}\\a"));
        assert_eq!(expand("100% of %no such thing%"), "100% of %no such thing%");
        assert_eq!(expand("a%"), "a%");
    }

    #[test]
    fn there_is_a_picture_of_both() {
        let [full, empty] = [true, false].map(|full| icon_png(full).unwrap());
        assert!(full.starts_with(b"\x89PNG") && empty.starts_with(b"\x89PNG"));
    }

    #[test]
    fn it_can_be_watched_and_let_go_of() {
        let (sender, told) = mpsc::channel();
        let watch = watch(move || sender.send(()).unwrap()).unwrap();
        let patience = std::time::Duration::from_secs(5);
        told.recv_timeout(patience).unwrap();
        drop(watch);
        // The thread lets go of the handler when it ends.
        while told.recv_timeout(patience).is_ok() {}
        is_full().unwrap();
    }

    #[test]
    #[ignore = "puts a file of its own in the real Recycle Bin and leaves it there"]
    fn a_file_goes_into_it() {
        let file = std::env::temp_dir().join(format!("fluxdock-bin-{}.txt", std::process::id()));
        std::fs::write(&file, "a test of the Recycle Bin").unwrap();
        recycle(std::slice::from_ref(&file)).unwrap();
        assert!(!file.exists() && is_full().unwrap());
    }
}
