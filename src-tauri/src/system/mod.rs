//! What the system widgets show: load, network, battery and clock format.

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::{
    applications::AppIdentity,
    calendar, events,
    island::Battery,
    news,
    platform::{
        mixer::Mixer,
        network, notify_area, power,
        tray_apps::{Entry, Finder},
        user,
    },
    utils::{Error, Result},
    wallpapers, weather,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Widget {
    Cpu,
    Memory,
    Network,
    /// How fast data comes and goes.
    Speed,
    Volume,
    Microphone,
    Battery,
    /// What the keyboard types.
    Language,
    Clock,
    Weather,
}

impl Widget {
    /// Volume is left out because the island already shows it, the weather because
    /// it uses the internet, and the others because few people need them.
    pub const DEFAULT: [Self; 5] = [
        Self::Cpu,
        Self::Memory,
        Self::Network,
        Self::Battery,
        Self::Clock,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    /// Percent of all processors together.
    pub cpu: u8,
    pub memory: u8,
    /// Bytes.
    pub memory_used: u64,
    pub memory_total: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NetworkKind {
    Wifi,
    Ethernet,
    Cellular,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Network {
    pub kind: NetworkKind,
    pub name: String,
    /// False when connected to a network that leads nowhere.
    pub internet: bool,
    /// Bars from 0 to 5, for radios.
    pub signal: Option<u8>,
}

/// A network that could be joined.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WifiNetwork {
    pub name: String,
    pub bars: u8,
    /// It needs a password.
    pub secure: bool,
    /// Windows can join it without asking for anything.
    pub known: bool,
    pub connected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RadioName {
    Wifi,
    Bluetooth,
}

/// Whether each is on; `null` for ones the computer does not have.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Radios {
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryDetails {
    pub charging: bool,
    /// Windows is saving energy.
    pub saver: bool,
    /// `null` until Windows can tell, and while plugged in.
    pub seconds_left: Option<u32>,
}

/// A program that keeps an icon in the notification area.
#[derive(Clone, Debug, Serialize)]
pub struct TrayApp {
    id: String,
    name: String,
    /// What the program says when the mouse rests on its icon.
    tip: String,
    /// What to ask for to get its picture.
    icon: String,
    running: bool,
    /// Clicks reach the program, which then shows its own menu.
    live: bool,
}

impl From<&Entry> for TrayApp {
    fn from(entry: &Entry) -> Self {
        let live = entry.icon.as_ref();
        Self {
            id: live.map_or(&entry.app.id, |icon| &icon.id).clone(),
            name: entry.app.name.clone(),
            tip: live.map(|icon| icon.tip.clone()).unwrap_or_default(),
            icon: live
                .and_then(|icon| icon.picture.as_ref())
                .unwrap_or(&entry.app.id)
                .clone(),
            running: entry.running,
            live: live.is_some(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrayClick {
    Left,
    Double,
    Right,
}

/// Somewhere sound can go.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub current: bool,
}

/// A program that makes sound, or did a moment ago.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MixerApp {
    pub id: String,
    pub name: String,
    /// Percent of the volume of the computer.
    pub level: u8,
    pub muted: bool,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MixerView {
    pub outputs: Vec<Output>,
    pub apps: Vec<MixerApp>,
}

/// How the user likes dates, times and temperatures written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Region {
    pub locale: String,
    pub hour24: bool,
    /// Its system of measurement is the one of the United States.
    pub fahrenheit: bool,
}

#[derive(Serialize)]
pub struct SystemView {
    network: Option<Network>,
    /// `null` on computers without one.
    battery: Option<Battery>,
    region: Region,
}

#[derive(Default)]
pub struct System {
    network: Mutex<Option<Network>>,
    tray: Mutex<Tray>,
    mixer: Mutex<Mixer>,
}

#[derive(Default)]
struct Tray {
    finder: Finder,
    /// As they were last sent to the UI, which refers to them by id.
    known: Vec<AppIdentity>,
}

/// Starts listening in the background; asking about the network can be slow.
pub fn start(app: &AppHandle) {
    app.manage(System::default());
    let app = app.clone();
    thread::spawn(move || {
        let handle = app.clone();
        if let Err(error) = network::watch(move || {
            refresh_network(&handle);
            news::network_changed(&handle);
        }) {
            log::warn!("Could not watch the network: {error}");
        }
        refresh_network(&app);
    });
}

pub fn refresh_network(app: &AppHandle) {
    let system = app.state::<System>();
    // Held while asking, so that answers cannot overtake each other.
    let mut known = system
        .network
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let network = network::current();
    if *known != network {
        events::network(app, network.clone());
        let online = |network: &Option<Network>| network.as_ref().is_some_and(|it| it.internet);
        let reconnected = online(&network) && !online(&known);
        *known = network;
        if reconnected {
            weather::reconnected(app);
            calendar::reconnected(app);
            wallpapers::follow(app);
        }
    }
}

impl System {
    pub fn mixer(&self) -> MutexGuard<'_, Mixer> {
        self.mixer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn tray_apps(&self) -> Result<Vec<TrayApp>> {
        let mut tray = self.tray.lock().unwrap_or_else(PoisonError::into_inner);
        let found = tray.finder.find(notify_area::live_icons())?;
        let view = found.iter().map(TrayApp::from).collect();
        tray.known = found.into_iter().map(|entry| entry.app).collect();
        Ok(view)
    }

    pub fn end_tray_app(&self, id: &str) -> Result<()> {
        let mut tray = self.tray.lock().unwrap_or_else(PoisonError::into_inner);
        tray.finder.end(id)
    }

    pub fn tray_app(&self, id: &str) -> Result<AppIdentity> {
        let tray = self.tray.lock().unwrap_or_else(PoisonError::into_inner);
        let app = tray.known.iter().find(|app| app.id == id);
        app.cloned().ok_or(Error::UnknownApp)
    }

    pub fn view(&self) -> SystemView {
        let network = self.network.lock().unwrap_or_else(PoisonError::into_inner);
        SystemView {
            network: network.clone(),
            battery: power::battery(),
            region: user::region(),
        }
    }
}
