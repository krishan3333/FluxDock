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
    pub can_seek: bool,
    /// `None` for players that do not let others change it.
    pub shuffle: Option<bool>,
    pub repeat: Option<Repeat>,
    /// Absent for live streams and players that do not report it.
    pub timeline: Option<Timeline>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Media {
    pub track: Track,
    pub playback: Playback,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Repeat {
    Off,
    /// The same track again.
    Track,
    /// The whole album or playlist.
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaAction {
    Toggle,
    Next,
    Previous,
    /// Milliseconds from the beginning.
    Seek(u64),
    Shuffle(bool),
    Repeat(Repeat),
}

/// One of the programs that play something, or did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// Stays the same while the program keeps its session.
    pub key: u32,
    /// What Windows calls the program: an AppUserModelID or a file name.
    pub app: String,
    pub playing: bool,
    /// The one everything here is about.
    pub current: bool,
}

/// What is known about a session when one has to be chosen.
#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    pub playing: bool,
    /// When it started to play, or appeared.
    pub since: Instant,
    /// Windows itself would choose it.
    pub preferred: bool,
}

/// Which session to follow. One the user chose stays until another starts to
/// play after that. Otherwise it is the one that plays, the latest first, and
/// while nothing plays the one Windows would choose.
pub fn choose(sessions: &[Candidate], by_hand: Option<(usize, Instant)>) -> Option<usize> {
    if let Some((index, at)) = by_hand.filter(|(index, _)| *index < sessions.len()) {
        let newer = |(other, session): (usize, &Candidate)| {
            other != index && session.playing && session.since > at
        };
        if !sessions.iter().enumerate().any(newer) {
            return Some(index);
        }
    }
    let rank = |session: &Candidate| {
        let idle_choice = !session.playing && session.preferred;
        (
            session.playing,
            idle_choice,
            session.since,
            session.preferred,
        )
    };
    let best = sessions
        .iter()
        .enumerate()
        .max_by_key(|(_, session)| rank(session));
    best.map(|(index, _)| index)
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
    can_seek: bool,
    shuffle: Option<bool>,
    repeat: Option<Repeat>,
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
            can_seek: self.playback.can_seek && timeline.is_some(),
            shuffle: self.playback.shuffle,
            repeat: self.playback.repeat,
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

    #[test]
    fn actions_read_what_the_ui_sends() {
        let read = |text| serde_json::from_str::<MediaAction>(text).ok();
        assert_eq!(read("\"toggle\""), Some(MediaAction::Toggle));
        assert_eq!(read("{\"seek\":1200}"), Some(MediaAction::Seek(1200)));
        let repeat = Some(MediaAction::Repeat(Repeat::Track));
        assert_eq!(read("{\"repeat\":\"track\"}"), repeat);
        assert_eq!(read("{\"seek\":-1}"), None);
    }

    /// Seconds at which each started, and whether it plays and is preferred.
    fn sessions(start: Instant, list: &[(u64, bool, bool)]) -> Vec<Candidate> {
        let candidate = |&(since, playing, preferred): &(u64, bool, bool)| Candidate {
            playing,
            since: start + Duration::from_secs(since),
            preferred,
        };
        list.iter().map(candidate).collect()
    }

    #[test]
    fn what_plays_is_followed_and_otherwise_what_windows_prefers() {
        let start = Instant::now();
        let choose = |list: &[_]| choose(&sessions(start, list), None);
        assert_eq!(choose(&[]), None);
        assert_eq!(choose(&[(9, false, true), (1, true, false)]), Some(1));
        assert_eq!(choose(&[(1, true, true), (9, true, false)]), Some(1));
        assert_eq!(choose(&[(1, false, true), (9, false, false)]), Some(0));
        assert_eq!(choose(&[(1, false, false), (9, false, false)]), Some(1));
        assert_eq!(choose(&[(5, true, true), (5, true, false)]), Some(0));
    }

    #[test]
    fn a_choice_by_hand_stays_until_something_else_starts() {
        let start = Instant::now();
        let at = start + Duration::from_secs(5);
        let choose = |list: &[_], index| choose(&sessions(start, list), Some((index, at)));
        assert_eq!(choose(&[(1, false, false), (2, true, true)], 0), Some(0));
        assert_eq!(choose(&[(1, false, false), (6, true, true)], 0), Some(1));
        // Its own start does not count, and neither does one that is gone.
        assert_eq!(choose(&[(6, true, false), (2, true, true)], 0), Some(0));
        assert_eq!(choose(&[(1, false, true)], 3), Some(0));
    }
}
