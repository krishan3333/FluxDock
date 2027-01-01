//! Files dragged out of the dock: from the shelf, and from the clipboard history.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use tauri::{AppHandle, Manager, State};

use crate::{
    clipboard::{Clipboard, Content},
    dock::{window, DockState},
    platform::drag_source::{self, Origin},
    settings::DragOut,
    shelf::Shelf,
    utils::{Error, Result},
};

/// A folder moves files by itself, a moment after they were dropped on it.
const MOVING: Duration = Duration::from_secs(1);
/// A program may still be reading a picture after it was dropped there.
const PICTURE_KEPT: Duration = Duration::from_secs(600);

/// Drags one of the shelf, or all. Returns once the user has let go.
#[tauri::command(async)]
pub fn drag_shelved(
    app: AppHandle,
    dock: State<DockState>,
    shelf: State<Shelf>,
    id: Option<u64>,
) -> Result<()> {
    let files = shelf.files(&app, id)?;
    let way = dock.preferences().shelf_drag;
    drag(&app, files.clone(), way, Origin::Shelf)?;
    if way == DragOut::Move {
        thread::sleep(MOVING);
        shelf.let_go_of_moved(&app, &files);
    }
    Ok(())
}

/// Drags files or a picture that were copied earlier. Always as copies: nobody
/// expects a history to take things away.
#[tauri::command(async)]
pub fn drag_clip(app: AppHandle, clipboard: State<Clipboard>, id: u64) -> Result<()> {
    let (files, origin) = match clipboard.content(id)? {
        Content::Files(files) => (
            files.into_iter().filter(|file| file.exists()).collect(),
            Origin::CopiedFiles,
        ),
        Content::Image(picture) => (
            vec![keep(&pictures(&app)?, &picture.png)?],
            Origin::CopiedPicture,
        ),
        Content::Text(_) => (Vec::new(), Origin::CopiedFiles),
    };
    if files.is_empty() {
        return Err(Error::FileGone);
    }
    drag(&app, files, DragOut::Copy, origin)
}

/// Windows only lets the thread with the window begin one.
fn drag(app: &AppHandle, files: Vec<PathBuf>, way: DragOut, origin: Origin) -> Result<()> {
    let (sender, done) = mpsc::channel();
    window::with_handle(app, move |window| {
        let _ = sender.send(drag_source::drag(window, &files, way, origin));
    });
    done.recv().unwrap_or(Err(Error::Refused)).map(drop)
}

fn pictures(app: &AppHandle) -> Result<PathBuf> {
    Ok(app.path().app_local_data_dir()?.join("dragged"))
}

/// A picture of the history is only in memory, and other programs want a file.
fn keep(folder: &Path, png: &[u8]) -> Result<PathBuf> {
    tidy(folder, PICTURE_KEPT);
    fs::create_dir_all(folder)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let number = now.map_or(0, |time| time.as_millis());
    let file = folder.join(format!("Picture {number}.png"));
    fs::write(&file, png)?;
    let folder = folder.to_owned();
    thread::spawn(move || {
        thread::sleep(PICTURE_KEPT + MOVING);
        tidy(&folder, PICTURE_KEPT);
    });
    Ok(file)
}

/// Deletes pictures that are older, and the folder with the last of them.
fn tidy(folder: &Path, age: Duration) {
    for file in fs::read_dir(folder).into_iter().flatten().flatten() {
        let changed = file.metadata().and_then(|data| data.modified());
        let old = changed.is_ok_and(|at| at.elapsed().is_ok_and(|time| time >= age));
        if old {
            let _ = fs::remove_file(file.path());
        }
    }
    let _ = fs::remove_dir(folder); // Only when it is empty.
}

/// Deletes what an earlier session left behind.
pub fn start(app: &AppHandle) {
    if let Ok(folder) = pictures(app) {
        thread::spawn(move || tidy(&folder, Duration::ZERO));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_do_not_stay_on_the_disk() {
        let folder = std::env::temp_dir().join(format!("fluxdock-pictures-{}", std::process::id()));
        let file = keep(&folder, b"png").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"png");
        tidy(&folder, PICTURE_KEPT);
        assert!(file.exists());
        thread::sleep(Duration::from_millis(20));
        tidy(&folder, Duration::ZERO);
        assert!(!folder.exists());
    }
}
