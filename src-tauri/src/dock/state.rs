use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
};

use tauri::AppHandle;

use crate::{
    applications::{build_snapshot, reorder, AppIdentity, DockApp, DockSnapshot, RunningWindow},
    events,
    platform::{hit_test::HitRegions, identity},
    settings::{DockPreferences, PreferenceStore, Preferences},
    utils::{Error, Result},
};

/// The dock is on screen only when nothing gives it a reason not to be.
#[derive(Clone, Copy, Debug, Default)]
pub struct Visibility {
    /// The UI has drawn itself.
    pub ready: bool,
    /// The user hid the dock from the tray.
    pub dismissed: bool,
    pub fullscreen: bool,
}

impl Visibility {
    fn is_visible(self) -> bool {
        self.ready && !self.dismissed && !self.fullscreen
    }
}

#[derive(Default)]
struct Live {
    preferences: Preferences,
    windows: Vec<RunningWindow>,
    seen: Vec<String>,
    snapshot: DockSnapshot,
}

impl Live {
    fn pins(&mut self) -> &mut Vec<AppIdentity> {
        self.preferences.pinned.get_or_insert_default()
    }
}

/// The single source of truth. The UI only ever sees snapshots of it.
pub struct DockState {
    store: PreferenceStore,
    live: Mutex<Live>,
    visibility: Mutex<Visibility>,
    pub regions: Arc<HitRegions>,
    pub native_backdrop: AtomicBool,
}

impl DockState {
    pub fn load(directory: &Path) -> Self {
        let store = PreferenceStore::new(directory);
        let mut preferences = store.load();
        if preferences.pinned.is_none() {
            preferences.pinned = Some(identity::initial_pins());
            if let Err(error) = store.save(&preferences) {
                log::error!("Could not save the initial pins: {error}");
            }
        }
        Self {
            store,
            live: Mutex::new(Live {
                preferences,
                ..Default::default()
            }),
            visibility: Mutex::default(),
            regions: Arc::default(),
            native_backdrop: AtomicBool::new(false),
        }
    }

    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records a change and returns whether the dock should now be visible.
    pub fn change_visibility(&self, edit: impl FnOnce(&mut Visibility)) -> bool {
        let mut visibility = self
            .visibility
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        edit(&mut visibility);
        visibility.is_visible()
    }

    pub fn snapshot(&self) -> DockSnapshot {
        self.live().snapshot.clone()
    }

    pub fn preferences(&self) -> DockPreferences {
        self.live().preferences.dock
    }

    pub fn has_native_backdrop(&self) -> bool {
        self.native_backdrop.load(Ordering::Relaxed)
    }

    pub fn app(&self, id: &str) -> Result<DockApp> {
        let live = self.live();
        let app = live.snapshot.apps.iter().find(|app| app.id == id);
        app.cloned().ok_or(Error::UnknownApp)
    }

    /// Looks an application up among pins and open windows.
    pub fn identity(&self, id: &str) -> Result<AppIdentity> {
        let mut live = self.live();
        if let Some(pin) = live.pins().iter().find(|pin| pin.id == id) {
            return Ok(pin.clone());
        }
        let window = live.windows.iter().find(|window| window.app.id == id);
        window
            .map(|window| window.app.clone())
            .ok_or(Error::UnknownApp)
    }

    /// Guards against the UI naming a window the dock does not list.
    pub fn check_window(&self, handle: i64) -> Result<()> {
        let live = self.live();
        let known = live
            .windows
            .iter()
            .any(|window| window.window.handle == handle);
        known.then_some(()).ok_or(Error::WindowGone)
    }

    pub fn set_windows(&self, app: &AppHandle, windows: Vec<RunningWindow>) {
        let mut live = self.live();
        live.windows = windows;
        Self::publish(app, &mut live);
    }

    pub fn set_pinned(&self, app: &AppHandle, id: &str, pinned: bool) -> Result<()> {
        let identity = self.identity(id)?;
        self.change(app, |preferences| {
            let pins = preferences.pinned.get_or_insert_default();
            pins.retain(|pin| pin.id != id);
            if pinned {
                pins.push(identity);
            }
        })
    }

    pub fn reorder_pins(&self, app: &AppHandle, ids: &[String]) -> Result<()> {
        self.change(app, |preferences| {
            reorder(preferences.pinned.get_or_insert_default(), ids);
        })
    }

    pub fn set_preferences(&self, app: &AppHandle, dock: DockPreferences) -> Result<()> {
        self.change(app, |preferences| preferences.dock = dock)?;
        events::preferences(app, dock);
        Ok(())
    }

    /// Applies a change only once it is safely on disk.
    fn change(&self, app: &AppHandle, edit: impl FnOnce(&mut Preferences)) -> Result<()> {
        let mut live = self.live();
        let mut next = live.preferences.clone();
        edit(&mut next);
        if next != live.preferences {
            self.store.save(&next)?;
            live.preferences = next;
        }
        Self::publish(app, &mut live);
        Ok(())
    }

    /// Sends the UI a new snapshot, but only if something it shows changed.
    fn publish(app: &AppHandle, live: &mut Live) {
        let pins = live.pins().clone();
        let snapshot = build_snapshot(&pins, &live.windows, &mut live.seen);
        if snapshot != live.snapshot {
            events::snapshot(app, &snapshot);
            live.snapshot = snapshot;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Visibility;

    #[test]
    fn leaving_fullscreen_does_not_reveal_a_dismissed_dock() {
        let mut visibility = Visibility::default();
        assert!(!visibility.is_visible());
        visibility.ready = true;
        assert!(visibility.is_visible());
        visibility.fullscreen = true;
        assert!(!visibility.is_visible());
        visibility.dismissed = true;
        visibility.fullscreen = false;
        assert!(!visibility.is_visible());
    }
}
