//! Files that were dropped on the dock: on an application, which then opens them,
//! on the Recycle Bin, or anywhere else, which puts them on the shelf.
//!
//! Only the page knows what is where, so the files wait here until it says what
//! they landed on.

use std::{
    path::PathBuf,
    sync::{Mutex, PoisonError},
};

use serde::Deserialize;
use tauri::{AppHandle, Manager, State};

use crate::{
    applications::application_id,
    dock::DockState,
    events,
    platform::{bin, open_with, window_programs},
    shelf::Shelf,
    utils::{Error, Result},
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Landing {
    Shelf,
    Bin,
    App { id: String },
}

#[derive(Debug, PartialEq)]
struct Held {
    ticket: u32,
    files: Vec<PathBuf>,
    /// The program they come from agrees to part with them.
    movable: bool,
}

#[derive(Default)]
struct Waiting {
    held: Option<Held>,
    last: u32,
}

/// The latest files only: nobody drops twice at once.
#[derive(Default)]
pub struct Drops(Mutex<Waiting>);

impl Drops {
    fn hold(&self, files: Vec<PathBuf>, movable: bool) -> u32 {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.last += 1;
        let ticket = waiting.last;
        waiting.held = Some(Held {
            ticket,
            files,
            movable,
        });
        ticket
    }

    fn take(&self, ticket: u32) -> Option<Held> {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.held.take_if(|held| held.ticket == ticket)
    }
}

/// Keeps them and asks the page where they landed, in physical pixels.
pub fn landed(app: &AppHandle, files: Vec<PathBuf>, movable: bool, x: f32, y: f32) {
    let ticket = app.state::<Drops>().hold(files, movable);
    events::files_dropped(app, ticket, x, y);
}

/// The page's answer. Each ticket is good for one.
#[tauri::command(async)]
pub fn finish_drop(
    app: AppHandle,
    drops: State<Drops>,
    dock: State<DockState>,
    shelf: State<Shelf>,
    ticket: u32,
    landing: Landing,
) -> Result<()> {
    let Some(held) = drops.take(ticket) else {
        return Ok(());
    };
    match landing {
        Landing::Shelf => shelf.add(&app, held.files),
        // A browser lends out a file it may still need.
        Landing::Bin if !held.movable => return Err(Error::NotRecyclable),
        Landing::Bin => bin::recycle(&held.files)?,
        Landing::App { id } => {
            let target = dock.identity(&id)?.target;
            let window = dock.window_of(application_id(&id));
            let running = window.and_then(window_programs::program_of);
            open_with::open(&target, running, &held.files)?;
            dock.launched(&app, &id)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_land_once() {
        let drops = Drops::default();
        let first = drops.hold(vec!["C:\\a".into()], true);
        let second = drops.hold(vec!["C:\\b".into()], false);
        assert_eq!(drops.take(first), None);
        let held = drops.take(second).unwrap();
        assert_eq!((held.files, held.movable), (vec!["C:\\b".into()], false));
        assert_eq!(drops.take(second), None);
    }

    #[test]
    fn the_page_says_where() {
        let landing = |text| serde_json::from_str::<Landing>(text);
        assert!(matches!(landing(r#"{"kind":"bin"}"#), Ok(Landing::Bin)));
        let app = landing(r#"{"kind":"app","id":"exe:a"}"#);
        assert!(matches!(app, Ok(Landing::App { id }) if id == "exe:a"));
        assert!(landing(r#"{"kind":"elsewhere"}"#).is_err());
    }
}
