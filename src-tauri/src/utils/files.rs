//! Reading and writing files that must not be lost.

use std::{
    ffi::OsString,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

/// Virus scanners and backups may hold a file for a moment.
pub fn read_patiently(path: &Path) -> io::Result<Vec<u8>> {
    patiently(|| fs::read(path))
}

/// Tries again for a moment, unless there is nothing there.
pub fn patiently<T>(action: impl Fn() -> io::Result<T>) -> io::Result<T> {
    for _ in 0..5 {
        match action() {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                thread::sleep(Duration::from_millis(50));
            }
            result => return result,
        }
    }
    action()
}

/// Keeps a file that cannot be read, next to any that were kept before: `a.bin`
/// becomes `a.damaged.bin`, then `a.damaged-2.bin`.
pub fn set_aside(path: &Path) -> io::Result<()> {
    let named = |number: u32| {
        let mut ending = OsString::from(match number {
            1 => "damaged".to_owned(),
            _ => format!("damaged-{number}"),
        });
        if let Some(own) = path.extension() {
            ending.push(".");
            ending.push(own);
        }
        path.with_extension(ending)
    };
    let free = (1..).map(named).find(|name| !name.exists());
    match fs::rename(path, free.unwrap_or_default()) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Writes a whole file, or changes nothing. What is unfinished has a name of its
/// own, takes that of no other file, and never stays behind.
pub fn replace(path: &Path, data: &[u8]) -> io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new(""));
    fs::create_dir_all(folder)?;
    let (unfinished, mut file) = begin(folder)?;
    // Otherwise a power cut could leave the new name with nothing in it.
    let written = file.write_all(data).and_then(|()| file.sync_all());
    drop(file);
    written
        .and_then(|()| fs::rename(&unfinished, path))
        .inspect_err(|_| {
            if let Err(error) = fs::remove_file(&unfinished) {
                log::error!("An unfinished file stays behind: {error}");
            }
        })
}

fn begin(folder: &Path) -> io::Result<(PathBuf, fs::File)> {
    const TRIES: u32 = 100;
    let mut last = io::Error::from(io::ErrorKind::AlreadyExists);
    for number in 0..TRIES {
        let path = folder.join(format!("fluxdock-{}-{number}.tmp", std::process::id()));
        match fs::File::create_new(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => last = error,
            Err(error) => return Err(error),
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let name = format!("fluxdock-test-{}-files-{name}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn names(folder: &Path) -> Vec<String> {
        let entries = fs::read_dir(folder).unwrap().flatten();
        let mut names: Vec<_> = entries
            .map(|entry| entry.file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_neighbour_is_left_alone_and_nothing_unfinished_stays() {
        let folder = folder("replace");
        let path = folder.join("mine.fluxdock");
        fs::write(folder.join("mine.tmp"), "theirs").unwrap();
        replace(&path, b"one").unwrap();
        replace(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(fs::read(folder.join("mine.tmp")).unwrap(), b"theirs");
        // A folder with that name cannot be replaced.
        fs::create_dir(folder.join("taken")).unwrap();
        assert!(replace(&folder.join("taken"), b"private").is_err());
        assert_eq!(names(&folder), ["mine.fluxdock", "mine.tmp", "taken"]);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn each_damaged_file_is_kept() {
        let folder = folder("aside");
        let path = folder.join("a.bin");
        for text in ["one", "two"] {
            fs::write(&path, text).unwrap();
            set_aside(&path).unwrap();
        }
        set_aside(&path).unwrap(); // There is nothing any more.
        assert_eq!(names(&folder), ["a.damaged-2.bin", "a.damaged.bin"]);
        fs::remove_dir_all(folder).unwrap();
    }
}
