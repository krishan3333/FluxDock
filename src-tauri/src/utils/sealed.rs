//! Private things on disk: encrypted for the user's Windows account, written so
//! that a crash cannot leave half a file, and never lost when they cannot be
//! read.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use serde::{de::DeserializeOwned, Serialize};

use super::{Error, Result};
use crate::platform::secret;

pub struct Sealed {
    path: PathBuf,
    /// Something unreadable is still where this belongs.
    in_the_way: bool,
}

/// What was on disk.
pub enum Opened<T> {
    Nothing,
    Read(T),
    /// It is set aside, or will be before anything is written.
    Unreadable,
}

impl Sealed {
    /// `what` is for the log, such as `to-do list`.
    pub fn open<T: DeserializeOwned>(path: PathBuf, what: &'static str) -> (Self, Opened<T>) {
        let mut sealed = Self {
            path,
            in_the_way: false,
        };
        let opened = match sealed.read() {
            Ok(content) => Opened::Read(content),
            Err(Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => Opened::Nothing,
            Err(error) => {
                log::error!("The {what} could not be read and is set aside: {error}");
                if let Err(error) = set_aside(&sealed.path) {
                    log::error!("Could not set the {what} aside: {error}");
                    sealed.in_the_way = true;
                }
                Opened::Unreadable
            }
        };
        (sealed, opened)
    }

    fn read<T: DeserializeOwned>(&self) -> Result<T> {
        let data = secret::unprotect(&read_patiently(&self.path)?)?;
        // The error itself may quote what the user wrote.
        let unknown = |_| io::Error::new(io::ErrorKind::InvalidData, "its format is not known");
        Ok(serde_json::from_slice(&data).map_err(unknown)?)
    }

    /// Writes to a temporary file first so a crash cannot truncate the original.
    /// `None` leaves no file.
    pub fn save<T: Serialize>(&mut self, content: Option<&T>) -> Result<()> {
        if self.in_the_way {
            set_aside(&self.path)?;
            self.in_the_way = false;
        }
        let Some(content) = content else {
            return match fs::remove_file(&self.path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
                _ => Ok(()),
            };
        };
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory)?;
        }
        let temporary = self.path.with_extension("tmp");
        let mut file = fs::File::create(&temporary)?;
        file.write_all(&secret::protect(&serde_json::to_vec(content)?)?)?;
        // Otherwise a power cut could leave the new name with nothing in it.
        file.sync_all()?;
        drop(file);
        Ok(fs::rename(&temporary, &self.path)?)
    }
}

/// Keeps a file that cannot be read, next to any that were kept before.
fn set_aside(path: &Path) -> io::Result<()> {
    let free = (1..)
        .map(|number| match number {
            1 => path.with_extension("damaged.bin"),
            _ => path.with_extension(format!("damaged-{number}.bin")),
        })
        .find(|name| !name.exists());
    match fs::rename(path, free.unwrap_or_default()) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Virus scanners and backups may hold a file for a moment.
fn read_patiently(path: &Path) -> io::Result<Vec<u8>> {
    for _ in 0..5 {
        match fs::read(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                thread::sleep(Duration::from_millis(50));
            }
            result => return result,
        }
    }
    fs::read(path)
}
