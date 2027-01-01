//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//! Windows' own dialogs for choosing a file.

use std::{path::PathBuf, thread};

use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::ERROR_CANCELLED,
        System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FileOpenDialog, FileSaveDialog, IFileDialog,
            IFileOpenDialog, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
            FOS_NOCHANGEDIR, SIGDN_FILESYSPATH,
        },
    },
};

use super::{
    com::{take_string, ComGuard},
    hwnd,
};
use crate::utils::Result;

/// The kind of file to choose, such as `FluxDock backup` and `fluxdock`.
#[derive(Clone, Copy)]
pub struct FileKind {
    pub name: &'static str,
    pub extension: &'static str,
}

/// Asks where to save something. `None` when the user changed their mind.
pub fn save(owner: i64, kind: FileKind, suggestion: String) -> Result<Option<PathBuf>> {
    show(owner, kind, Some(suggestion))
}

/// Asks for a file that exists.
pub fn open(owner: i64, kind: FileKind) -> Result<Option<PathBuf>> {
    show(owner, kind, None)
}

/// Waits for the user, on a thread of its own because the dialog loads other
/// companies' plug-ins, which want one that is set up the usual way.
fn show(owner: i64, kind: FileKind, suggestion: Option<String>) -> Result<Option<PathBuf>> {
    let dialog = thread::Builder::new()
        .name("file-dialog".into())
        .spawn(move || ask(owner, kind, suggestion))?;
    dialog.join().unwrap_or(Ok(None))
}

fn ask(owner: i64, kind: FileKind, suggestion: Option<String>) -> Result<Option<PathBuf>> {
    let _com = ComGuard::new();
    let name = HSTRING::from(kind.name);
    let pattern = HSTRING::from(format!("*.{}", kind.extension));
    let filters = [COMDLG_FILTERSPEC {
        pszName: PCWSTR(name.as_ptr()),
        pszSpec: PCWSTR(pattern.as_ptr()),
    }];
    unsafe {
        let class = match suggestion {
            Some(_) => &FileSaveDialog,
            None => &FileOpenDialog,
        };
        let dialog: IFileDialog = CoCreateInstance(class, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR)?;
        dialog.SetFileTypes(&filters)?;
        dialog.SetDefaultExtension(&HSTRING::from(kind.extension))?;
        dialog.SetTitle(w!("FluxDock"))?;
        if let Some(suggestion) = suggestion {
            dialog.SetFileName(&HSTRING::from(suggestion))?;
        }
        match dialog.Show(Some(hwnd(owner))) {
            Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => return Ok(None),
            shown => shown?,
        }
        let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        Ok(take_string(path).map(PathBuf::from))
    }
}

pub struct Question<'a> {
    pub title: &'a str,
    /// What the endings have in common, such as `Pictures`.
    pub kind: &'a str,
    pub endings: &'a [&'a str],
    pub several: bool,
}

/// Empty when the user changed their mind. Blocks until they decide.
pub fn choose(question: &Question) -> Result<Vec<PathBuf>> {
    let _com = ComGuard::new();
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let mut options =
            dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_NOCHANGEDIR;
        if question.several {
            options |= FOS_ALLOWMULTISELECT;
        }
        dialog.SetOptions(options)?;
        dialog.SetTitle(&HSTRING::from(question.title))?;
        let (kind, endings) = (
            HSTRING::from(question.kind),
            HSTRING::from(pattern(question.endings)),
        );
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
            pszName: PCWSTR(kind.as_ptr()),
            pszSpec: PCWSTR(endings.as_ptr()),
        }])?;
        match dialog.Show(None) {
            Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => return Ok(Vec::new()),
            shown => shown?,
        }
        let items = dialog.GetResults()?;
        let path = |index| items.GetItemAt(index)?.GetDisplayName(SIGDN_FILESYSPATH);
        (0..items.GetCount()?)
            .filter_map(|index| path(index).map(take_string).transpose())
            .map(|path| Ok(path?.into()))
            .collect()
    }
}

/// Written like `*.png;*.jpg`.
fn pattern(endings: &[&str]) -> String {
    let all: Vec<_> = endings.iter().map(|ending| format!("*.{ending}")).collect();
    all.join(";")
}

#[cfg(test)]
mod tests {
    #[test]
    fn lists_endings_as_windows_wants_them() {
        assert_eq!(super::pattern(&["png", "jpg"]), "*.png;*.jpg");
    }
}
