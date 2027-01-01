//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Small things worth a glance in the Dynamic Island: Caps Lock, brightness,
//! Bluetooth devices and Wi-Fi networks. Each is followed only while its switch
//! is on and the dock can be seen, so nothing here runs while a game hides it. The
//! watcher leaves the keyboard alone during a game on any other display as well.

use std::{
    collections::HashMap,
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Mutex, MutexGuard, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::{
    dock::DockState,
    events,
    platform::{
        bluetooth::{self, Change},
        watcher::Watcher,
        wifi,
    },
    settings::IslandPreferences,
};

/// Windows reports several changes while it moves from one network to another.
const SETTLE: Duration = Duration::from_millis(1500);
/// A device that speaks both kinds of Bluetooth connects twice.
const TWICE: Duration = Duration::from_secs(8);
/// For a network whose name Windows keeps to itself.
const UNNAMED: &str = "Wi-Fi";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum News {
    CapsLock {
        on: bool,
    },
    Brightness {
        level: u8,
    },
    Bluetooth {
        name: String,
        connected: bool,
        battery: Option<u8>,
    },
    Wifi {
        name: String,
        connected: bool,
    },
}

/// What to follow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Wanted {
    caps_lock: bool,
    brightness: bool,
    bluetooth: bool,
    wifi: bool,
}

impl Wanted {
    fn new(island: &IslandPreferences, seen: bool) -> Self {
        let on = island.enabled && seen;
        Self {
            caps_lock: on && island.caps_lock,
            brightness: on && island.brightness,
            bluetooth: on && (island.bluetooth || island.bluetooth_gone),
            wifi: on && island.wifi,
        }
    }
}

enum Message {
    Follow(Wanted),
    Bluetooth(Change),
    NetworkChanged,
}

#[derive(Default)]
pub struct Follower(Mutex<Live>);

#[derive(Default)]
struct Live {
    wanted: Wanted,
    /// Of the thread for Bluetooth and Wi-Fi, which starts when it is needed.
    worker: Option<Sender<Message>>,
}

impl Follower {
    fn live(&self) -> MutexGuard<'_, Live> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Follows the preferences and whether the dock can be seen.
pub fn refresh(app: &AppHandle) {
    let follower = app.state::<Follower>();
    let mut live = follower.live();
    // Asked while holding the lock, so that an older answer cannot come last.
    let state = app.state::<DockState>();
    let seen = state.is_visible() && !state.is_fullscreen();
    let wanted = Wanted::new(&state.preferences().island, seen);
    if wanted == live.wanted {
        return;
    }
    live.wanted = wanted;
    app.state::<Watcher>()
        .follow(wanted.caps_lock, wanted.brightness);
    if live.worker.is_none() && (wanted.bluetooth || wanted.wifi) {
        live.worker = start(app)
            .inspect_err(|error| log::error!("Could not follow Bluetooth and Wi-Fi: {error}"))
            .ok();
    }
    if let Some(worker) = &live.worker {
        let _ = worker.send(Message::Follow(wanted));
    }
}

/// Called from wherever Windows reports it.
pub fn network_changed(app: &AppHandle) {
    let follower = app.state::<Follower>();
    let live = follower.live();
    if let Some(worker) = live.worker.as_ref().filter(|_| live.wanted.wifi) {
        let _ = worker.send(Message::NetworkChanged);
    }
}

fn start(app: &AppHandle) -> std::io::Result<Sender<Message>> {
    let (sender, receiver) = mpsc::channel();
    let (app, own) = (app.clone(), sender.clone());
    thread::Builder::new()
        .name("news".into())
        .spawn(move || run(&receiver, &own, |news| events::news(&app, &news)))?;
    Ok(sender)
}

/// Sleeps until something happens.
fn run(receiver: &Receiver<Message>, own: &Sender<Message>, tell: impl Fn(News)) {
    let mut watch = None;
    let mut network = Network::default();
    let mut devices = Devices::default();
    let mut look_at: Option<Instant> = None;
    loop {
        let message = match look_at {
            Some(at) => receiver.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => receiver.recv().map_err(RecvTimeoutError::from),
        };
        match message {
            Ok(Message::Follow(wanted)) => {
                if wanted.bluetooth && watch.is_none() {
                    let own = own.clone();
                    watch = bluetooth::watch(move |change| {
                        let _ = own.send(Message::Bluetooth(change));
                    })
                    .inspect_err(|error| log::warn!("Could not watch Bluetooth: {error}"))
                    .ok();
                } else if !wanted.bluetooth {
                    watch = None;
                }
                // What changed unseen is not news any more.
                network = Network::default();
                look_at = None;
                if wanted.wifi {
                    network.step(reading());
                }
            }
            Ok(Message::Bluetooth(change)) => {
                // One may still be on its way after the watch ended.
                if watch.is_some() && devices.is_new(&change, Instant::now()) {
                    tell(News::Bluetooth {
                        name: change.name,
                        connected: change.connected,
                        battery: change.battery,
                    });
                }
            }
            Ok(Message::NetworkChanged) => look_at = Some(Instant::now() + SETTLE),
            Err(RecvTimeoutError::Timeout) => {
                look_at = None;
                if let Some((name, connected)) = network.step(reading()) {
                    tell(News::Wifi { name, connected });
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// `None` when Windows cannot tell.
fn reading() -> Option<Option<String>> {
    let name = wifi::joined().ok()?;
    Some(name.map(|name| {
        if name.is_empty() {
            UNNAMED.into()
        } else {
            name
        }
    }))
}

/// Which network the computer was on when it was last asked.
#[derive(Default)]
struct Network(Option<Option<String>>);

impl Network {
    /// The network that was joined or left. The first reading is only noted.
    fn step(&mut self, now: Option<Option<String>>) -> Option<(String, bool)> {
        let now = now?;
        let before = self.0.replace(now.clone())?;
        match (before, now) {
            (before, Some(now)) if before.as_ref() != Some(&now) => Some((now, true)),
            (Some(before), None) => Some((before, false)),
            _ => None,
        }
    }
}

/// When each device last came or went.
#[derive(Default)]
struct Devices(HashMap<String, (bool, Instant)>);

impl Devices {
    fn is_new(&mut self, change: &Change, now: Instant) -> bool {
        let latest = (change.connected, now);
        let before = self.0.insert(change.name.clone(), latest);
        before.is_none_or(|(connected, at)| {
            connected != change.connected || now.saturating_duration_since(at) > TWICE
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_followed_while_the_dock_cannot_be_seen() {
        let island = IslandPreferences {
            caps_lock: true,
            wifi: true,
            ..Default::default()
        };
        let all = Wanted {
            caps_lock: true,
            brightness: true,
            bluetooth: true,
            wifi: true,
        };
        assert_eq!(Wanted::new(&island, true), all);
        assert_eq!(Wanted::new(&island, false), Wanted::default());
        let off = IslandPreferences {
            enabled: false,
            ..island
        };
        assert_eq!(Wanted::new(&off, true), Wanted::default());
    }

    #[test]
    fn disconnects_alone_are_enough_to_follow_bluetooth() {
        let gone = IslandPreferences {
            bluetooth: false,
            bluetooth_gone: true,
            ..Default::default()
        };
        assert!(Wanted::new(&gone, true).bluetooth);
    }

    #[test]
    fn joining_leaving_and_switching_networks_is_news() {
        let on = |name: &str| Some(Some(name.to_owned()));
        let mut network = Network::default();
        assert_eq!(network.step(on("Home")), None);
        assert_eq!(network.step(on("Home")), None);
        assert_eq!(network.step(None), None);
        assert_eq!(network.step(on("Cafe")), Some(("Cafe".into(), true)));
        assert_eq!(network.step(Some(None)), Some(("Cafe".into(), false)));
        assert_eq!(network.step(Some(None)), None);
        assert_eq!(network.step(on("Home")), Some(("Home".into(), true)));
    }

    #[test]
    fn a_device_that_connects_twice_is_announced_once() {
        let change = |connected| Change {
            name: "Buds".into(),
            connected,
            battery: None,
        };
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut devices = Devices::default();
        assert!(devices.is_new(&change(true), at(0)));
        assert!(!devices.is_new(&change(true), at(2)));
        assert!(devices.is_new(&change(false), at(3)));
        assert!(devices.is_new(&change(true), at(4)));
        assert!(devices.is_new(&change(true), at(60)));
    }

    #[test]
    fn news_reads_like_the_ui_expects() {
        let news = News::Bluetooth {
            name: "Buds".into(),
            connected: true,
            battery: Some(80),
        };
        assert_eq!(
            serde_json::to_value(news).unwrap(),
            serde_json::json!({ "kind": "bluetooth", "name": "Buds", "connected": true, "battery": 80 })
        );
        assert_eq!(
            serde_json::to_value(News::CapsLock { on: true }).unwrap(),
            serde_json::json!({ "kind": "capsLock", "on": true })
        );
    }
}
