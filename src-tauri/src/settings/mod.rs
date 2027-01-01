//! Preferences, stored as readable JSON in the user's roaming profile.

mod dock;
mod places;
mod shortcut;
pub mod window;

use std::{
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use serde::{Deserialize, Serialize};

use crate::{
    applications::AppIdentity,
    utils::files::{self, read_patiently, set_aside},
};

pub use dock::{DockPreferences, DragOut, IslandPreferences, Theme};
pub use shortcut::Shortcut;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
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
    /// Something unreadable is still where this belongs.
    in_the_way: AtomicBool,
}

impl PreferenceStore {
    pub fn new(directory: &Path) -> Self {
        Self {
            path: directory.join("preferences.json"),
            in_the_way: AtomicBool::new(false),
        }
    }

    /// Never fails: an unreadable file is set aside and defaults are used, so a
    /// damaged file cannot stop the dock from starting. It is never written over.
    pub fn load(&self) -> Preferences {
        let read = read_patiently(&self.path).and_then(|data| Ok(serde_json::from_slice(&data)?));
        match read {
            Ok(preferences) => return preferences,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                log::error!("Preferences could not be read and are set aside: {error}");
                if let Err(error) = set_aside(&self.path) {
                    log::error!("Could not set preferences aside: {error}");
                    self.in_the_way.store(true, Ordering::Relaxed);
                }
            }
        }
        Preferences::default()
    }

    /// Writes to a temporary file first so a crash cannot truncate the original.
    pub fn save(&self, preferences: &Preferences) -> io::Result<()> {
        if self.in_the_way.load(Ordering::Relaxed) {
            set_aside(&self.path)?;
            self.in_the_way.store(false, Ordering::Relaxed);
        }
        files::replace(&self.path, &serde_json::to_vec_pretty(preferences)?)
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, os::windows::fs::OpenOptionsExt};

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
    fn a_file_that_another_program_holds_is_never_written_over() {
        let (directory, store) = store("held");
        let path = directory.join("preferences.json");
        let old = Preferences {
            recent: vec!["exe:c:\\a.exe".into()],
            ..Default::default()
        };
        store.save(&old).unwrap();
        // Nobody else may read, write or rename it meanwhile.
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap();
        assert_eq!(store.load(), Preferences::default());
        assert!(store.save(&Preferences::default()).is_err());
        drop(held);
        store.save(&Preferences::default()).unwrap();
        assert_eq!(store.load(), Preferences::default());
        fs::rename(directory.join("preferences.damaged.json"), &path).unwrap();
        assert_eq!(store.load(), old);
        fs::remove_dir_all(directory).unwrap();
    }

    /// Everything that version stored, and nothing as it was at first.
    #[test]
    fn a_file_from_version_0_1_0_keeps_every_choice() {
        let old = serde_json::json!({
            "dock": {
                "alwaysOnTop": false, "autoHide": true, "hideInFullscreen": false,
                "alignment": "left", "display": "second", "launcherShortcut": "Ctrl+Win+K",
                "timerMinutes": 40, "theme": "light", "accentSource": "wallpaper",
                "accentColor": "#112233", "transparency": 50, "blur": false,
                "dockLayout": "unified", "appBackground": false, "widgetBackground": false,
                "islandBackground": false, "controlBackground": false, "indicatorStyle": "dots",
                "iconShadow": true, "iconSpacing": 8, "cornerRadius": 10, "dockSize": 60,
                "iconSize": 36, "bottomMargin": 6, "animationSpeed": 150, "springiness": 10,
                "magnification": false, "magnificationScale": 140, "reduceMotion": true,
                "widgets": ["volume", "cpu"],
                "island": { "enabled": false, "media": false, "volume": false,
                    "microphone": false, "battery": false },
                "tray": false,
                "places": { "left": ["volume"], "center": ["cpu", "memory", "network", "battery",
                    "clock", "island", "launcher", "apps", "tray"], "right": ["controls"] },
                "launcherButton": false, "runningApps": false, "groupWindows": false,
                "performanceMode": true,
            },
            "pinned": [{ "id": "exe:c:\\a.exe", "name": "A", "target": { "kind": "executable", "value": "C:\\a.exe" } }],
            "excluded": [], "recent": ["exe:c:\\a.exe"],
        });
        let (directory, store) = store("0.1.0");
        fs::write(directory.join("preferences.json"), old.to_string()).unwrap();
        let read = store.load();
        let now = serde_json::to_value(&read).unwrap();
        assert_eq!(now["pinned"], old["pinned"]);
        assert_eq!(now["recent"], old["recent"]);
        for (name, value) in old["dock"].as_object().unwrap() {
            match name.as_str() {
                // These have grown since, by parts that are off.
                "island" => {
                    for (part, shown) in value.as_object().unwrap() {
                        assert_eq!(&now["dock"]["island"][part], shown, "{part}");
                    }
                }
                "places" => {
                    let mut places = now["dock"]["places"].clone();
                    for side in ["left", "center", "right"] {
                        let side = places[side].as_array_mut().unwrap();
                        let later = ["weather", "speed", "microphone", "language", "bin"];
                        side.retain(|piece| !later.iter().any(|later| piece == later));
                    }
                    assert_eq!(&places, value);
                }
                _ => assert_eq!(&now["dock"][name], value, "{name}"),
            }
        }
        // Whatever reads private things or uses the internet stays off.
        assert!(!read.dock.island.notifications && !read.dock.clipboard);
        assert!(read.dock.weather_place.is_none());
        assert!(!read.dock.widgets.contains(&Widget::Weather));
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
