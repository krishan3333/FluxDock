//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//! Reading, checking and writing backups.

use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::Path,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Folders, Part, PARTS};
use crate::{
    platform::secret,
    settings::Preferences,
    utils::{Error, Result},
};

const FORMAT: u32 = 1;
const ABOUT: &str = "A FluxDock backup. It is not encrypted: anyone who has this file can read it.";
/// The backup that waits for the next start.
const WAITING: &str = "restore.bin";
/// What was there before each of the last restores, a folder for each.
const BEFORE: &str = "before-restore";
/// Whoever picks the wrong file first still has their own.
const KEPT: usize = 5;

pub const UNKNOWN: Error = Error::Explained("This is not a FluxDock backup, or it is damaged");
const NEWER: Error =
    Error::Explained("A newer version of FluxDock made this backup. Update FluxDock first");

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Backup {
    /// For whoever opens the file in an editor.
    about: String,
    format: u32,
    version: String,
    /// What there was nothing of is left out.
    parts: BTreeMap<String, Value>,
}

#[derive(Serialize, Deserialize)]
struct Waiting {
    /// The folder with what was there.
    before: String,
    parts: BTreeMap<String, Value>,
}

impl Backup {
    pub fn collect(folders: &Folders) -> Result<Self> {
        let mut parts = BTreeMap::new();
        for part in PARTS {
            let data = match fs::read(folders.path(part)) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                data => data?,
            };
            // What is there but cannot be read must not end up as nothing.
            let data = if part.secret {
                secret::unprotect(&data)?
            } else {
                data
            };
            parts.insert(part.name.to_owned(), serde_json::from_slice(&data)?);
        }
        Ok(Self {
            about: ABOUT.into(),
            format: FORMAT,
            version: env!("CARGO_PKG_VERSION").into(),
            parts,
        })
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec_pretty(self)?)
    }

    /// All of it, or nothing at all.
    pub fn parse(data: &[u8]) -> Result<Self> {
        #[derive(Deserialize)]
        struct Format {
            format: u32,
        }
        let Format { format } = serde_json::from_slice(data).map_err(|_| UNKNOWN)?;
        if format > FORMAT {
            return Err(NEWER);
        }
        let mut backup: Self = serde_json::from_slice(data).map_err(|_| UNKNOWN)?;
        backup.parts.retain(|name, _| part(name).is_some());
        for (name, value) in &backup.parts {
            let data = serde_json::to_vec(value)?;
            if !part(name).is_some_and(|part| (part.check)(&data)) {
                log::warn!("The {name} of a backup cannot be read");
                return Err(UNKNOWN);
            }
        }
        if backup.parts.is_empty() {
            return Err(UNKNOWN);
        }
        Ok(backup)
    }

    pub fn titles(&self) -> Vec<&'static str> {
        let there = |part: &&Part| self.parts.contains_key(part.name);
        PARTS.iter().filter(there).map(|part| part.title).collect()
    }
}

fn part(name: &str) -> Option<&'static Part> {
    PARTS.iter().find(|part| part.name == name)
}

/// Screen time is not in a backup, and a shorter time to keep it would delete
/// days that nothing brings back.
fn keep_screen_time(folders: &Folders, parts: &mut BTreeMap<String, Value>) {
    let Some(value) = parts.get_mut("preferences") else {
        return;
    };
    let now = PARTS
        .iter()
        .find(|part| part.name == "preferences")
        .and_then(|part| fs::read(folders.path(part)).ok())
        .and_then(|data| serde_json::from_slice::<Preferences>(&data).ok());
    let new = serde_json::from_value::<Preferences>(value.clone()).ok();
    if let (Some(now), Some(new)) = (now, new) {
        let (now, new) = (now.dock.screen_time_keep, new.dock.screen_time_keep);
        if now.days() > new.days() {
            if let Ok(longer) = serde_json::to_value(now) {
                value["dock"]["screenTimeKeep"] = longer;
            }
        }
    }
}

/// Copies what is there now and leaves the backup for the next start.
pub fn stage(folders: &Folders, mut backup: Backup) -> Result<()> {
    let all = folders.data.join(BEFORE);
    fs::create_dir_all(&all)?;
    let mut numbers = numbered(&all);
    let number = numbers.last().map_or(1, |last| last + 1);
    let folder = all.join(number.to_string());
    fs::create_dir(&folder)?;
    for part in PARTS {
        copy_or_remove(&folders.path(part), &folder.join(part.file))?;
    }
    keep_screen_time(folders, &mut backup.parts);
    let waiting = Waiting {
        before: number.to_string(),
        parts: backup.parts,
    };
    let data = secret::protect(&serde_json::to_vec(&waiting)?)?;
    write(&folders.data.join(WAITING), &data)?;
    numbers.push(number);
    for old in &numbers[..numbers.len().saturating_sub(KEPT)] {
        if let Err(error) = fs::remove_dir_all(all.join(old.to_string())) {
            log::warn!("Could not delete what was there before an old restore: {error}");
        }
    }
    Ok(())
}

/// The folders that were made here, oldest first.
fn numbered(folder: &Path) -> Vec<u32> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut numbers: Vec<u32> = files
        .filter_map(|file| file.file_name().to_str()?.parse().ok())
        .collect();
    numbers.sort_unstable();
    numbers
}

/// Makes `to` the same as `from`, also when that is nothing.
fn copy_or_remove(from: &Path, to: &Path) -> io::Result<()> {
    match fs::copy(from, to) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => match fs::remove_file(to) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        },
        copied => copied.map(drop),
    }
}

/// Returns whether a backup was waiting. If it cannot be put in place as a
/// whole, everything is as it was before.
pub fn finish(folders: &Folders) -> Result<bool> {
    let file = folders.data.join(WAITING);
    let data = match fs::read(&file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        data => data?,
    };
    let result = secret::unprotect(&data)
        .and_then(|data| Ok(serde_json::from_slice::<Waiting>(&data)?))
        .and_then(|waiting| {
            put(folders, &waiting.parts).inspect_err(|_| {
                let before = folders.data.join(BEFORE).join(&waiting.before);
                if !before.is_dir() {
                    return;
                }
                for part in PARTS {
                    let old = before.join(part.file);
                    if let Err(error) = copy_or_remove(&old, &folders.path(part)) {
                        log::error!("Could not put {} back: {error}", part.file);
                    }
                }
            })
        });
    // Otherwise it would be tried at every start, over newer changes.
    fs::remove_file(&file)?;
    result.map(|()| true)
}

fn put(folders: &Folders, parts: &BTreeMap<String, Value>) -> Result<()> {
    for (name, value) in parts {
        let Some(part) = part(name) else { continue };
        let data = if part.secret {
            secret::protect(&serde_json::to_vec(value)?)?
        } else {
            serde_json::to_vec_pretty(value)?
        };
        write(&folders.path(part), &data)?;
    }
    Ok(())
}

/// Writes to a temporary file first so a crash cannot truncate the original.
pub fn write(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("tmp");
    let mut file = fs::File::create(&temporary)?;
    file.write_all(data)?;
    file.sync_all()?;
    drop(file);
    Ok(fs::rename(&temporary, path)?)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn folders(name: &str) -> Folders {
        let name = format!("fluxdock-test-{}-backup-{name}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        let folders = Folders {
            settings: folder.join("roaming"),
            data: folder.join("local"),
        };
        fs::create_dir_all(&folders.settings).unwrap();
        fs::create_dir_all(&folders.data).unwrap();
        folders
    }

    fn clean(folders: Folders) {
        fs::remove_dir_all(folders.data.parent().unwrap()).unwrap();
    }

    fn todo(text: &str) -> Value {
        json!([{ "id": 1, "text": text, "due": null, "done": false }])
    }

    fn fill(folders: &Folders, theme: &str, text: &str) {
        let parts = [
            ("preferences".into(), json!({ "dock": { "theme": theme } })),
            ("todos".into(), todo(text)),
        ];
        put(folders, &BTreeMap::from(parts)).unwrap();
    }

    fn theme(folders: &Folders) -> Value {
        Backup::collect(folders).unwrap().parts["preferences"]["dock"]["theme"].clone()
    }

    #[test]
    fn comes_back_on_another_computer_as_it_was() {
        let (old, new) = (folders("old"), folders("new"));
        fill(&old, "light", "Café");
        let data = Backup::collect(&old).unwrap().to_bytes().unwrap();
        let text = String::from_utf8(data.clone()).unwrap();
        assert!(text.contains("not encrypted") && text.contains("Café"));
        let backup = Backup::parse(&data).unwrap();
        assert_eq!(
            backup.titles(),
            ["Settings and pinned applications", "To-dos and reminders"]
        );
        stage(&new, backup.clone()).unwrap();
        // Nothing changes before the next start.
        assert!(Backup::collect(&new).unwrap().parts.is_empty());
        assert!(finish(&new).unwrap());
        assert_eq!(Backup::collect(&new).unwrap(), backup);
        let stored = fs::read(new.data.join("todos.bin")).unwrap();
        assert!(!stored.windows(3).any(|part| part == b"Caf"));
        assert!(!finish(&new).unwrap());
        clean(old);
        clean(new);
    }

    #[test]
    fn what_was_there_is_kept_and_what_is_not_in_the_backup_stays() {
        let folders = folders("kept");
        fill(&folders, "dark", "mine");
        let only_settings = json!({ "about": "", "format": 1, "version": "0", "future": 1,
            "parts": { "preferences": { "dock": { "theme": "light" } }, "unheard of": 7 } });
        for _ in 0..KEPT + 2 {
            let backup = Backup::parse(only_settings.to_string().as_bytes()).unwrap();
            stage(&folders, backup).unwrap();
            assert!(finish(&folders).unwrap());
        }
        assert_eq!(theme(&folders), "light");
        assert_eq!(
            Backup::collect(&folders).unwrap().parts["todos"],
            todo("mine")
        );
        let before = folders.data.join(BEFORE);
        assert_eq!(numbered(&before), [3, 4, 5, 6, 7]);
        assert!(before.join("7/preferences.json").exists());
        assert!(before.join("7/todos.bin").exists());
        clean(folders);
    }

    #[test]
    fn a_backup_that_cannot_be_put_in_place_changes_nothing() {
        let folders = folders("failed");
        fill(&folders, "dark", "mine");
        let mut backup = Backup::collect(&folders).unwrap();
        backup.parts.insert(
            "preferences".into(),
            json!({ "dock": { "theme": "light" } }),
        );
        stage(&folders, backup).unwrap();
        // The second part cannot be written.
        fs::create_dir(folders.data.join("todos.tmp")).unwrap();
        assert!(finish(&folders).is_err());
        assert_eq!(theme(&folders), "dark");
        assert!(!finish(&folders).unwrap());
        clean(folders);
    }

    #[test]
    fn refuses_what_it_does_not_understand() {
        let with = |format: u32, parts: Value| {
            let file = json!({ "about": "", "format": format, "version": "9", "parts": parts });
            Backup::parse(file.to_string().as_bytes())
        };
        assert!(with(1, json!({ "todos": todo("a") })).is_ok());
        let message = |result: Result<Backup>| result.unwrap_err().to_string();
        assert!(message(with(2, json!({}))).contains("newer"));
        for parts in [
            json!({}),
            json!({ "unheard of": 1 }),
            json!({ "todos": "nonsense" }),
            json!({ "todos": todo("a"), "preferences": { "pinned": 5 } }),
        ] {
            assert!(message(with(1, parts)).contains("not a FluxDock backup"));
        }
        assert!(Backup::parse(b"{}").is_err() && Backup::parse(b"\xff").is_err());
    }

    #[test]
    fn screen_time_is_never_kept_for_less() {
        let folders = folders("screen-time");
        let preferences = |keep: &str| json!({ "dock": { "screenTimeKeep": keep } });
        let keep = |now: &str, new: &str| {
            let of = |keep| BTreeMap::from([("preferences".into(), preferences(keep))]);
            put(&folders, &of(now)).unwrap();
            let mut parts = of(new);
            keep_screen_time(&folders, &mut parts);
            parts["preferences"]["dock"]["screenTimeKeep"].clone()
        };
        assert_eq!(keep("oneYear", "twoWeeks"), "oneYear");
        assert_eq!(keep("twoWeeks", "threeMonths"), "threeMonths");
        clean(folders);
    }
}
