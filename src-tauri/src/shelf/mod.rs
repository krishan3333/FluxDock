//! Files the user put aside on the dock, to use them somewhere else.
//!
//! The shelf only knows where they are. It never moves, changes or deletes them,
//! and forgets about them when FluxDock ends.

mod drives;
mod items;

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
};

use tauri::{AppHandle, Manager};

pub use items::ItemView;

use crate::{
    clipboard::Content,
    dock::DockState,
    events,
    platform::{
        clipboard,
        drop_target::{self, Dragged},
        watcher::Watcher,
    },
    utils::{Error, Result},
};
use drives::Drives;
use items::{Items, Kind};

#[derive(Default)]
pub struct Shelf {
    items: Mutex<Items>,
    drives: Arc<Drives>,
}

/// Lets the user drop files on the dock, which is this window. Main thread only.
pub fn accept_files(app: &AppHandle, window: i64) -> Result<()> {
    let app = app.clone();
    drop_target::register(window, move |dragged| on_dragged(&app, dragged))
}

fn on_dragged(app: &AppHandle, dragged: Dragged) -> bool {
    let regions = &app.state::<DockState>().regions;
    regions.set_receiving(matches!(dragged, Dragged::Over { .. }));
    match dragged {
        Dragged::Over { x, y, files } => {
            let inside = regions.contains(x, y);
            if !inside {
                // Makes way for whatever is behind the transparent part.
                app.state::<Watcher>().check_pointer();
            } else if files {
                events::files_over(app, x, y);
            }
            return inside && files;
        }
        Dragged::Left => {}
        Dragged::Dropped(paths) => {
            // The other program waits until this returns.
            let app = app.clone();
            thread::spawn(move || app.state::<Shelf>().add(&app, paths));
        }
    }
    events::files_left(app);
    false
}

impl Shelf {
    fn items(&self) -> MutexGuard<'_, Items> {
        self.items.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn add(&self, app: &AppHandle, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return events::shelf_unread(app);
        }
        let left_out = self.change(app, |items| items.add(paths));
        if left_out > 0 {
            events::shelf_full(app, left_out);
        }
        self.refresh(app);
    }

    /// Sent while nobody else can change it, so that the last news is the latest.
    fn change<T>(&self, app: &AppHandle, edit: impl FnOnce(&mut Items) -> T) -> T {
        let mut items = self.items();
        let result = edit(&mut items);
        events::shelf(app, &items.view());
        result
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

    /// Those that are still there, latest first.
    pub fn files(&self, app: &AppHandle) -> Vec<PathBuf> {
        self.refresh(app);
        self.items().present().0
    }

    /// Puts one of them, or all, on the clipboard, to be pasted as copies.
    /// Returns how many are missing and were left out.
    pub fn copy(&self, app: &AppHandle, id: Option<u64>) -> Result<usize> {
        let (paths, missing) = match id {
            Some(id) => (vec![self.existing(app, id)?], 0),
            None => {
                self.refresh(app);
                self.items().present()
            }
        };
        if paths.is_empty() {
            return Err(Error::FileGone);
        }
        clipboard::write(&Content::Files(paths))?;
        Ok(missing)
    }

    /// Forgets one of them, or all. The files stay where they are.
    pub fn remove(&self, app: &AppHandle, id: Option<u64>) {
        self.change(app, |items| match id {
            Some(id) => items.remove(id),
            None => items.clear(),
        });
    }
}
