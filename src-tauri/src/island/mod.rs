//! The Dynamic Island's native state: volume, media, battery and timer.
//!
//! Which of them the island shows is decided by the UI (`src/utils/island.ts`).

mod battery;
mod media;
mod timer;

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use serde::Serialize;
use tauri::{AppHandle, Manager};

pub use battery::Battery;
pub use media::{Artwork, Media, MediaAction, MediaView, Playback, Timeline, Track};
pub use timer::{TimerAction, TimerView};

use crate::{
    events,
    platform::{
        audio::{self, Audio, AudioEvent},
        media::{self as sessions, MediaSessions},
    },
    utils::Result,
};
use timer::TimerService;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Volume {
    /// Percent, as Windows shows it.
    pub level: u8,
    pub muted: bool,
}

#[derive(Default)]
struct Live {
    /// `None` when there is no such device.
    volume: Option<Volume>,
    microphone_muted: Option<bool>,
    media: Option<Media>,
    battery: Option<Battery>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IslandView {
    volume: Option<Volume>,
    microphone_muted: Option<bool>,
    media: Option<MediaView>,
    timer: TimerView,
}

pub struct Island {
    live: Mutex<Live>,
    pub timer: TimerService,
    pub audio: Audio,
    pub media: MediaSessions,
}

/// Starts the listeners. They report in the background, so a slow audio driver
/// or player cannot delay the dock.
pub fn start(app: &AppHandle) -> Result<()> {
    let (on_finish, on_audio, on_media) = (app.clone(), app.clone(), app.clone());
    let island = Island {
        live: Mutex::default(),
        timer: TimerService::spawn(move |view| {
            events::timer(&on_finish, view);
            audio::chime();
        })?,
        audio: audio::spawn(move |event| with(&on_audio, |island| island.audio(&on_audio, event)))?,
        media: sessions::spawn(move |media| {
            with(&on_media, |island| island.media(&on_media, media))
        })?,
    };
    app.manage(island);
    let island = app.state::<Island>();
    island.audio.refresh();
    island.media.refresh();
    Ok(())
}

pub fn with(app: &AppHandle, action: impl FnOnce(&Island)) {
    if let Some(island) = app.try_state::<Island>() {
        action(&island);
    }
}

impl Island {
    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn view(&self) -> IslandView {
        let live = self.live();
        IslandView {
            volume: live.volume,
            microphone_muted: live.microphone_muted,
            media: live.media.as_ref().map(|media| media.view(Instant::now())),
            timer: self.timer.view(),
        }
    }

    pub fn artwork(&self) -> Option<Arc<[u8]>> {
        let live = self.live();
        let artwork = live.media.as_ref()?.track.artwork.as_ref()?;
        Some(artwork.bytes.clone())
    }

    fn audio(&self, app: &AppHandle, event: AudioEvent) {
        let mut live = self.live();
        match event {
            AudioEvent::Volume(volume) if volume != live.volume => {
                live.volume = volume;
                events::volume(app, volume);
            }
            AudioEvent::MicrophoneMuted(muted) if muted != live.microphone_muted => {
                live.microphone_muted = muted;
                events::microphone(app, muted);
            }
            AudioEvent::Level(level) => events::level(app, level),
            _ => {}
        }
    }

    fn media(&self, app: &AppHandle, media: Option<Media>) {
        let now = Instant::now();
        let mut live = self.live();
        let changed = match (&media, &live.media) {
            (Some(new), Some(old)) => new.differs(old, now),
            (new, old) => new.is_some() != old.is_some(),
        };
        if changed {
            events::media(app, media.as_ref().map(|media| media.view(now)));
            live.media = media;
        }
    }

    pub fn set_battery(&self, app: &AppHandle, battery: Battery) {
        let previous = self.live().battery.replace(battery);
        if battery.is_news(previous) {
            events::battery(app, battery);
        }
    }
}
