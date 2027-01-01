//! Files the launcher finds and previews. The UI only ever holds numbers for
//! them, so it cannot open anything it was not shown.

mod preview;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use serde::Serialize;
use tauri::{ipc::Response, State};

use crate::{
    dock::DockState,
    platform::{actions, icon_worker, recent_files as recent, search_index, selection},
    utils::{Error, Result},
};
pub use preview::FilePreview;

/// As many as the launcher has room for.
const MOST_FOUND: usize = 8;
const MOST_RECENT: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundFile {
    id: u64,
    name: String,
    /// Where it is, for display.
    folder: String,
    is_folder: bool,
}

#[derive(Default)]
struct Known {
    paths: Vec<PathBuf>,
    /// The same file keeps its number, and with it its icon.
    numbers: HashMap<PathBuf, u64>,
}

#[derive(Default)]
pub struct Files(Mutex<Known>);

impl Files {
    fn view(&self, path: &Path) -> FoundFile {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let id = match known.numbers.get(path) {
            Some(id) => *id,
            None => {
                let id = known.paths.len() as u64;
                known.paths.push(path.into());
                known.numbers.insert(path.into(), id);
                id
            }
        };
        drop(known);
        let text = |part: &std::ffi::OsStr| part.to_string_lossy().into_owned();
        FoundFile {
            id,
            // A whole drive has no name.
            name: path
                .file_name()
                .map_or_else(|| text(path.as_os_str()), text),
            folder: path
                .parent()
                .map(|folder| text(folder.as_os_str()))
                .unwrap_or_default(),
            is_folder: path.is_dir(),
        }
    }

    pub fn path(&self, id: u64) -> Result<PathBuf> {
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let path = usize::try_from(id).ok().and_then(|id| known.paths.get(id));
        path.cloned().ok_or(Error::FileGone)
    }

    fn existing(&self, id: u64) -> Result<PathBuf> {
        let path = self.path(id)?;
        path.exists().then_some(path).ok_or(Error::FileGone)
    }
}

/// `C:\folder\name` in any of the ways people write or paste it.
fn typed_path(text: &str) -> Option<PathBuf> {
    let path = text.trim().trim_matches('"').trim().replace('/', "\\");
    let start = path.as_bytes();
    let is_path = start.len() > 2
        && start[0].is_ascii_alphabetic()
        && start[1] == b':'
        && start[2] == b'\\'
        // No name can have these.
        && !path[3..].contains(|c: char| c.is_control() || "<>:\"|?*".contains(c));
    is_path.then(|| {
        PathBuf::from(format!(
            "{}{}",
            &path[..3],
            path[3..].trim_end_matches('\\')
        ))
    })
}

/// Names that begin with what was typed come first; the index has already put
/// those that changed last before the others.
fn rank(query: &str, found: &mut [PathBuf]) {
    let query = query.trim().to_lowercase();
    found.sort_by_cached_key(|path| {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let stem = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_lowercase());
        if name == query || stem.as_deref() == Some(&query) {
            0
        } else if name.starts_with(&query) {
            1
        } else if name.contains(&query) {
            2
        } else {
            3
        }
    });
}

/// Files and folders with names like this, or the one at a typed path.
#[tauri::command(async)]
pub fn find_files(files: State<Files>, query: &str) -> Vec<FoundFile> {
    // The index leaves out many folders, so a path is looked up itself.
    if let Some(path) = typed_path(query) {
        return path
            .exists()
            .then(|| files.view(&path))
            .into_iter()
            .collect();
    }
    let mut found = search_index::find(query);
    rank(query, &mut found);
    found.truncate(MOST_FOUND);
    found.iter().map(|path| files.view(path)).collect()
}

/// Empty when the user does not want to see them.
#[tauri::command(async)]
pub fn recent_files(state: State<DockState>, files: State<Files>) -> Vec<FoundFile> {
    if !state.preferences().recent_files {
        return Vec::new();
    }
    let found = recent::recent_files(MOST_RECENT);
    found.iter().map(|path| files.view(path)).collect()
}

#[tauri::command(async)]
pub fn open_found(files: State<Files>, id: u64) -> Result<()> {
    actions::open_item(&files.existing(id)?)
}

#[tauri::command(async)]
pub fn show_found(files: State<Files>, id: u64) -> Result<()> {
    actions::show_in_folder(&files.existing(id)?)
}

/// What is selected in File Explorer, if that is in front.
#[tauri::command(async)]
pub fn selected_file(files: State<Files>) -> Option<FilePreview> {
    let path = selection::selected()?;
    Some(preview::of(&path, files.view(&path)))
}

/// The one after or before it in the same folder, by name. `step` 0 is the
/// file itself.
#[tauri::command(async)]
pub fn nearby_file(files: State<Files>, id: u64, step: i32) -> Result<FilePreview> {
    let path = files.existing(id)?;
    let path = preview::nearby(&path, step).unwrap_or(path);
    Ok(preview::of(&path, files.view(&path)))
}

/// Returns a PNG. Fails for files Windows has only an icon for.
#[tauri::command(async)]
pub fn preview_picture(files: State<Files>, id: u64) -> Result<Response> {
    Ok(Response::new(icon_worker::picture_png(
        &files.existing(id)?,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_paths_but_not_words() {
        let read = |text| typed_path(text).map(|path| path.display().to_string());
        assert_eq!(read("\"C:/a b/c\" ").as_deref(), Some("C:\\a b\\c"));
        assert_eq!(read("d:\\").as_deref(), Some("d:\\"));
        assert_eq!(read("d:\\x\\").as_deref(), Some("d:\\x"));
        for text in ["report", "C:", "C:x", "C:\\a*", "\\\\server\\share"] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn the_closest_names_come_first() {
        let mut found: Vec<PathBuf> = ["D:\\my notes.txt", "D:\\notes old.txt", "D:\\notes.txt"]
            .map(PathBuf::from)
            .into();
        rank("Notes", &mut found);
        let names: Vec<_> = found.iter().map(|path| path.to_str().unwrap()).collect();
        assert_eq!(
            names,
            ["D:\\notes.txt", "D:\\notes old.txt", "D:\\my notes.txt"]
        );
    }

    #[test]
    fn a_file_keeps_its_number_and_unknown_numbers_open_nothing() {
        let files = Files::default();
        let a = files.view(Path::new("Z:\\a.txt"));
        let b = files.view(Path::new("Z:\\b.txt"));
        assert_ne!(a.id, b.id);
        assert_eq!(files.view(Path::new("Z:\\a.txt")).id, a.id);
        assert_eq!(files.path(b.id).unwrap(), Path::new("Z:\\b.txt"));
        assert!(files.path(99).is_err());
    }
}
