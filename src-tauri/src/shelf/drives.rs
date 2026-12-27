//! Asks whether files are still there. A drive that is far away or asleep can
//! take a minute to answer, and nobody should have to wait that long for it.

use std::{
    collections::HashMap,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    sync::{mpsc, Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use super::items::Kind;

/// Answers come at once from any drive that is awake.
const PATIENCE: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Drives {
    /// Those being asked, and when they last answered. Never two questions at a
    /// time, so that a silent drive cannot keep more than one thread.
    asked: Mutex<HashMap<OsString, Instant>>,
    done: Condvar,
}

fn look(path: &Path) -> Kind {
    match fs::metadata(path) {
        Ok(data) if data.is_dir() => Kind::Folder,
        Ok(_) => Kind::File,
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => Kind::File,
        Err(_) => Kind::Missing,
    }
}

/// `C:` or `\\server\share`.
fn drive(path: &Path) -> OsString {
    let first = path.components().next();
    first.map_or_else(OsString::new, |part| part.as_os_str().to_ascii_lowercase())
}

impl Drives {
    /// In the same order. `None` where the drive did not answer in time.
    pub fn look(self: &Arc<Self>, paths: &[PathBuf]) -> Vec<Option<Kind>> {
        self.ask(paths, look, PATIENCE)
    }

    fn ask(
        self: &Arc<Self>,
        paths: &[PathBuf],
        look: fn(&Path) -> Kind,
        patience: Duration,
    ) -> Vec<Option<Kind>> {
        let mut found = vec![None; paths.len()];
        let mut drives: HashMap<_, Vec<_>> = HashMap::new();
        for (index, path) in paths.iter().enumerate() {
            let same = drives.entry(drive(path)).or_default();
            same.push((index, path.clone()));
        }
        for (drive, paths) in drives {
            if !self.reserve(&drive, patience) {
                continue;
            }
            let (sender, answers) = mpsc::channel();
            let this = self.clone();
            thread::spawn(move || {
                for (index, path) in paths {
                    let kind = look(&path);
                    this.asked().insert(drive.clone(), Instant::now());
                    if sender.send((index, kind)).is_err() {
                        break; // Nobody waits for the rest any more.
                    }
                }
                this.asked().remove(&drive);
                this.done.notify_all();
            });
            while let Ok((index, kind)) = answers.recv_timeout(patience) {
                found[index] = Some(kind);
            }
        }
        found
    }

    /// Waits for whoever else asks this drive, unless it has become silent.
    fn reserve(&self, drive: &OsString, patience: Duration) -> bool {
        let mut asked = self.asked();
        while let Some(last) = asked.get(drive) {
            let Some(left) = patience.checked_sub(last.elapsed()) else {
                return false;
            };
            let waited = self.done.wait_timeout(asked, left);
            asked = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
        asked.insert(drive.clone(), Instant::now());
        true
    }

    fn asked(&self) -> MutexGuard<'_, HashMap<OsString, Instant>> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_files_from_folders_and_from_nothing() {
        let folder = std::env::temp_dir().join(format!("fluxdock-shelf-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("a.txt");
        fs::write(&file, "a").unwrap();
        let drives = Arc::<Drives>::default();
        let paths = [file.clone(), folder.clone(), "relative".into()];
        assert_eq!(
            drives.look(&paths)[..2],
            [Some(Kind::File), Some(Kind::Folder)]
        );
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(drives.look(&[file]), [Some(Kind::Missing)]);
    }

    #[test]
    fn nobody_waits_for_a_silent_drive() {
        fn sometimes(path: &Path) -> Kind {
            if path.starts_with("Z:\\") {
                thread::sleep(Duration::from_millis(1500));
            }
            Kind::File
        }
        let patience = Duration::from_millis(300);
        let drives = Arc::<Drives>::default();
        let paths = ["Z:\\a", "C:\\a", "z:\\b", "C:\\b"].map(PathBuf::from);
        let started = Instant::now();
        let file = Some(Kind::File);
        let ask = || drives.ask(&paths, sometimes, patience);
        assert_eq!(ask(), [None, file, None, file]);
        assert!(started.elapsed() < Duration::from_millis(1000));
        // It is still busy, so it is not even asked.
        let again = Instant::now();
        assert_eq!(ask(), [None, file, None, file]);
        assert!(again.elapsed() < Duration::from_millis(200));
        // Later it gets another chance.
        thread::sleep(Duration::from_millis(1500));
        assert!(drives.asked().is_empty());
    }

    #[test]
    fn many_can_ask_at_once() {
        fn slowly(_: &Path) -> Kind {
            thread::sleep(Duration::from_millis(20));
            Kind::File
        }
        let drives = Arc::<Drives>::default();
        let paths: Vec<_> = (0..10).map(|n| PathBuf::from(format!("C:\\{n}"))).collect();
        thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    // Longer than the patience together, but it keeps answering.
                    let found = drives.ask(&paths, slowly, Duration::from_millis(150));
                    assert_eq!(found, [Some(Kind::File); 10]);
                });
            }
        });
        assert!(drives.asked().is_empty());
    }
}
