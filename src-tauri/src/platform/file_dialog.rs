//! Windows' own dialog for choosing files.

use std::path::PathBuf;

use windows::{
    core::{HSTRING, PCWSTR},
    Win32::{
        Foundation::ERROR_CANCELLED,
        System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FileOpenDialog, IFileOpenDialog, FOS_ALLOWMULTISELECT,
            FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, SIGDN_FILESYSPATH,
        },
    },
};

use super::com::{take_string, ComGuard};
use crate::utils::Result;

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
