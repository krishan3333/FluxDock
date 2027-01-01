//! Lets the user drag files out of the dock into other programs.
//!
//! The data is the shell's own, as if the files were dragged out of a folder, so
//! that every program understands it. Nothing is ever deleted from here: a folder
//! moves files itself when it may.

use std::{
    mem::ManuallyDrop,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

use windows::{
    core::HSTRING,
    Win32::{
        Foundation::{GlobalFree, HGLOBAL},
        System::{
            Com::{
                IDataObject, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
            },
            DataExchange::RegisterClipboardFormatW,
            Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
            Ole::{DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_MOVE, DROPEFFECT_NONE},
        },
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, ReleaseCapture, VK_LBUTTON, VK_RBUTTON},
            Shell::{
                BHID_DataObject, Common::ITEMIDLIST, ILFree, SHCreateShellItemArrayFromIDLists,
                SHDoDragDrop, SHParseDisplayName, CFSTR_PREFERREDDROPEFFECT,
            },
            WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON},
        },
    },
};

use super::{com::ComGuard, hwnd};
use crate::{settings::DragOut, utils::Result};

static DRAGGING: AtomicBool = AtomicBool::new(false);

/// The files that are being dragged now come from the dock itself.
pub fn is_dragging() -> bool {
    DRAGGING.load(Ordering::Relaxed)
}

/// Where the shell keeps a file, given back at the end.
struct Place(*mut ITEMIDLIST);

impl Drop for Place {
    fn drop(&mut self) {
        unsafe { ILFree(Some(self.0)) };
    }
}

/// A chat or web page that cannot move a file still gets its copy.
fn allowed(way: DragOut) -> DROPEFFECT {
    match way {
        DragOut::Copy => DROPEFFECT_COPY,
        DragOut::Move => DROPEFFECT_COPY | DROPEFFECT_MOVE,
    }
}

/// What other programs get to see of the files. Fails if one does not exist.
fn data(files: &[PathBuf], way: DragOut) -> Result<IDataObject> {
    let places = files
        .iter()
        .map(|file| {
            let mut place = std::ptr::null_mut();
            let name = HSTRING::from(file.as_path());
            unsafe { SHParseDisplayName(&name, None, &mut place, 0, None) }?;
            Ok(Place(place))
        })
        .collect::<Result<Vec<_>>>()?;
    let list: Vec<*const ITEMIDLIST> = places.iter().map(|place| place.0.cast_const()).collect();
    unsafe {
        let items = SHCreateShellItemArrayFromIDLists(&list)?;
        let data: IDataObject = items.BindToHandler(None, &BHID_DataObject)?;
        // Without this, a folder on the same drive would move what was to be
        // copied, and one on another drive the other way round.
        let wanted = match way {
            DragOut::Copy => DROPEFFECT_COPY,
            DragOut::Move => DROPEFFECT_MOVE,
        };
        let format = RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) as u16;
        put(&data, format, &wanted.0.to_le_bytes())?;
        Ok(data)
    }
}

unsafe fn put(data: &IDataObject, format: u16, bytes: &[u8]) -> windows::core::Result<()> {
    let memory: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
    let target = GlobalLock(memory).cast::<u8>();
    if target.is_null() {
        let error = windows::core::Error::from_thread();
        let _ = GlobalFree(Some(memory));
        return Err(error);
    }
    target.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
    let _ = GlobalUnlock(memory);
    let format = FORMATETC {
        cfFormat: format,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let medium = STGMEDIUM {
        tymed: TYMED_HGLOBAL.0 as u32,
        u: STGMEDIUM_0 { hGlobal: memory },
        pUnkForRelease: ManuallyDrop::new(None),
    };
    // From here on the memory belongs to the data, unless this fails.
    data.SetData(&format, &medium, true).inspect_err(|_| {
        let _ = GlobalFree(Some(memory));
    })
}

/// Whether the main mouse button is down now.
fn is_held() -> bool {
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let button = if swapped { VK_RBUTTON } else { VK_LBUTTON };
    unsafe { GetAsyncKeyState(button.0.into()) < 0 }
}

/// Goes on until the user lets go or presses Esc, and returns whether anything
/// took the files. Only for the thread of the window the drag began in, which
/// keeps handling messages meanwhile.
pub fn drag(window: i64, files: &[PathBuf], way: DragOut) -> Result<bool> {
    let _com = ComGuard::new();
    let data = data(files, way)?;
    // Let go before it began. Windows would drop them wherever the pointer is.
    if !is_held() {
        return Ok(false);
    }
    DRAGGING.store(true, Ordering::Relaxed);
    let effect = unsafe {
        // The web page took hold of the mouse when it was pressed.
        let _ = ReleaseCapture();
        // Without a source of its own, the shell's is used, and its picture.
        SHDoDragDrop(Some(hwnd(window)), &data, None, allowed(way))
    };
    DRAGGING.store(false, Ordering::Relaxed);
    Ok(effect? != DROPEFFECT_NONE)
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path, time::Duration};

    use windows::Win32::{
        Foundation::POINTL,
        System::{
            Ole::{IDropTarget, ReleaseStgMedium, CF_HDROP},
            SystemServices::MK_LBUTTON,
        },
        UI::Shell::{BHID_SFUIObject, IShellItem, SHCreateItemFromParsingName, HDROP},
    };

    use super::*;
    use crate::platform::{clipboard, drop_target::same_path};

    const fn format(format: u16) -> FORMATETC {
        FORMATETC {
            cfFormat: format,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        }
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("fluxdock {name} {}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn preferred(data: &IDataObject) -> DROPEFFECT {
        unsafe {
            let wanted = format(RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) as u16);
            let mut medium = data.GetData(&wanted).unwrap();
            let value = GlobalLock(medium.u.hGlobal).cast::<u32>().read_unaligned();
            let _ = GlobalUnlock(medium.u.hGlobal);
            ReleaseStgMedium(&mut medium);
            DROPEFFECT(value)
        }
    }

    #[test]
    fn carries_files_from_several_folders() {
        let _com = ComGuard::new();
        let (one, two) = (folder("drag one"), folder("drag two"));
        let files = [one.join("ä, b.txt"), two.join("c.txt"), two.join("inside")];
        fs::write(&files[0], "1").unwrap();
        fs::write(&files[1], "2").unwrap();
        fs::create_dir_all(&files[2]).unwrap();
        for (way, effect) in [
            (DragOut::Copy, DROPEFFECT_COPY),
            (DragOut::Move, DROPEFFECT_MOVE),
        ] {
            let data = data(&files, way).unwrap();
            let names = unsafe {
                let mut medium = data.GetData(&format(CF_HDROP.0)).unwrap();
                let names = clipboard::files(HDROP(medium.u.hGlobal.0));
                ReleaseStgMedium(&mut medium);
                names
            };
            assert_eq!(names.len(), files.len());
            assert!(names.iter().zip(&files).all(|(a, b)| same_path(a, b)));
            assert_eq!(preferred(&data), effect);
            assert!(allowed(way).contains(effect));
        }
        assert!(!allowed(DragOut::Copy).contains(DROPEFFECT_MOVE));
        assert!(data(&[one.join("not there")], DragOut::Copy).is_err());
        fs::remove_dir_all(one).unwrap();
        fs::remove_dir_all(two).unwrap();
    }

    /// Drops onto a folder the way File Explorer is told to, without a mouse.
    fn drop_on(target: &Path, file: &Path, way: DragOut) {
        unsafe {
            let item: IShellItem =
                SHCreateItemFromParsingName(&HSTRING::from(target), None).unwrap();
            let target: IDropTarget = item.BindToHandler(None, &BHID_SFUIObject).unwrap();
            let data = data(&[file.to_owned()], way).unwrap();
            let (at, mut effect) = (POINTL::default(), allowed(way));
            target
                .DragEnter(&data, MK_LBUTTON, at, &mut effect)
                .unwrap();
            let mut effect = allowed(way);
            target.Drop(&data, MK_LBUTTON, at, &mut effect).unwrap();
        }
    }

    #[test]
    #[ignore = "lets File Explorer copy and move files of its own in the temporary folder"]
    fn a_folder_copies_or_moves_as_chosen() {
        let _com = ComGuard::new();
        let (from, to) = (folder("drag from"), folder("drag to"));
        for (way, stays) in [(DragOut::Copy, true), (DragOut::Move, false)] {
            let name = format!("{way:?}.txt");
            let file = from.join(&name);
            fs::write(&file, "sample").unwrap();
            drop_on(&to, &file, way);
            std::thread::sleep(Duration::from_secs(2));
            assert_eq!(fs::read(to.join(&name)).unwrap(), b"sample");
            assert_eq!(file.exists(), stays, "{way:?}");
        }
        fs::remove_dir_all(from).unwrap();
        fs::remove_dir_all(to).unwrap();
    }
}
