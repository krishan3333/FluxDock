use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicI64, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
};

use serde::Serialize;
use serde_json::{Map, Value};
use tauri::AppHandle;

use crate::{
    applications::{
        application_id, build_snapshot, remember, AppIdentity, Arrangement, DockApp, DockSnapshot,
        LauncherApp, Library, Lineup, RunningWindow,
    },
    events,
    platform::{
        apps_folder, fullscreen,
        hit_test::HitRegions,
        identity,
        theme::{self, WallpaperColor},
        watcher::Hotkey,
    },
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
    /// The user wants the dock over fullscreen applications too.
    pub over_fullscreen: bool,
}

impl Visibility {
    fn is_visible(self) -> bool {
        self.ready && !self.dismissed && (!self.fullscreen || self.over_fullscreen)
    }
}

/// A window in the switcher.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenWindow {
    handle: i64,
    title: String,
    app_id: String,
    app_name: String,
    minimized: bool,
    active: bool,
}

/// What the desktop around the dock looks like.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Surroundings {
    /// Windows uses its light theme for the taskbar.
    pub light: bool,
    /// The wallpaper's main colour, once something needed it.
    pub wallpaper: Option<String>,
    /// Whether floating text should use dark ink near the bottom edge.
    pub light_bottom: Option<bool>,
}

/// Replies and events share a session-local revision. Only reset invalidates
/// older partial edits from other windows.
#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferenceVersion {
    revision: u64,
    reset_revision: u64,
}

impl PreferenceVersion {
    pub fn accepts(self, revision: u64) -> bool {
        revision >= self.reset_revision
    }

    pub fn advance(&mut self, reset: bool) {
        self.revision += 1;
        if reset {
            self.reset_revision = self.revision;
        }
    }

    pub fn snapshot(self, preferences: DockPreferences) -> PreferenceSnapshot {
        PreferenceSnapshot {
            preferences,
            version: self,
        }
    }
}

#[derive(Clone, Serialize)]
pub struct PreferenceSnapshot {
    preferences: DockPreferences,
    #[serde(flatten)]
    version: PreferenceVersion,
}

#[derive(Default)]
struct Live {
    preferences: Preferences,
    windows: Vec<RunningWindow>,
    lineup: Lineup,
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
    library: Mutex<Library>,
    /// Held while the shell is being asked, so that happens once at a time.
    scan: Mutex<()>,
    /// The launcher has the keyboard.
    pub focused: AtomicBool,
    /// The window to return the keyboard to, or zero.
    pub return_to: AtomicI64,
    /// The launcher's global shortcut works.
    pub shortcut_ready: AtomicBool,
    /// So does the one of the clipboard history, while that is on.
    pub clipboard_shortcut_ready: AtomicBool,
    /// And these, while they are set.
    pub hub_shortcut_ready: AtomicBool,
    pub switcher_shortcut_ready: AtomicBool,
    pub preview_shortcut_ready: AtomicBool,
    pub regions: Arc<HitRegions>,
    pub native_backdrop: AtomicBool,
    /// Held while preferences change, so that changes follow one another.
    pub changing: Mutex<PreferenceVersion>,
    surroundings: Mutex<Surroundings>,
    wallpaper: Mutex<WallpaperColor>,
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
        let over_fullscreen = !preferences.dock.hide_in_fullscreen;
        Self {
            store,
            live: Mutex::new(Live {
                preferences,
                ..Default::default()
            }),
            visibility: Mutex::new(Visibility {
                over_fullscreen,
                ..Default::default()
            }),
            library: Mutex::default(),
            scan: Mutex::default(),
            focused: AtomicBool::new(false),
            return_to: AtomicI64::new(0),
            shortcut_ready: AtomicBool::new(true),
            clipboard_shortcut_ready: AtomicBool::new(true),
            hub_shortcut_ready: AtomicBool::new(true),
            switcher_shortcut_ready: AtomicBool::new(true),
            preview_shortcut_ready: AtomicBool::new(true),
            regions: Arc::default(),
            native_backdrop: AtomicBool::new(false),
            changing: Mutex::default(),
            surroundings: Mutex::default(),
            wallpaper: Mutex::default(),
        }
    }

    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the keys of this one could be had.
    pub fn is_ready(&self, hotkey: Hotkey) -> &AtomicBool {
        match hotkey {
            Hotkey::Launcher => &self.shortcut_ready,
            Hotkey::Clipboard => &self.clipboard_shortcut_ready,
            Hotkey::Hub => &self.hub_shortcut_ready,
            Hotkey::Switcher => &self.switcher_shortcut_ready,
            Hotkey::Preview => &self.preview_shortcut_ready,
        }
    }

    /// The shortcuts among these fields that could not be had before.
    pub fn to_try_again(&self, change: &Map<String, Value>) -> Vec<Hotkey> {
        [
            ("launcherShortcut", Hotkey::Launcher),
            ("clipboardShortcut", Hotkey::Clipboard),
            ("hubShortcut", Hotkey::Hub),
            ("switcherShortcut", Hotkey::Switcher),
            ("previewShortcut", Hotkey::Preview),
        ]
        .into_iter()
        .filter(|(name, hotkey)| {
            change.contains_key(*name) && !self.is_ready(*hotkey).load(Ordering::Relaxed)
        })
        .map(|(_, hotkey)| hotkey)
        .collect()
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
        self.live().preferences.dock.clone()
    }

    pub fn has_native_backdrop(&self) -> bool {
        self.native_backdrop.load(Ordering::Relaxed)
    }

    pub fn app(&self, id: &str) -> Result<DockApp> {
        let live = self.live();
        let app = live.snapshot.apps.iter().find(|app| app.id == id);
        app.cloned().ok_or(Error::UnknownApp)
    }

    /// A fullscreen application is in front, perhaps with the dock above it.
    pub fn is_fullscreen(&self) -> bool {
        self.visibility
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .fullscreen
    }

    /// Nothing may press keys for the user now: a game, on whichever display, may
    /// take that for cheating.
    pub fn may_be_in_a_game(&self) -> bool {
        self.is_fullscreen() || fullscreen::is_in_use(self.return_to.load(Ordering::Relaxed))
    }

    pub fn is_visible(&self) -> bool {
        self.visibility
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_visible()
    }

    fn library(&self) -> MutexGuard<'_, Library> {
        self.library.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn installed(&self) -> (Vec<LauncherApp>, Vec<String>) {
        let recent = self.live().preferences.recent.clone();
        (self.library().view(), recent)
    }

    /// Asks the shell what is installed, unless that was done a moment ago.
    pub fn refresh_library(&self, app: &AppHandle) -> Result<()> {
        let _scan = self.scan.lock().unwrap_or_else(PoisonError::into_inner);
        if !self.library().needs_scan() {
            return Ok(());
        }
        let apps = apps_folder::installed()?;
        let mut library = self.library();
        if library.replace(apps) {
            events::installed(app, &library.view());
        }
        Ok(())
    }

    /// Looks at the desktop again. The wallpaper takes a moment to read, so
    /// that only happens for accents, floating contrast or `wanted`. Returns the
    /// answer and whether it is news. Not for the main thread.
    pub fn look_around(&self, wanted: bool) -> (Surroundings, bool) {
        let preferences = self.preferences();
        let mut wallpaper = self
            .wallpaper
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if wanted || preferences.needs_wallpaper() {
            wallpaper.refresh(preferences.display.as_deref());
        }
        let now = Surroundings {
            light: theme::is_light(),
            wallpaper: wallpaper.color(),
            light_bottom: wallpaper.light_bottom,
        };
        let mut known = self
            .surroundings
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let changed = *known != now;
        *known = now.clone();
        (now, changed)
    }

    /// Looks an application up among pins, open windows and installed ones.
    pub fn identity(&self, id: &str) -> Result<AppIdentity> {
        let id = application_id(id);
        let mut live = self.live();
        if let Some(pin) = live.pins().iter().find(|pin| pin.id == id) {
            return Ok(pin.clone());
        }
        let excluded = &live.preferences.excluded;
        if let Some(app) = excluded.iter().find(|app| app.id == id) {
            return Ok(app.clone());
        }
        let window = live.windows.iter().find(|window| window.app.id == id);
        window
            .map(|window| window.app.clone())
            .or_else(|| self.library().find(id).cloned())
            .ok_or(Error::UnknownApp)
    }

    /// A window of this application, in the dock or not.
    pub fn window_of(&self, id: &str) -> Option<i64> {
        let live = self.live();
        let window = live.windows.iter().find(|window| window.app.id == id);
        window.map(|window| window.window.handle)
    }

    /// The active one, then topmost first, with the minimised ones at the end.
    pub fn open_windows(&self) -> Vec<OpenWindow> {
        let live = self.live();
        let mut windows: Vec<_> = live
            .windows
            .iter()
            .map(|RunningWindow { app, window }| OpenWindow {
                handle: window.handle,
                title: window.title.clone(),
                app_id: app.id.clone(),
                app_name: app.name.clone(),
                minimized: window.minimized,
                active: window.active,
            })
            .collect();
        windows.sort_by_key(|window| (!window.active, window.minimized));
        windows
    }

    /// The open application whose program file has this name, in lower case.
    pub fn app_with_file(&self, name: &str) -> Option<AppIdentity> {
        let live = self.live();
        let ends = |id: &str| id.rsplit('\\').next() == Some(name) && id.starts_with("exe:");
        let window = live.windows.iter().find(|window| ends(&window.app.id));
        window.map(|window| window.app.clone())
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
        self.change(app, |preferences, lineup| {
            let pins = preferences.pinned.get_or_insert_default();
            pins.retain(|pin| pin.id != identity.id);
            if pinned {
                preferences.excluded.retain(|app| app.id != identity.id);
                pins.push(identity);
                lineup.sort_pins(pins);
            }
        })
    }

    /// Takes an application out of the dock altogether, or lets it back in.
    pub fn set_excluded(&self, app: &AppHandle, id: &str, excluded: bool) -> Result<()> {
        let identity = self.identity(id)?;
        self.change(app, |preferences, _| {
            preferences.excluded.retain(|app| app.id != identity.id);
            if excluded {
                let pins = preferences.pinned.get_or_insert_default();
                pins.retain(|pin| pin.id != identity.id);
                preferences.excluded.push(identity);
            }
        })
    }

    /// Moves icons. Only the order of the pins outlives the applications.
    pub fn reorder_apps(&self, app: &AppHandle, ids: &[String]) -> Result<()> {
        self.change(app, |preferences, lineup| {
            lineup.reorder(ids);
            lineup.sort_pins(preferences.pinned.get_or_insert_default());
        })
    }

    /// Records that an application was started from here.
    pub fn launched(&self, app: &AppHandle, id: &str) -> Result<()> {
        self.change(app, |preferences, _| {
            remember(&mut preferences.recent, application_id(id));
        })
    }

    pub fn set_preferences(&self, app: &AppHandle, dock: DockPreferences) -> Result<()> {
        self.change(app, |preferences, _| preferences.dock = dock)
    }

    /// Applies a change only once it is safely on disk.
    fn change(
        &self,
        app: &AppHandle,
        edit: impl FnOnce(&mut Preferences, &mut Lineup),
    ) -> Result<()> {
        let mut live = self.live();
        let mut next = live.preferences.clone();
        let mut lineup = live.lineup.clone();
        edit(&mut next, &mut lineup);
        if next != live.preferences {
            self.store.save(&next)?;
            live.preferences = next;
        }
        live.lineup = lineup;
        Self::publish(app, &mut live);
        Ok(())
    }

    /// Sends the UI a new snapshot, but only if something it shows changed.
    fn publish(app: &AppHandle, live: &mut Live) {
        let pins = live.pins().clone();
        let preferences = &live.preferences;
        let arrangement = Arrangement {
            excluded: &preferences.excluded,
            running: preferences.dock.running_apps,
            grouped: preferences.dock.group_windows,
        };
        let snapshot = build_snapshot(&pins, &live.windows, arrangement, &mut live.lineup);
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
    fn reset_invalidates_older_edits_even_after_later_changes() {
        let mut version = super::PreferenceVersion::default();
        version.advance(false);
        assert!(version.accepts(0));
        version.advance(true);
        version.advance(false);
        assert!(!version.accepts(0));
        assert!(!version.accepts(1));
        assert!(version.accepts(2));
    }

    #[test]
    fn leaving_fullscreen_does_not_reveal_a_dismissed_dock() {
        let mut visibility = Visibility::default();
        assert!(!visibility.is_visible());
        visibility.ready = true;
        assert!(visibility.is_visible());
        visibility.fullscreen = true;
        assert!(!visibility.is_visible());
        visibility.over_fullscreen = true;
        assert!(visibility.is_visible());
        visibility.dismissed = true;
        visibility.fullscreen = false;
        assert!(!visibility.is_visible());
    }
}
