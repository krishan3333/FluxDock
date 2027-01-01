//! Files the user put aside on the dock, to use them somewhere else.
//!
//! The shelf only knows where they are. It never moves, changes or deletes them,
//! and forgets about them when FluxDock ends, unless the user wants it to remember.

mod drives;
mod items;
mod memory;

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use tauri::{AppHandle, Manager};

pub use items::ItemView;

use crate::{
    clipboard::Content,
    dock::DockState,
    drops, events,
    platform::{
        clipboard,
        drag_source::{self, Origin},
        drop_target::{self, Dragged},
        watcher::Watcher,
    },
    utils::{Error, Result},
};
use drives::Drives;
use items::{Items, Kind};
use memory::Memory;

pub struct Shelf {
    items: Mutex<Items>,
    /// Where the list is kept, if it is. Locked after the items.
    memory: Mutex<Memory>,
    drives: Arc<Drives>,
}

/// Puts back what was there before, if the user wanted it kept.
pub fn start(app: &AppHandle) -> Result<()> {
    let file = app.path().app_local_data_dir()?.join("shelf.bin");
    let wanted = app.state::<DockState>().preferences().remember_shelf;
    let (memory, paths) = Memory::open(file, wanted);
    let mut items = Items::default();
    items.add(paths);
    app.manage(Shelf {
        items: Mutex::new(items),
        memory: Mutex::new(memory),
        drives: Arc::default(),
    });
    Ok(())
}

/// Lets the user drop files on the dock, which is this window. Main thread only.
pub fn accept_files(app: &AppHandle, window: i64) -> Result<()> {
    let app = app.clone();
    drop_target::register(window, move |dragged| on_dragged(&app, dragged))
}

fn on_dragged(app: &AppHandle, dragged: Dragged) -> bool {
    let regions = &app.state::<DockState>().regions;
    regions.set_receiving(matches!(dragged, Dragged::Over { .. }));
    let origin = drag_source::current();
    // It is a file of our own that is soon gone, so the dock has no use for it.
    let useless = origin == Some(Origin::CopiedPicture);
    match dragged {
        Dragged::Over { x, y, files } => {
            let inside = regions.contains(x, y);
            if !inside {
                // Makes way for whatever is behind the transparent part.
                app.state::<Watcher>().check_pointer();
            } else if files && !useless {
                events::files_over(app, x, y);
            }
            return inside && files && !useless;
        }
        Dragged::Left => {}
        Dragged::Dropped { .. } if useless => {}
        Dragged::Dropped { files, .. } if files.is_empty() => events::shelf_unread(app),
        Dragged::Dropped {
            files,
            x,
            y,
            movable,
        } => {
            drops::landed(app, files, may_part_with(origin, movable), x, y);
        }
    }
    events::files_left(app);
    false
}

/// Whether the files may be thrown away where they land.
fn may_part_with(origin: Option<Origin>, movable: bool) -> bool {
    match origin {
        // What lies on the shelf is the user's own to throw away.
        Some(Origin::Shelf) => true,
        // Nobody expects that of a history.
        Some(Origin::CopiedFiles | Origin::CopiedPicture) => false,
        None => movable,
    }
}

impl Shelf {
    fn items(&self) -> MutexGuard<'_, Items> {
        self.items.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn add(&self, app: &AppHandle, paths: Vec<PathBuf>) {
        let left_out = self.change(app, |items| items.add(paths));
        if left_out > 0 {
            events::shelf_full(app, left_out);
        }
        self.refresh(app);
    }

    /// Sent while nobody else can change it, so that the last news is the latest.
    fn change<T>(&self, app: &AppHandle, edit: impl FnOnce(&mut Items) -> T) -> T {
        let mut items = self.items();
        let before = items.paths().len();
        let result = edit(&mut items);
        events::shelf(app, &items.view());
        if items.paths().len() != before {
            self.save(app, &items);
        }
        result
    }

    fn save(&self, app: &AppHandle, items: &Items) {
        if !app.state::<DockState>().preferences().remember_shelf {
            return;
        }
        let paths: Vec<_> = items.paths().into_iter().map(|(_, path)| path).collect();
        if let Err(error) = self.memory().save(&paths) {
            log::error!("Could not remember the shelf: {error}");
        }
    }

    /// Follows the preference: keeps what is there now, or forgets the file.
    pub fn set_remembered(&self, app: &AppHandle, on: bool) {
        let items = self.items();
        if on {
            self.save(app, &items);
        } else if let Err(error) = self.memory().forget() {
            log::error!("Could not delete the remembered shelf: {error}");
        }
    }

    /// Finds out which ones are still there.
    pub fn refresh(&self, app: &AppHandle) -> Vec<ItemView> {
        let (ids, paths): (Vec<_>, Vec<_>) = self.items().paths().into_iter().unzip();
        let found = self.drives.look(&paths);
        let mut items = self.items();
        let mut changed = false;
        for (id, kind) in ids.into_iter().zip(found) {
            changed |= items.set_kind(id, kind.unwrap_or(Kind::Missing));
        }
        let view = items.view();
        if changed {
            events::shelf(app, &view);
        }
        view
    }

    /// The path of one that is still there.
    pub fn existing(&self, app: &AppHandle, id: u64) -> Result<PathBuf> {
        let path = self.items().find(id).ok_or(Error::NotOnShelf)?;
        let problem = match self.drives.look(std::slice::from_ref(&path))[0] {
            Some(Kind::Missing) => Error::FileGone,
            Some(_) => return Ok(path),
            None => Error::DriveSilent,
        };
        self.change(app, |items| items.set_kind(id, Kind::Missing));
        Err(problem)
    }

    /// Puts one of them, or all, on the clipboard, to be pasted as copies.
    /// Returns how many are missing and were left out.
    pub fn copy(&self, app: &AppHandle, id: Option<u64>) -> Result<usize> {
        let (paths, missing) = self.present(app, id)?;
        clipboard::write(&Content::Files(paths))?;
        Ok(missing)
    }

    /// One of them, or all, and how many are missing. Never none.
    fn present(&self, app: &AppHandle, id: Option<u64>) -> Result<(Vec<PathBuf>, usize)> {
        if let Some(id) = id {
            return Ok((vec![self.existing(app, id)?], 0));
        }
        self.refresh(app);
        let (paths, missing) = self.items().present();
        if paths.is_empty() {
            return Err(Error::FileGone);
        }
        Ok((paths, missing))
    }

    /// Those to be dragged elsewhere.
    pub fn files(&self, app: &AppHandle, id: Option<u64>) -> Result<Vec<PathBuf>> {
        Ok(self.present(app, id)?.0)
    }

    /// Forgets those of these files that are no longer where they were.
    pub fn let_go_of_moved(&self, app: &AppHandle, files: &[PathBuf]) {
        let found = self.drives.look(files);
        let moved: Vec<_> = files
            .iter()
            .zip(found)
            .filter(|(_, kind)| *kind == Some(Kind::Missing))
            .map(|(file, _)| file)
            .collect();
        if !moved.is_empty() {
            self.change(app, |items| items.remove_paths(&moved));
        }
    }

    /// Forgets one of them, or all. The files stay where they are.
    pub fn remove(&self, app: &AppHandle, id: Option<u64>) {
        self.change(app, |items| match id {
            Some(id) => items.remove(id),
            None => items.clear(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_shelf_and_programs_that_agree_part_with_files() {
        assert!(may_part_with(Some(Origin::Shelf), false));
        assert!(!may_part_with(Some(Origin::CopiedFiles), true));
        assert!(!may_part_with(Some(Origin::CopiedPicture), true));
        assert!(may_part_with(None, true) && !may_part_with(None, false));
    }
}
