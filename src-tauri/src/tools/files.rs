//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Puts new files beside others, without ever taking the name of one.

use std::{
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
    thread,
};

use super::{Job, Made, LOOK};

/// A name in this folder that is free: `a.png`, `a (2).png` and so on.
fn free_name(folder: &Path, stem: &str, ending: &str) -> PathBuf {
    let mut path = folder.join(format!("{stem}.{ending}"));
    let mut number = 2;
    while path.symlink_metadata().is_ok() {
        path = folder.join(format!("{stem} ({number}).{ending}"));
        number += 1;
    }
    path
}

/// Goes on with the next free name when somebody else takes one meanwhile.
fn until_free<T>(
    folder: &Path,
    stem: &str,
    ending: &str,
    make: impl Fn(&Path) -> io::Result<T>,
) -> io::Result<(PathBuf, T)> {
    const TRIES: usize = 50;
    let mut last = io::Error::from(ErrorKind::AlreadyExists);
    for _ in 0..TRIES {
        let path = free_name(folder, stem, ending);
        match make(&path) {
            Ok(made) => return Ok((path, made)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => last = error,
            Err(error) => return Err(error),
        }
    }
    Err(last)
}

/// Writes a file that was not there before.
pub fn write_new(folder: &Path, stem: &str, ending: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    let (path, mut file) = until_free(folder, stem, ending, |path| {
        OpenOptions::new().write(true).create_new(true).open(path)
    })?;
    file.write_all(bytes).inspect_err(|_| {
        let _ = fs::remove_file(&path);
    })?;
    Ok(path)
}

/// A hard link fails where there is a file already, unlike renaming. Drives that
/// have none are left to a copy into a new file.
fn give_name(from: &Path, to: &Path) -> io::Result<()> {
    match fs::hard_link(from, to) {
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Err(error),
        Err(_) => {
            let mut target = OpenOptions::new().write(true).create_new(true).open(to)?;
            io::copy(&mut fs::File::open(from)?, &mut target)
                .map(drop)
                .inspect_err(|_| {
                    let _ = fs::remove_file(to);
                })
        }
        Ok(()) => Ok(()),
    }
}

/// A file that is being made, under a name that says so. It goes away unless it
/// is finished.
pub struct Unfinished(PathBuf);

impl Unfinished {
    pub fn begin(folder: &Path, name: &str) -> io::Result<Self> {
        write_new(folder, name, "part", &[]).map(Self)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Gives it its name, or the next one that is free.
    pub fn finish(self, folder: &Path, stem: &str, ending: &str) -> io::Result<PathBuf> {
        let named = until_free(folder, stem, ending, |path| give_name(&self.0, path))?;
        Ok(named.0)
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        let path = &self.0;
        if !patiently(|| fs::remove_file(path)) {
            log::warn!("An unfinished file is still in use");
        }
    }
}

/// Removes something that whoever made it can hold on to for a moment longer.
pub fn patiently(remove: impl Fn() -> io::Result<()>) -> bool {
    const TRIES: usize = 10;
    (0..TRIES).any(|attempt| {
        if attempt > 0 {
            thread::sleep(LOOK);
        }
        match remove() {
            Err(error) => error.kind() == ErrorKind::NotFound,
            Ok(()) => true,
        }
    })
}

/// Without what Windows does not allow in names: sheets may have any.
fn cleaned(name: &str) -> String {
    let odd = |c: char| c.is_control() || "<>:\"/\\|?*".contains(c);
    let name = name.replace(odd, "_");
    name.trim().trim_end_matches('.').to_owned()
}

/// Does `make` with the first name that is free for a folder.
fn free_folder(
    folder: &Path,
    name: &str,
    make: impl Fn(&Path) -> io::Result<()>,
) -> io::Result<PathBuf> {
    for number in 1..1000 {
        let path = folder.join(match number {
            1 => name.to_owned(),
            _ => format!("{name} ({number})"),
        });
        if path.symlink_metadata().is_ok() {
            continue;
        }
        match make(&path) {
            Err(_) if path.exists() => {}
            done => return done.map(|()| path),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// Puts what was made beside the original: one file, or a folder of them, such as
/// `report 01.png` or `prices - May.csv`. `Interrupted` when it was stopped.
pub fn place(
    made: &[Made],
    folder: &Path,
    stem: &str,
    ending: &str,
    job: Job,
) -> io::Result<PathBuf> {
    if let [only] = made {
        let part = Unfinished::begin(folder, &format!("{stem}.{ending}"))?;
        fs::copy(&only.file, part.path())?;
        return part.finish(folder, stem, ending);
    }
    // Under a name that says it is not finished, until it is.
    let part = free_folder(folder, &format!("{stem}.part"), |path| fs::create_dir(path))?;
    let digits = made.len().to_string().len();
    let fill = || {
        for (index, Made { file, name }) in made.iter().enumerate() {
            if job.is_stopped() {
                return Err(ErrorKind::Interrupted.into());
            }
            let own = if name.is_empty() {
                format!("{stem} {:0digits$}", index + 1)
            } else {
                format!("{stem} - {}", cleaned(name))
            };
            fs::copy(file, free_name(&part, &own, ending))?;
        }
        // Renaming a folder fails when there is one already.
        free_folder(folder, stem, |path| fs::rename(&part, path))
    };
    fill().inspect_err(|_| {
        let _ = fs::remove_dir_all(&part);
    })
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, sync::atomic::AtomicBool};

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("fluxdock-{name}-{}", std::process::id()));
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
    fn a_name_taken_meanwhile_is_left_alone() {
        let folder = folder("names");
        let part = Unfinished::begin(&folder, "a.png").unwrap();
        fs::write(part.path(), "new").unwrap();
        let theirs = folder.join("a.png");
        let raced = Cell::new(false);
        let (path, ()) = until_free(&folder, "a", "png", |path| {
            if !raced.replace(true) {
                fs::write(&theirs, "theirs").unwrap();
            }
            give_name(part.path(), path)
        })
        .unwrap();
        assert_eq!(fs::read(&theirs).unwrap(), b"theirs");
        assert_eq!(fs::read(path).unwrap(), b"new");
        let again = Unfinished::begin(&folder, "a.png").unwrap();
        let again = again.finish(&folder, "a", "png").unwrap();
        assert!(again.ends_with("a (3).png"));
        drop(Unfinished::begin(&folder, "b.png").unwrap());
        drop(part);
        assert_eq!(names(&folder), ["a (2).png", "a (3).png", "a.png"]);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn several_results_get_a_folder_of_their_own() {
        let folder = folder("place");
        let source = folder.join("source");
        fs::write(&source, "x").unwrap();
        let made = |names: &[&str]| -> Vec<Made> {
            let one = |name: &&str| Made {
                file: source.clone(),
                name: name.to_string(),
            };
            names.iter().map(one).collect()
        };
        let stop = AtomicBool::new(false);
        let job = Job::new(&stop, &|_| {});
        let only = place(&made(&["Only"]), &folder, "a", "csv", job).unwrap();
        assert_eq!(only, folder.join("a.csv"));
        let pages = place(&made(&[""; 10]), &folder, "a", "png", job).unwrap();
        assert_eq!(pages, folder.join("a"));
        let pages = names(&pages);
        assert_eq!(
            (pages[0].as_str(), pages[9].as_str()),
            ("a 01.png", "a 10.png")
        );
        // Names files cannot have, and two that end up the same.
        let sheets = place(&made(&["In|Out", "In\"Out"]), &folder, "a", "csv", job).unwrap();
        assert_eq!(sheets, folder.join("a (2)"));
        assert_eq!(names(&sheets), ["a - In_Out (2).csv", "a - In_Out.csv"]);
        // Nothing stays of what was stopped.
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(place(&made(&["", ""]), &folder, "b", "png", job).is_err());
        assert_eq!(names(&folder), ["a", "a (2)", "a.csv", "source"]);
        fs::remove_dir_all(&folder).unwrap();
    }
}
