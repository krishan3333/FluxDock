//! What was copied lately. Off until the user turns it on.
//!
//! It is kept in memory only. The one exception is text the user pins, which is
//! stored encrypted for their Windows account.

mod history;

use std::{
    fs, io,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use tauri::{AppHandle, Manager};

pub use history::{ClipView, Content, Copied, Picture};

use crate::{
    events,
    platform::{
        clipboard::{self, Listener},
        secret,
    },
    utils::{Error, Result},
};
use history::History;

pub struct Clipboard {
    path: PathBuf,
    live: Mutex<Live>,
}

#[derive(Default)]
struct Live {
    history: History,
    /// Present while the history is on.
    listener: Option<Listener>,
}

/// Starts remembering if the user wants that.
pub fn start(app: &AppHandle, on: bool) -> Result<()> {
    app.manage(Clipboard {
        path: app.path().app_local_data_dir()?.join("clipboard-pins.bin"),
        live: Mutex::default(),
    });
    if on {
        app.state::<Clipboard>().set_active(app, true);
    }
    Ok(())
}

impl Clipboard {
    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Turning it off forgets everything that was not pinned.
    pub fn set_active(&self, app: &AppHandle, on: bool) {
        let mut live = self.live();
        if on == live.listener.is_some() {
            return;
        }
        if on {
            let handle = app.clone();
            match clipboard::listen(move |copied| handle.state::<Clipboard>().add(&handle, copied))
            {
                Ok(listener) => live.listener = Some(listener),
                Err(error) => return log::error!("Could not watch the clipboard: {error}"),
            }
            live.history = History::with_pins(self.load_pins());
        } else {
            live.listener = None;
            live.history = History::default();
        }
        events::clips(app, &live.history.view());
    }

    fn add(&self, app: &AppHandle, copied: Copied) {
        let mut live = self.live();
        // It may have been turned off while this was on its way.
        if live.listener.is_some() {
            live.history.add(copied);
            events::clips(app, &live.history.view());
        }
    }

    pub fn view(&self) -> Vec<ClipView> {
        self.live().history.view()
    }

    pub fn picture(&self, id: u64) -> Result<Arc<[u8]>> {
        match self.live().history.find(id) {
            Some(Content::Image(picture)) => Ok(picture.png.clone()),
            _ => Err(Error::ClipGone),
        }
    }

    pub fn content(&self, id: u64) -> Result<Content> {
        self.live().history.find(id).cloned().ok_or(Error::ClipGone)
    }

    /// Puts it back on the clipboard, as the latest one.
    pub fn copy(&self, app: &AppHandle, id: u64) -> Result<()> {
        // Not held while writing, because other programs may be slow to let go.
        let content = self.live().history.find(id).cloned();
        clipboard::write(&content.ok_or(Error::ClipGone)?)?;
        let mut live = self.live();
        live.history.touch(id);
        events::clips(app, &live.history.view());
        Ok(())
    }

    pub fn set_pinned(&self, app: &AppHandle, id: u64, pinned: bool) -> Result<()> {
        self.change(app, |history| history.set_pinned(id, pinned))
    }

    pub fn remove(&self, app: &AppHandle, id: u64) -> Result<()> {
        self.change(app, |history| history.remove(id))
    }

    /// Forgets everything but the pinned ones.
    pub fn clear(&self, app: &AppHandle) -> Result<()> {
        self.change(app, History::clear)
    }

    /// Applies a change only once the pins are safely on disk.
    fn change(&self, app: &AppHandle, edit: impl FnOnce(&mut History)) -> Result<()> {
        let mut live = self.live();
        let mut next = live.history.clone();
        edit(&mut next);
        let pins = next.pinned_texts();
        if pins != live.history.pinned_texts() {
            self.save_pins(&pins)?;
        }
        live.history = next;
        events::clips(app, &live.history.view());
        Ok(())
    }

    fn load_pins(&self) -> Vec<String> {
        let read = || -> Result<Vec<String>> {
            Ok(serde_json::from_slice(&secret::unprotect(&fs::read(
                &self.path,
            )?)?)?)
        };
        match read() {
            Ok(pins) => pins,
            Err(Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => {
                log::error!("Pinned texts could not be read and were set aside: {error}");
                let _ = fs::rename(&self.path, self.path.with_extension("damaged.bin"));
                Vec::new()
            }
        }
    }

    fn save_pins(&self, pins: &[&str]) -> Result<()> {
        if pins.is_empty() {
            return match fs::remove_file(&self.path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
                _ => Ok(()),
            };
        }
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory)?;
        }
        let temporary = self.path.with_extension("tmp");
        fs::write(&temporary, secret::protect(&serde_json::to_vec(pins)?)?)?;
        Ok(fs::rename(&temporary, &self.path)?)
    }
}
