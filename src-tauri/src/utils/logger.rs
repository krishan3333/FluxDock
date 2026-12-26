//! A small file logger: warnings, errors and lifecycle messages only.

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

use log::{LevelFilter, Log, Metadata, Record};

use crate::platform::user;

const MAX_BYTES: u64 = 512 * 1024;

struct FileLogger {
    file: Mutex<File>,
}

impl Log for FileLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.target().starts_with("fluxdock")
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "{} {:<5} {}\n",
            user::local_time(),
            record.level(),
            record.args()
        );
        if cfg!(debug_assertions) {
            eprint!("{line}");
        }
        if let Ok(mut file) = self.file.lock() {
            let _ = file.write_all(line.as_bytes());
        }
    }

    fn flush(&self) {}
}

pub fn path(directory: &Path) -> PathBuf {
    directory.join("fluxdock.log")
}

/// Failing to log must never stop the dock, so problems are only printed.
pub fn init(directory: &Path) {
    if let Err(error) = try_init(directory) {
        eprintln!("Logging is unavailable: {error}");
    }
}

fn try_init(directory: &Path) -> std::io::Result<()> {
    fs::create_dir_all(directory)?;
    let path = path(directory);
    if fs::metadata(&path).is_ok_and(|data| data.len() > MAX_BYTES) {
        fs::rename(&path, directory.join("fluxdock.old.log"))?;
    }
    let file = Mutex::new(OpenOptions::new().create(true).append(true).open(path)?);
    if log::set_boxed_logger(Box::new(FileLogger { file })).is_ok() {
        log::set_max_level(LevelFilter::Info);
    }
    Ok(())
}
