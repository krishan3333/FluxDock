//! Follows whatever Windows considers the current media session.
//!
//! One thread talks to the player. Players can be slow or hang, so every wait
//! has a limit and nothing else in the dock depends on this thread.

use std::{
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use windows::{
    core::{RuntimeType, HSTRING},
    Foundation::TypedEventHandler,
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as SessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::{Buffer, DataReader, InputStreamOptions},
    Win32::Foundation::{ERROR_TIMEOUT, E_BOUNDS},
};
use windows_future::IAsyncOperation;

use super::com::ComGuard;
use crate::{
    island::{Artwork, Media, MediaAction, Playback, Timeline, Track},
    utils::Result,
};

pub(super) const PATIENCE: Duration = Duration::from_secs(3);
/// A new track causes a burst of events; this merges them.
const SETTLE: Duration = Duration::from_millis(50);
const MAX_ARTWORK_BYTES: u32 = 8 * 1024 * 1024;

/// Seconds between 1601, where Windows starts counting, and 1970.
const WINDOWS_TO_UNIX_EPOCH: u64 = 11_644_473_600;

#[derive(Clone, Copy)]
enum Message {
    SessionChanged,
    TrackChanged,
    PlaybackChanged,
    Act(MediaAction),
}

pub struct MediaSessions(Sender<Message>);

impl MediaSessions {
    pub fn refresh(&self) {
        let _ = self.0.send(Message::SessionChanged);
    }

    pub fn act(&self, action: MediaAction) {
        let _ = self.0.send(Message::Act(action));
    }
}

pub fn spawn(handler: impl Fn(Option<Media>) + Send + 'static) -> Result<MediaSessions> {
    let (sender, receiver) = mpsc::channel();
    let callbacks = sender.clone();
    thread::Builder::new().name("media".into()).spawn(move || {
        let _com = ComGuard::multithreaded();
        if let Err(error) = run(&receiver, callbacks, handler) {
            log::error!("Media control is unavailable: {error}");
        }
    })?;
    Ok(MediaSessions(sender))
}

/// Waits for a player to answer, but not forever. The result is collected on
/// this thread because most WinRT objects may not be passed between threads.
fn wait_until(
    register: impl FnOnce(Box<dyn FnOnce() + Send>) -> windows::core::Result<()>,
) -> windows::core::Result<()> {
    let (sender, receiver) = mpsc::channel();
    register(Box::new(move || {
        let _ = sender.send(());
    }))?;
    receiver
        .recv_timeout(PATIENCE)
        .map_err(|_| ERROR_TIMEOUT.into())
}

pub(super) fn wait<T: RuntimeType + 'static>(
    operation: IAsyncOperation<T>,
) -> windows::core::Result<T> {
    wait_until(|done| operation.when(move |_| done()))?;
    operation.GetResults()
}

#[derive(Default)]
struct Pending {
    session: bool,
    track: bool,
    /// When to stop collecting events and look.
    due: Option<Instant>,
}

fn run(
    receiver: &Receiver<Message>,
    sender: Sender<Message>,
    handler: impl Fn(Option<Media>),
) -> windows::core::Result<()> {
    let manager = wait(SessionManager::RequestAsync()?)?;
    let changes = sender.clone();
    manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
        let _ = changes.send(Message::SessionChanged);
        Ok(())
    }))?;

    let mut player: Option<Player> = None;
    let mut pending = Pending::default();
    loop {
        let message = match pending.due {
            Some(due) => receiver.recv_timeout(due.saturating_duration_since(Instant::now())),
            None => receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match message {
            Ok(Message::Act(action)) => {
                if let Some(Err(error)) = player.as_ref().map(|player| player.act(action)) {
                    log::warn!("The player did not respond: {error}");
                }
            }
            Ok(change) => {
                pending.session |= matches!(change, Message::SessionChanged);
                pending.track |= matches!(change, Message::TrackChanged);
                pending.due.get_or_insert_with(|| Instant::now() + SETTLE);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        if pending.due.is_some_and(|due| due <= Instant::now()) {
            let Pending { session, track, .. } = std::mem::take(&mut pending);
            if session {
                let current = manager.GetCurrentSession().ok();
                // Artwork numbers must not repeat when the player changes.
                let revision = player.take().map_or(0, |player| player.revision);
                player = current.and_then(|session| Player::follow(session, &sender, revision));
            }
            if let Some(player) = &mut player {
                if session || track {
                    player.read_track();
                }
            }
            handler(player.as_ref().map(Player::media));
        }
    }
}

struct Player {
    session: Session,
    tokens: [i64; 3],
    track: Track,
    revision: u32,
}

impl Player {
    fn follow(session: Session, sender: &Sender<Message>, revision: u32) -> Option<Self> {
        let register = || {
            let (track, playback, timeline) = (sender.clone(), sender.clone(), sender.clone());
            windows::core::Result::Ok([
                session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = track.send(Message::TrackChanged);
                    Ok(())
                }))?,
                session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = playback.send(Message::PlaybackChanged);
                    Ok(())
                }))?,
                session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = timeline.send(Message::PlaybackChanged);
                    Ok(())
                }))?,
            ])
        };
        let tokens = register()
            .inspect_err(|error| log::warn!("Could not follow the player: {error}"))
            .ok()?;
        Some(Self {
            session,
            tokens,
            track: Track::default(),
            revision,
        })
    }

    fn act(&self, action: MediaAction) -> windows::core::Result<()> {
        wait(match action {
            MediaAction::Toggle => self.session.TryTogglePlayPauseAsync()?,
            MediaAction::Next => self.session.TrySkipNextAsync()?,
            MediaAction::Previous => self.session.TrySkipPreviousAsync()?,
        })
        .map(|_| ())
    }

    /// Keeps the previous track if the player does not answer.
    fn read_track(&mut self) {
        let properties = self.session.TryGetMediaPropertiesAsync().and_then(wait);
        let Ok(properties) = properties else {
            return;
        };
        let text = |value: windows::core::Result<HSTRING>| {
            value.map(|text| text.to_string()).unwrap_or_default()
        };
        // Fails when the track has no picture.
        let picture = properties.Thumbnail().and_then(|reference| {
            let stream = wait(reference.OpenReadAsync()?)?;
            let size = u32::try_from(stream.Size()?).unwrap_or(u32::MAX);
            if size == 0 || size > MAX_ARTWORK_BYTES {
                return Err(E_BOUNDS.into());
            }
            let reading =
                stream.ReadAsync(&Buffer::Create(size)?, size, InputStreamOptions::None)?;
            wait_until(|done| reading.when(move |_| done()))?;
            let buffer = reading.GetResults()?;
            let mut bytes = vec![0; buffer.Length()? as usize];
            DataReader::FromBuffer(&buffer)?.ReadBytes(&mut bytes)?;
            Ok(bytes)
        });
        let artwork = picture.ok().map(|bytes| match self.track.artwork.take() {
            Some(current) if *current.bytes == *bytes => current,
            _ => {
                self.revision = self.revision.wrapping_add(1);
                Artwork {
                    revision: self.revision,
                    bytes: Arc::from(bytes),
                }
            }
        });
        self.track = Track {
            title: text(properties.Title()),
            artist: text(properties.Artist()),
            artwork,
        };
    }

    fn media(&self) -> Media {
        Media {
            track: self.track.clone(),
            playback: self.playback().unwrap_or_default(),
        }
    }

    fn playback(&self) -> windows::core::Result<Playback> {
        let info = self.session.GetPlaybackInfo()?;
        let controls = info.Controls()?;
        let playing = info.PlaybackStatus()? == Status::Playing;
        let rate = info.PlaybackRate().and_then(|rate| rate.Value());
        Ok(Playback {
            playing,
            can_toggle: controls.IsPlayPauseToggleEnabled()?
                || controls.IsPlayEnabled()?
                || controls.IsPauseEnabled()?,
            can_next: controls.IsNextEnabled()?,
            can_previous: controls.IsPreviousEnabled()?,
            timeline: self.timeline(rate.unwrap_or(1.0)).ok().flatten(),
        })
    }

    fn timeline(&self, rate: f64) -> windows::core::Result<Option<Timeline>> {
        let line = self.session.GetTimelineProperties()?;
        let start = line.StartTime()?.Duration;
        let span = |ticks: i64| {
            Duration::from_nanos(
                u64::try_from(ticks - start)
                    .unwrap_or(0)
                    .saturating_mul(100),
            )
        };
        let duration = span(line.EndTime()?.Duration);
        if duration.is_zero() {
            return Ok(None);
        }
        let age = age_of(line.LastUpdatedTime()?.UniversalTime);
        let now = Instant::now();
        Ok(Some(Timeline {
            position: span(line.Position()?.Duration),
            duration,
            rate,
            as_of: now.checked_sub(age).unwrap_or(now),
        }))
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let [track, playback, timeline] = self.tokens;
        let _ = self.session.RemoveMediaPropertiesChanged(track);
        let _ = self.session.RemovePlaybackInfoChanged(playback);
        let _ = self.session.RemoveTimelinePropertiesChanged(timeline);
    }
}

/// How long ago a Windows timestamp was. Some players leave it unset, which
/// would otherwise look like centuries.
pub(super) fn age_of(ticks: i64) -> Duration {
    let since_1970 = Duration::from_micros(u64::try_from(ticks).unwrap_or(0) / 10)
        .checked_sub(Duration::from_secs(WINDOWS_TO_UNIX_EPOCH));
    since_1970
        .filter(|time| !time.is_zero())
        .and_then(|time| SystemTime::now().duration_since(UNIX_EPOCH + time).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_and_future_timestamps_have_no_age() {
        assert_eq!(age_of(0), Duration::ZERO);
        assert_eq!(age_of(i64::MAX), Duration::ZERO);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let minute_ago = (now + WINDOWS_TO_UNIX_EPOCH - 60) * 10_000_000;
        let age = age_of(minute_ago as i64);
        assert!((60..=61).contains(&age.as_secs()), "{age:?}");
    }
}
