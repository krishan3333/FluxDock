//! Preferences, stored as readable JSON in the user's roaming profile.

mod dock;
mod places;
mod shortcut;
pub mod window;

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::applications::AppIdentity;

pub use dock::{DockPreferences, Theme};
pub use shortcut::Shortcut;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    #[serde(deserialize_with = "dock::lenient")]
    pub dock: DockPreferences,
    /// `None` until the first run has chosen the initial pins.
    pub pinned: Option<Vec<AppIdentity>>,
    /// Applications the user does not want to see in the dock.
    pub excluded: Vec<AppIdentity>,
    /// Applications started from FluxDock, latest first.
    pub recent: Vec<String>,
}

pub struct PreferenceStore {
    path: PathBuf,
}

impl PreferenceStore {
    pub fn new(directory: &Path) -> Self {
        Self {
            path: directory.join("preferences.json"),
        }
    }

    /// Never fails: an unreadable file is set aside and defaults are used, so a
    /// damaged file cannot stop the dock from starting.
    pub fn load(&self) -> Preferences {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Preferences::default(),
            Err(error) => {
                log::error!("Could not read preferences: {error}");
                return Preferences::default();
            }
        };
        serde_json::from_str(&text).unwrap_or_else(|error| {
            log::error!("Preferences are damaged and were set aside: {error}");
            if let Err(error) = fs::rename(&self.path, self.path.with_extension("damaged.json")) {
                log::error!("Could not set preferences aside: {error}");
            }
            Preferences::default()
        })
    }

    /// Writes to a temporary file first so a crash cannot truncate the original.
    pub fn save(&self, preferences: &Preferences) -> io::Result<()> {
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory)?;
        }
        let temporary = self.path.with_extension("tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(preferences)?)?;
        fs::rename(&temporary, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{applications::LaunchTarget, system::Widget};

    fn store(name: &str) -> (PathBuf, PreferenceStore) {
        let directory =
            std::env::temp_dir().join(format!("fluxdock-test-{}-{name}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let store = PreferenceStore::new(&directory);
        (directory, store)
    }

    #[test]
    fn round_trips_and_defaults_when_missing() {
        let (directory, store) = store("round-trip");
        assert_eq!(store.load(), Preferences::default());
        let preferences = Preferences {
            dock: DockPreferences {
                always_on_top: false,
                timer_minutes: 40,
                theme: Theme::Light,
                launcher_shortcut: "Ctrl+Win+K".into(),
                display: Some("second".into()),
                widgets: vec![Widget::Cpu, Widget::Clock],
                ..Default::default()
            },
            excluded: Vec::new(),
            recent: vec!["exe:c:\\é.exe".into()],
            pinned: Some(vec![AppIdentity {
                id: "exe:c:\\é.exe".into(),
                name: "É".into(),
                target: LaunchTarget::Executable("C:\\É.exe".into()),
            }]),
        };
        store.save(&preferences).unwrap();
        store.save(&preferences).unwrap();
        assert_eq!(store.load(), preferences);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn damaged_file_is_kept_aside() {
        let (directory, store) = store("damaged");
        fs::write(directory.join("preferences.json"), "{ not json").unwrap();
        assert_eq!(store.load(), Preferences::default());
        assert!(directory.join("preferences.damaged.json").exists());
        assert!(!directory.join("preferences.json").exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn missing_fields_use_defaults() {
        let parsed: Preferences =
            serde_json::from_str(r#"{"dock":{"alwaysOnTop":false}}"#).unwrap();
        assert!(!parsed.dock.always_on_top && parsed.dock.magnification);
        assert!(parsed.pinned.is_none() && parsed.recent.is_empty());
        assert_eq!(parsed.dock.widgets, Widget::DEFAULT);
        assert!(parsed.dock.launcher_shortcut.parse::<Shortcut>().is_ok());
        assert!(parsed.dock.clipboard_shortcut.parse::<Shortcut>().is_ok());
        // Nothing is remembered, and no key taken, before the user agrees.
        assert_eq!(parsed.dock.active_clipboard_shortcut(), None);
    }
}
