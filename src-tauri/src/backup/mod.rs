//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//! What the user would miss, in one file that another computer can read. It is
//! therefore not encrypted, which the settings say.
//!
//! Restoring never writes over files that are in use. The backup is checked as
//! a whole, what is there now is copied to `before-restore`, and the backup
//! waits for the next start, which puts it in place before anything is read.

mod files;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use serde::Serialize;
use tauri::{AppHandle, Manager, State, WebviewWindow};

use crate::{
    platform::{
        clock,
        file_dialog::{self, FileKind},
    },
    settings::Preferences,
    todos,
    utils::{Error, Result},
};
use files::Backup;

const KIND: FileKind = FileKind {
    name: "FluxDock backup",
    extension: "fluxdock",
};
/// Far more than anyone writes down.
const LARGEST: u64 = 20 * 1024 * 1024;

/// Something a backup holds: one file of JSON.
struct Part {
    /// In the backup. Never changes, or older backups could not be read.
    name: &'static str,
    /// In words for the user.
    title: &'static str,
    file: &'static str,
    folder: Folder,
    /// Encrypted on this computer.
    secret: bool,
    /// Whether FluxDock would understand it.
    check: fn(&[u8]) -> bool,
}

#[derive(Clone, Copy)]
enum Folder {
    Settings,
    Data,
}

const PARTS: &[Part] = &[
    Part {
        name: "preferences",
        title: "Settings and pinned applications",
        file: "preferences.json",
        folder: Folder::Settings,
        secret: false,
        check: |data| serde_json::from_slice::<Preferences>(data).is_ok(),
    },
    Part {
        name: "todos",
        title: "To-dos and reminders",
        file: "todos.bin",
        folder: Folder::Data,
        secret: true,
        check: todos::is_list,
    },
    Part {
        name: "notes",
        title: "Notes",
        file: "notes.bin",
        folder: Folder::Data,
        secret: true,
        check: |data| serde_json::from_slice::<serde::de::IgnoredAny>(data).is_ok(),
    },
];

/// Where the files of this account are.
struct Folders {
    settings: PathBuf,
    data: PathBuf,
}

impl Folders {
    fn of(app: &AppHandle) -> Result<Self> {
        Ok(Self {
            settings: app.path().app_config_dir()?,
            data: app.path().app_local_data_dir()?,
        })
    }

    fn path(&self, part: &Part) -> PathBuf {
        match part.folder {
            Folder::Settings => self.settings.join(part.file),
            Folder::Data => self.data.join(part.file),
        }
    }
}

/// The backup the user picked, until they say yes.
#[derive(Default)]
pub struct Chosen(Mutex<Option<Backup>>);

#[derive(Serialize)]
pub struct ChosenView {
    file: String,
    /// What is in it, in words for the user.
    parts: Vec<&'static str>,
}

/// Puts a backup in place that was chosen before the restart. Called before
/// anything reads its file.
pub fn finish(app: &AppHandle) -> Result<()> {
    app.manage(Chosen::default());
    let folders = Folders::of(app)?;
    match files::finish(&folders) {
        Ok(true) => log::info!("Restored a backup"),
        Ok(false) => {}
        // What was there before is back in place.
        Err(error) => log::error!("Could not restore the backup: {error}"),
    }
    Ok(())
}

fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// Returns the name of the file, or nothing if the user changed their mind.
#[tauri::command(async)]
pub fn export_backup(app: AppHandle, window: WebviewWindow) -> Result<Option<String>> {
    let now = clock::local();
    let suggestion = format!("FluxDock {}-{:02}-{:02}", now.year, now.month, now.day);
    let owner = window.hwnd()?.0 as isize as i64;
    let Some(path) = file_dialog::save(owner, KIND, suggestion)? else {
        return Ok(None);
    };
    let backup = Backup::collect(&Folders::of(&app)?)?;
    files::write(&path, &backup.to_bytes()?)?;
    Ok(Some(name_of(&path)))
}

/// Lets the user pick a backup and checks it. Nothing changes yet.
#[tauri::command(async)]
pub fn choose_backup(window: WebviewWindow, chosen: State<Chosen>) -> Result<Option<ChosenView>> {
    let owner = window.hwnd()?.0 as isize as i64;
    let Some(path) = file_dialog::open(owner, KIND)? else {
        return Ok(None);
    };
    if fs::metadata(&path)?.len() > LARGEST {
        return Err(files::UNKNOWN);
    }
    let backup = Backup::parse(&fs::read(&path)?)?;
    let view = ChosenView {
        file: name_of(&path),
        parts: backup.titles(),
    };
    *chosen.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(backup);
    Ok(Some(view))
}

/// Uses the chosen backup, which takes a restart.
#[tauri::command(async)]
pub fn restore_backup(app: AppHandle, chosen: State<Chosen>) -> Result<()> {
    let backup = {
        let mut chosen = chosen.0.lock().unwrap_or_else(PoisonError::into_inner);
        chosen.take()
    };
    let Some(backup) = backup else {
        return Err(Error::Explained("Choose a backup first"));
    };
    files::stage(&Folders::of(&app)?, backup)?;
    log::info!("Restarting to restore a backup");
    app.request_restart();
    Ok(())
}
