//! What is playing, independent of how Windows reports it.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

/// Players repeat their position constantly. Reports this close to what the UI
/// already predicts are not worth sending.
const DRIFT: Duration = Duration::from_millis(1500);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artwork {
    /// Changes whenever the picture does.
    pub revision: u32,
    pub bytes: Arc<[u8]>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub artwork: Option<Artwork>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeline {
    pub position: Duration,
    pub duration: Duration,
    pub rate: f64,
    /// When `position` was correct.
    pub as_of: Instant,
}

impl Timeline {
    fn position_at(&self, now: Instant, playing: bool) -> Duration {
        let elapsed = if playing {
            now.saturating_duration_since(self.as_of)
                .mul_f64(self.rate.clamp(0.0, 16.0))
        } else {
            Duration::ZERO
        };
        (self.position + elapsed).min(self.duration)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Playback {
    pub playing: bool,
    pub can_toggle: bool,
    pub can_next: bool,
    pub can_previous: bool,
    /// Absent for live streams and players that do not report it.
    pub timeline: Option<Timeline>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Media {
    pub track: Track,
    pub playback: Playback,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaAction {
    Toggle,
    Next,
    Previous,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaView {
    title: String,
    artist: String,
    artwork: Option<u32>,
    playing: bool,
    can_toggle: bool,
    can_next: bool,
    can_previous: bool,
    position_ms: u64,
    duration_ms: Option<u64>,
    rate: f64,
}

impl Media {
    pub fn view(&self, now: Instant) -> MediaView {
        let Playback {
            playing, timeline, ..
        } = self.playback;
        MediaView {
            title: self.track.title.clone(),
            artist: self.track.artist.clone(),
            artwork: self.track.artwork.as_ref().map(|art| art.revision),
            playing,
            can_toggle: self.playback.can_toggle,
            can_next: self.playback.can_next,
            can_previous: self.playback.can_previous,
            position_ms: timeline
                .map_or(0, |line| line.position_at(now, playing).as_millis() as u64),
            duration_ms: timeline.map(|line| line.duration.as_millis() as u64),
            rate: timeline.map_or(1.0, |line| line.rate),
        }
    }

    /// Whether the UI would show or predict something different.
    pub fn differs(&self, other: &Media, now: Instant) -> bool {
        let without_timeline = |media: &Media| Playback {
            timeline: None,
            ..media.playback
        };
        if self.track != other.track || without_timeline(self) != without_timeline(other) {
            return true;
        }
        match (self.playback.timeline, other.playback.timeline) {
            (None, None) => false,
            (Some(a), Some(b)) => {
                let playing = self.playback.playing;
                a.duration != b.duration
                    || a.rate != b.rate
                    || a.position_at(now, playing)
                        .abs_diff(b.position_at(now, playing))
                        > DRIFT
            }
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn media(position: u64, as_of: Instant, playing: bool) -> Media {
        Media {
            playback: Playback {
                playing,
                timeline: Some(Timeline {
                    position: Duration::from_secs(position),
                    duration: Duration::from_secs(200),
                    rate: 1.0,
                    as_of,
                }),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn position_advances_only_while_playing_and_stops_at_the_end() {
        let start = Instant::now();
        let later = start + Duration::from_secs(10);
        assert_eq!(media(30, start, true).view(later).position_ms, 40_000);
        assert_eq!(media(30, start, false).view(later).position_ms, 30_000);
        assert_eq!(media(195, start, true).view(later).position_ms, 200_000);
    }

    #[test]
    fn routine_position_reports_are_ignored_but_seeks_are_not() {
        let start = Instant::now();
        let later = start + Duration::from_secs(10);
        let old = media(30, start, true);
        assert!(!media(40, later, true).differs(&old, later));
        assert!(media(90, later, true).differs(&old, later));
        assert!(media(40, later, false).differs(&old, later));
    }
}
