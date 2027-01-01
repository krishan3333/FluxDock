//! The hub's Controls page: Windows' own switches, the screens, Bluetooth
//! devices and what makes Windows easier to use. Nothing here runs by itself;
//! the page asks while it is open.

use std::{
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::{
    dock::DockState,
    platform::{
        accessibility, airplane, bluetooth, brightness, dark_mode, ddc, energy, night_light,
        projecting, quiet, sharing, wifi,
    },
    system::RadioName,
    utils::{Error, Result},
};

/// How long Windows may take to do as it was told.
const PATIENCE: Duration = Duration::from_secs(3);
/// Headphones have to answer first.
const BLUETOOTH_PATIENCE: Duration = Duration::from_secs(10);
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// The id of the screen that is part of the computer.
const BUILT_IN: &str = "built-in";
/// Where it is written down which screens do not answer.
const SCREENS_FILE: &str = "screens.txt";

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Switch {
    Wifi,
    Bluetooth,
    Airplane,
    NightLight,
    DoNotDisturb,
    DarkMode,
    EnergySaver,
    Hotspot,
    NearbySharing,
}

/// Dark mode can also be chosen for one of these alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Part {
    Apps,
    Taskbar,
}

/// Whether each is on; `null` for what this computer does not have.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Switches {
    wifi: Option<bool>,
    bluetooth: Option<bool>,
    airplane: Option<bool>,
    night_light: Option<bool>,
    do_not_disturb: Option<bool>,
    dark_mode: Option<bool>,
    only_dark: Option<Part>,
    energy_saver: Option<bool>,
    hotspot: Option<bool>,
    nearby_sharing: Option<bool>,
}

/// A screen whose brightness can be changed.
#[derive(Debug, PartialEq, Serialize)]
pub struct Screen {
    id: String,
    name: String,
    /// Percent.
    level: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BluetoothDevice {
    pub address: String,
    pub name: String,
    pub connected: bool,
    /// Headphones or a speaker, which can be connected from here.
    pub audio: bool,
    /// Percent, from those that tell.
    pub battery: Option<u8>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Aid {
    Magnifier,
    Narrator,
    LiveCaptions,
    VoiceAccess,
    ColorFilters,
    MonoAudio,
    StickyKeys,
}

/// Whether each is on; `null` for what this version of Windows does not have.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Aids {
    pub magnifier: Option<bool>,
    pub narrator: Option<bool>,
    pub live_captions: Option<bool>,
    pub voice_access: Option<bool>,
    pub color_filters: Option<bool>,
    pub mono_audio: Option<bool>,
    pub sticky_keys: Option<bool>,
}

impl Aids {
    fn get(self, aid: Aid) -> Option<bool> {
        match aid {
            Aid::Magnifier => self.magnifier,
            Aid::Narrator => self.narrator,
            Aid::LiveCaptions => self.live_captions,
            Aid::VoiceAccess => self.voice_access,
            Aid::ColorFilters => self.color_filters,
            Aid::MonoAudio => self.mono_audio,
            Aid::StickyKeys => self.sticky_keys,
        }
    }
}

/// How several screens are used together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Projection {
    First,
    Duplicate,
    Extend,
    Second,
}

impl Projection {
    pub const ALL: [Self; 4] = [Self::First, Self::Duplicate, Self::Extend, Self::Second];
}

#[derive(Debug, Serialize)]
pub struct Projecting {
    current: Option<Projection>,
    /// How many are connected.
    screens: usize,
}

/// On when everything is dark, and otherwise which part is.
fn darkness(mode: dark_mode::DarkMode) -> (bool, Option<Part>) {
    match (mode.apps, mode.taskbar) {
        (true, false) => (false, Some(Part::Apps)),
        (false, true) => (false, Some(Part::Taskbar)),
        (both, _) => (both, None),
    }
}

fn is_on(switch: Switch) -> Option<bool> {
    let radios = || wifi::radios().unwrap_or_default();
    match switch {
        Switch::Wifi => radios().wifi,
        Switch::Bluetooth => radios().bluetooth,
        Switch::Airplane => airplane::is_on(),
        Switch::NightLight => night_light::is_enabled(),
        Switch::DoNotDisturb => quiet::is_on(),
        Switch::DarkMode => Some(darkness(dark_mode::current()).0),
        Switch::EnergySaver => energy::is_on(),
        Switch::Hotspot => sharing::hotspot_is_on(),
        Switch::NearbySharing => Some(sharing::nearby_is_on()),
    }
}

/// Windows says yes first and acts a moment later. Asked too early, it still
/// tells the old state, and the switch would jump back.
fn until(patience: Duration, done: impl Fn() -> bool) -> bool {
    let end = Instant::now() + patience;
    while !done() {
        if Instant::now() >= end {
            return false;
        }
        thread::sleep(LOOK_EVERY);
    }
    true
}

#[tauri::command(async)]
pub fn switches() -> Switches {
    let radios = wifi::radios()
        .inspect_err(|error| log::debug!("No radios: {error}"))
        .unwrap_or_default();
    let (dark_mode, only_dark) = darkness(dark_mode::current());
    Switches {
        wifi: radios.wifi,
        bluetooth: radios.bluetooth,
        // It would only silence what is not there.
        airplane: (radios.wifi.or(radios.bluetooth)).and_then(|_| airplane::is_on()),
        night_light: night_light::is_enabled(),
        do_not_disturb: quiet::is_on(),
        dark_mode: Some(dark_mode),
        only_dark,
        energy_saver: energy::is_on(),
        hotspot: sharing::hotspot_is_on(),
        nearby_sharing: Some(sharing::nearby_is_on()),
    }
}

/// Answers once it happened.
#[tauri::command(async)]
pub fn set_switch(name: Switch, on: bool) -> Result<()> {
    match name {
        Switch::Wifi => wifi::switch_radio(RadioName::Wifi, on),
        Switch::Bluetooth => wifi::switch_radio(RadioName::Bluetooth, on),
        Switch::Airplane => airplane::set(on),
        Switch::NightLight => night_light::set(on),
        Switch::DoNotDisturb => quiet::set(on),
        Switch::DarkMode => dark_mode::set(on),
        Switch::EnergySaver => energy::set(on),
        Switch::Hotspot => sharing::set_hotspot(on),
        Switch::NearbySharing => sharing::set_nearby(on),
    }?;
    let patience = match name {
        Switch::Hotspot => PATIENCE * 4,
        _ => PATIENCE,
    };
    until(patience, || is_on(name) == Some(on))
        .then_some(())
        .ok_or(Error::Refused)
}

/// Two of the same model would otherwise look the same.
fn tell_apart(screens: &mut [Screen]) {
    let names: Vec<_> = screens.iter().map(|screen| screen.name.clone()).collect();
    for (index, name) in names.iter().enumerate() {
        if names.iter().filter(|&other| other == name).count() > 1 {
            let number = names[..=index]
                .iter()
                .filter(|&other| other == name)
                .count();
            screens[index].name = format!("{name} ({number})");
        }
    }
}

/// Asking screens on a cable takes a moment.
#[tauri::command(async)]
pub fn screens(app: AppHandle) -> Result<Vec<Screen>> {
    let built_in = brightness::level().map(|level| Screen {
        id: BUILT_IN.into(),
        name: "Built-in screen".into(),
        level,
    });
    let others = ddc::screens(&app.path().app_config_dir()?.join(SCREENS_FILE));
    let others = others.into_iter().map(|screen| Screen {
        id: screen.id,
        name: screen.name,
        level: screen.level,
    });
    let mut screens: Vec<_> = built_in.into_iter().chain(others).collect();
    tell_apart(&mut screens);
    Ok(screens)
}

#[tauri::command(async)]
pub fn set_screen(id: String, level: u8) -> Result<()> {
    if id == BUILT_IN {
        brightness::set_level(level)
    } else {
        ddc::set(&id, level)
    }
}

#[tauri::command(async)]
pub fn leave_wifi() -> Result<()> {
    wifi::disconnect()
}

#[tauri::command(async)]
pub fn bluetooth_devices() -> Vec<BluetoothDevice> {
    bluetooth::devices()
}

/// Answers once the device did.
#[tauri::command(async)]
pub fn connect_bluetooth(address: String, on: bool) -> Result<()> {
    bluetooth::connect(&address, on)?;
    until(BLUETOOTH_PATIENCE, || {
        bluetooth::is_connected(&address) == on
    })
    .then_some(())
    .ok_or(Error::Control(if on {
        "It did not answer. Is it switched on and nearby?"
    } else {
        "It is still connected"
    }))
}

#[tauri::command(async)]
pub fn aids() -> Aids {
    accessibility::current()
}

#[tauri::command(async)]
pub fn set_aid(state: State<DockState>, name: Aid, on: bool) -> Result<()> {
    accessibility::set(name, on, !state.may_be_in_a_game())?;
    until(PATIENCE, || accessibility::current().get(name) == Some(on))
        .then_some(())
        .ok_or(Error::Refused)
}

#[tauri::command(async)]
pub fn projecting() -> Projecting {
    Projecting {
        current: projecting::current(),
        screens: projecting::screens(),
    }
}

#[tauri::command(async)]
pub fn set_projection(projection: Projection) -> Result<()> {
    projecting::set(projection)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_mode_is_on_when_everything_is_dark() {
        let dark = |apps, taskbar| darkness(dark_mode::DarkMode { apps, taskbar });
        assert_eq!(dark(true, true), (true, None));
        assert_eq!(dark(false, false), (false, None));
        assert_eq!(dark(true, false), (false, Some(Part::Apps)));
        assert_eq!(dark(false, true), (false, Some(Part::Taskbar)));
    }

    #[test]
    fn equal_screens_are_numbered() {
        let screen = |name: &str| Screen {
            id: String::new(),
            name: name.into(),
            level: 50,
        };
        let mut screens = [screen("Dell"), screen("LG"), screen("Dell")];
        tell_apart(&mut screens);
        let names = screens.map(|screen| screen.name);
        assert_eq!(names, ["Dell (1)", "LG", "Dell (2)"]);
    }

    #[test]
    fn waits_for_windows_but_not_forever() {
        let asked = std::cell::Cell::new(0);
        let third = || asked.replace(asked.get() + 1) == 2;
        assert!(until(PATIENCE, third));
        assert!(!until(Duration::ZERO, || false));
    }

    #[test]
    #[ignore = "reads every switch of this computer"]
    fn reads_this_computer() {
        for _ in 0..2 {
            let started = Instant::now();
            let switches = switches();
            println!("{switches:?} in {:?}", started.elapsed());
            assert!(switches.dark_mode.is_some());
        }
    }
}
