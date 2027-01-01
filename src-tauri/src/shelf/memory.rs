//! Keeps the shelf until the next start, if the user wants that. Where somebody
//! keeps their files is private, so it is encrypted for their Windows account.

use std::{
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
};

use crate::utils::{
    sealed::{Opened, Sealed},
    Result,
};

pub struct Memory(Sealed);

impl Memory {
    /// With the files of the last time, latest first. What is there goes when the
    /// user does not want it kept, however that was decided.
    pub fn open(file: PathBuf, wanted: bool) -> (Self, Vec<PathBuf>) {
        if !wanted {
            let (sealed, gone) = Sealed::forget(file);
            if let Err(error) = gone {
                log::error!("Could not delete the remembered shelf: {error}");
            }
            return (Self(sealed), Vec::new());
        }
        let (sealed, opened) = Sealed::open::<Vec<Vec<u16>>>(file, "shelf");
        let paths = match opened {
            Opened::Read(paths) => paths,
            Opened::Nothing | Opened::Unreadable => Vec::new(),
        };
        let paths = paths.iter().map(|path| OsString::from_wide(path).into());
        (Self(sealed), paths.collect())
    }

    /// A name may hold characters that are not valid text, so paths are kept the
    /// way Windows does. Nothing stays of an empty shelf.
    pub fn save(&mut self, paths: &[PathBuf]) -> Result<()> {
        let paths: Vec<Vec<u16>> = paths
            .iter()
            .map(|path| path.as_os_str().encode_wide().collect())
            .collect();
        self.0.save((!paths.is_empty()).then_some(&paths))
    }

    pub fn forget(&mut self) -> Result<()> {
        self.save(&[])
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, os::windows::fs::OpenOptionsExt, thread, time::Duration};

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let id = std::process::id();
        let folder = std::env::temp_dir().join(format!("fluxdock-memory-{name}-{id}"));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn paths_come_back_and_cannot_be_read_by_others() {
        let folder = folder("paths");
        let file = folder.join("shelf.bin");
        let open = || Memory::open(file.clone(), true);
        let (mut memory, before) = open();
        assert!(before.is_empty());
        let half = OsString::from_wide(&[0x43, 0x3a, 0x5c, 0xd800]);
        let paths = vec![PathBuf::from("C:\\secret plans.txt"), half.into()];
        memory.save(&paths).unwrap();
        assert_eq!(open().1, paths);
        let bytes = fs::read(&file).unwrap();
        let secret: Vec<u8> = b"secret".to_vec();
        assert!(!bytes.windows(secret.len()).any(|part| part == secret));

        memory.save(&[]).unwrap();
        assert!(!file.exists());
        memory.forget().unwrap();
        // Each that cannot be read is kept.
        for _ in 0..2 {
            fs::write(&file, "nonsense").unwrap();
            assert!(open().1.is_empty());
        }
        assert!(!file.exists() && folder.join("shelf.damaged.bin").exists());
        assert!(folder.join("shelf.damaged-2.bin").exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_held_for_a_moment_is_waited_for() {
        let folder = folder("held");
        let file = folder.join("shelf.bin");
        let paths = vec![PathBuf::from("C:\\a.txt")];
        Memory::open(file.clone(), true).0.save(&paths).unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&file);
        let scanner = thread::spawn(move || {
            thread::sleep(Duration::from_millis(60));
            drop(held.unwrap());
        });
        assert_eq!(Memory::open(file, true).1, paths);
        scanner.join().unwrap();
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn nothing_stays_once_it_is_not_wanted() {
        let folder = folder("unwanted");
        let file = folder.join("shelf.bin");
        let paths = vec![PathBuf::from("C:\\a.txt")];
        Memory::open(file.clone(), true).0.save(&paths).unwrap();
        assert!(Memory::open(file.clone(), false).1.is_empty());
        assert!(!file.exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
