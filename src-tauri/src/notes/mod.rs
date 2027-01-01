//! Notes the user writes in the hub. They are stored encrypted for the user's
//! Windows account, and there is no file until the first one is written.

use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::{
    platform::clock,
    utils::{
        sealed::{Opened, Sealed},
        Error, Result,
    },
};

const MOST: usize = 500;
/// In characters; also in `src/components/hub/notes/`.
const LONGEST: usize = 100_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    /// Chosen by the UI, so that it can go on writing before the first save.
    id: u64,
    text: String,
    /// Milliseconds since 1970.
    changed_at: u64,
}

#[derive(Debug, Serialize)]
pub struct NotesView {
    /// The last written in first.
    notes: Vec<Note>,
    /// Something the user should know about them.
    problem: Option<&'static str>,
}

/// Whether these are notes as they are stored, once decrypted.
pub fn is_list(data: &[u8]) -> bool {
    serde_json::from_slice::<Vec<Note>>(data).is_ok()
}

struct Live {
    notes: Vec<Note>,
    /// The one that was deleted last, until the next start.
    removed: Option<Note>,
    problem: Option<&'static str>,
    file: Sealed,
}

impl Live {
    fn open(path: PathBuf) -> Self {
        let (file, opened) = Sealed::open(path, "notes");
        let problem = matches!(opened, Opened::Unreadable)
            .then_some("Your earlier notes could not be read. They are kept next to the new ones");
        Self {
            notes: match opened {
                Opened::Read(notes) => notes,
                _ => Vec::new(),
            },
            removed: None,
            problem,
            file,
        }
    }

    fn view(&self) -> NotesView {
        NotesView {
            notes: self.notes.clone(),
            problem: self.problem,
        }
    }

    /// Makes a change only once it is safely on disk.
    fn replace(&mut self, mut notes: Vec<Note>) -> Result<()> {
        notes.sort_by_key(|note| std::cmp::Reverse(note.changed_at));
        self.file.save((!notes.is_empty()).then_some(&notes))?;
        self.notes = notes;
        self.problem = None;
        Ok(())
    }

    fn write(&mut self, id: u64, text: String, now: u64) -> Result<()> {
        if text.chars().count() > LONGEST {
            return Err(Error::Told("That note is too long to be saved"));
        }
        let mut notes = self.notes.clone();
        // A note with nothing in it is none.
        if text.trim().is_empty() {
            notes.retain(|note| note.id != id);
        } else if let Some(note) = notes.iter_mut().find(|note| note.id == id) {
            if note.text == text {
                return Ok(());
            }
            (note.text, note.changed_at) = (text, now);
        } else if notes.len() >= MOST {
            return Err(Error::Told("There are too many notes. Delete one first"));
        } else {
            notes.push(Note {
                id,
                text,
                changed_at: now,
            });
        }
        if notes == self.notes {
            return Ok(());
        }
        self.replace(notes)
    }

    fn remove(&mut self, id: u64) -> Result<()> {
        let Some(index) = self.notes.iter().position(|note| note.id == id) else {
            return Ok(());
        };
        let mut notes = self.notes.clone();
        let removed = notes.remove(index);
        self.replace(notes)?;
        self.removed = Some(removed);
        Ok(())
    }

    fn restore(&mut self) -> Result<()> {
        let Some(note) = self.removed.clone() else {
            return Err(Error::Told("There is nothing to bring back"));
        };
        let mut notes = self.notes.clone();
        notes.retain(|other| other.id != note.id);
        notes.push(note);
        self.replace(notes)?;
        self.removed = None;
        Ok(())
    }
}

pub struct Notes {
    path: PathBuf,
    /// Read when they are asked for, so that they cost nothing before.
    live: Mutex<Option<Live>>,
}

pub fn start(app: &AppHandle) -> Result<()> {
    app.manage(Notes {
        path: app.path().app_local_data_dir()?.join("notes.bin"),
        live: Mutex::default(),
    });
    Ok(())
}

impl Notes {
    fn with<T>(&self, action: impl FnOnce(&mut Live) -> T) -> T {
        let mut live: MutexGuard<Option<Live>> =
            self.live.lock().unwrap_or_else(PoisonError::into_inner);
        action(live.get_or_insert_with(|| Live::open(self.path.clone())))
    }

    fn change(&self, action: impl FnOnce(&mut Live) -> Result<()>) -> Result<NotesView> {
        self.with(|live| action(live).map(|()| live.view()))
    }
}

#[tauri::command(async)]
pub fn notes(notes: State<Notes>) -> NotesView {
    notes.with(|live| live.view())
}

/// Writes a note down, or forgets it once there is nothing in it.
#[tauri::command(async)]
pub fn write_note(notes: State<Notes>, id: u64, text: String) -> Result<NotesView> {
    notes.change(|live| live.write(id, text, clock::now()))
}

#[tauri::command(async)]
pub fn remove_note(notes: State<Notes>, id: u64) -> Result<NotesView> {
    notes.change(|live| live.remove(id))
}

/// Brings back the one that was deleted last.
#[tauri::command(async)]
pub fn restore_note(notes: State<Notes>) -> Result<NotesView> {
    notes.change(Live::restore)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("fluxdock-test-{}-notes-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn texts(live: &Live) -> Vec<&str> {
        live.notes.iter().map(|note| note.text.as_str()).collect()
    }

    #[test]
    fn notes_are_encrypted_and_the_last_written_in_comes_first() {
        let folder = folder("kept");
        let path = folder.join("notes.bin");
        let mut live = Live::open(path.clone());
        live.write(1, "  ".into(), 1).unwrap();
        assert!(!folder.exists(), "nothing was written down yet");
        live.write(1, "very private".into(), 1).unwrap();
        live.write(2, "second".into(), 2).unwrap();
        assert_eq!(texts(&live), ["second", "very private"]);
        live.write(1, "very private, still".into(), 3).unwrap();
        // The same text again is no change.
        live.write(2, "second".into(), 4).unwrap();
        assert_eq!(texts(&live), ["very private, still", "second"]);

        let data = fs::read(&path).unwrap();
        assert!(!data.windows(7).any(|part| part == b"private"));
        assert_eq!(texts(&Live::open(path.clone())), texts(&live));

        live.write(1, String::new(), 5).unwrap();
        live.write(2, "\n".into(), 5).unwrap();
        assert!(!path.exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_deleted_note_can_be_brought_back_as_it_was() {
        let folder = folder("undo");
        let mut live = Live::open(folder.join("notes.bin"));
        assert!(live.restore().is_err());
        live.write(1, "first".into(), 1).unwrap();
        live.write(2, "second".into(), 2).unwrap();
        live.remove(1).unwrap();
        live.remove(9).unwrap();
        assert_eq!(texts(&live), ["second"]);
        live.restore().unwrap();
        assert_eq!(texts(&live), ["second", "first"]);
        assert!(live.restore().is_err());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn too_much_is_refused_and_damaged_notes_are_kept() {
        let folder = folder("limits");
        let path = folder.join("notes.bin");
        fs::create_dir_all(&folder).unwrap();
        fs::write(&path, "nonsense").unwrap();
        let mut live = Live::open(path);
        assert!(live.problem.is_some());
        assert!(folder.join("notes.damaged.bin").exists());
        assert!(live.write(1, "x".repeat(LONGEST + 1), 1).is_err());
        live.write(1, "x".repeat(LONGEST), 1).unwrap();
        assert!(live.problem.is_none());
        fs::remove_dir_all(folder).unwrap();
    }
}
