//! Keeps the shelf until the next start, if the user wants that. Where somebody
//! keeps their files is private, so it is encrypted for their Windows account.

use std::{
    ffi::OsString,
    fs, io,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};

use crate::{platform::secret, utils::Result};

/// Latest first. A name may hold characters that are not valid text, so paths are
/// kept the way Windows does.
pub fn load(file: &Path) -> Vec<PathBuf> {
    let read = || -> Result<Vec<Vec<u16>>> {
        let bytes = match fs::read(file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            bytes => bytes?,
        };
        Ok(serde_json::from_slice(&secret::unprotect(&bytes)?)?)
    };
    match read() {
        Ok(paths) => paths
            .into_iter()
            .map(|path| OsString::from_wide(&path).into())
            .collect(),
        Err(error) => {
            log::error!("The shelf could not be read and was set aside: {error}");
            let _ = fs::rename(file, file.with_extension("damaged.bin"));
            Vec::new()
        }
    }
}

pub fn save(file: &Path, paths: &[PathBuf]) -> Result<()> {
    if paths.is_empty() {
        return forget(file);
    }
    if let Some(directory) = file.parent() {
        fs::create_dir_all(directory)?;
    }
    let paths: Vec<Vec<u16>> = paths
        .iter()
        .map(|path| path.as_os_str().encode_wide().collect())
        .collect();
    let temporary = file.with_extension("tmp");
    fs::write(&temporary, secret::protect(&serde_json::to_vec(&paths)?)?)?;
    Ok(fs::rename(&temporary, file)?)
}

pub fn forget(file: &Path) -> Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_come_back_and_cannot_be_read_by_others() {
        let folder = std::env::temp_dir().join(format!("fluxdock-memory-{}", std::process::id()));
        let file = folder.join("shelf.bin");
        assert!(load(&file).is_empty());
        let half = OsString::from_wide(&[0x43, 0x3a, 0x5c, 0xd800]);
        let paths = vec![PathBuf::from("C:\\secret plans.txt"), half.into()];
        save(&file, &paths).unwrap();
        assert_eq!(load(&file), paths);
        let bytes = fs::read(&file).unwrap();
        let secret: Vec<u8> = b"secret".to_vec();
        assert!(!bytes.windows(secret.len()).any(|part| part == secret));

        save(&file, &[]).unwrap();
        assert!(!file.exists());
        forget(&file).unwrap();
        fs::write(&file, "nonsense").unwrap();
        assert!(load(&file).is_empty());
        assert!(!file.exists() && folder.join("shelf.damaged.bin").exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
