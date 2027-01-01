//! What the computer is busy with. Everything is measured when the page asks for
//! it, so that nothing runs while the page is closed.

mod programs;
mod sampler;

use std::{
    path::PathBuf,
    sync::{mpsc, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::{
    applications::AppIdentity,
    platform::{actions, drives, processes},
    utils::{Error, Result},
};
use sampler::Sampler;

/// A drive that is awake opens at once.
const PATIENCE: Duration = Duration::from_secs(4);

/// Rates are in bytes each second, shares in percent of the whole computer.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityView {
    processor: u8,
    memory_used: u64,
    memory_total: u64,
    disk: Option<u64>,
    received: Option<u64>,
    sent: Option<u64>,
    graphics: Option<f32>,
    /// Degrees Celsius, from the few drivers that tell.
    graphics_heat: Option<u32>,
    /// `null` without an AI processor.
    neural: Option<f32>,
    programs: Vec<ProgramView>,
    /// Changes when a drive comes or goes.
    drives: u32,
}

/// All processes that run from files of the same name.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramView {
    id: String,
    name: String,
    /// What to ask for to get its icon; `null` when it has none.
    icon: Option<String>,
    processes: usize,
    processor: f32,
    memory: u64,
    transferred: u64,
    can_end: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DriveKind {
    Fixed,
    Removable,
    Network,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Drive {
    pub letter: char,
    pub kind: DriveKind,
    pub name: String,
    /// Free and total bytes; `null` while it does not answer.
    pub space: Option<(u64, u64)>,
}

impl Drive {
    pub fn new(letter: char, kind: DriveKind) -> Self {
        let name = match kind {
            DriveKind::Fixed => "Local disk",
            DriveKind::Removable => "Removable drive",
            DriveKind::Network => "Network drive",
        };
        Self {
            letter,
            kind,
            name: name.into(),
            space: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Ending {
    /// Its windows were asked to close. They may still want to save something.
    Asked,
    Ended,
}

#[derive(Default)]
pub struct Activity {
    /// Present while the page is open.
    sampler: Mutex<Option<Sampler>>,
}

impl Activity {
    fn sampler(&self) -> MutexGuard<'_, Option<Sampler>> {
        self.sampler.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// One of the programs that were last listed.
pub fn identity(app: &AppHandle, id: &str) -> Result<AppIdentity> {
    let activity = app.state::<Activity>();
    let sampler = activity.sampler();
    let found = sampler.as_ref().and_then(|sampler| sampler.identity(id));
    found.cloned().ok_or(Error::UnknownApp)
}

/// Measures since the last time it was asked. The first answer takes a moment.
#[tauri::command(async)]
pub fn activity(activity: State<Activity>) -> ActivityView {
    activity.sampler().get_or_insert_with(Sampler::start).read()
}

/// The page was closed.
#[tauri::command(async)]
pub fn stop_activity(activity: State<Activity>) {
    *activity.sampler() = None;
}

/// Asks a program to close, or ends it if it has no windows to ask or the user
/// insists.
#[tauri::command(async)]
pub fn end_program(activity: State<Activity>, id: String, force: bool) -> Result<Ending> {
    let found = {
        let mut sampler = activity.sampler();
        sampler.as_mut().and_then(|sampler| sampler.may_end(&id))
    };
    let Some(ids) = found else {
        return Err(Error::Explained("Windows does not let FluxDock end this"));
    };
    if !force && processes::ask_to_close(&ids) {
        return Ok(Ending::Asked);
    }
    log::info!("Ending {id}");
    processes::end(&ids)?;
    Ok(Ending::Ended)
}

#[tauri::command(async)]
pub fn drives() -> Vec<Drive> {
    drives::all()
}

#[tauri::command(async)]
pub fn open_drive(letter: char) -> Result<()> {
    if !letter.is_ascii_uppercase() || drives::letters() & 1 << (letter as u32 - 'A' as u32) == 0 {
        return Err(Error::FileGone);
    }
    let (sender, opened) = mpsc::channel();
    thread::Builder::new().spawn(move || {
        let _ = sender.send(actions::open_item(&PathBuf::from(drives::root(letter))));
    })?;
    opened
        .recv_timeout(PATIENCE)
        .unwrap_or(Err(Error::DriveSilent))
}
