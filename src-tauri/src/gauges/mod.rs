//! What the widgets for the keyboard language and the network speed show, and the
//! microphone's switch.
//!
//! Windows announces neither of the first two to other programs, so a thread looks
//! while one of them is on screen, and there is none at any other time.

use std::{
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Mutex, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::{
    events,
    island::Island,
    platform::{language, traffic},
    utils::Result,
};

/// Soon enough after the user has changed the language.
const LANGUAGE_EVERY: Duration = Duration::from_millis(500);
/// There is nothing to change to, until another one is installed.
const LONELY_EVERY: Duration = Duration::from_secs(10);
const SPEED_EVERY: Duration = Duration::from_secs(1);

/// A way to type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Layout {
    pub id: i64,
    /// Such as "English (United States)".
    pub name: String,
    /// Such as "ENG".
    pub code: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Language {
    /// The one in use. Not always among the others.
    current: i64,
    layouts: Vec<Layout>,
}

/// Bytes in a second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Speed {
    down: u64,
    up: u64,
}

impl Language {
    /// Names are only looked up when the list has changed.
    fn look(&mut self) -> bool {
        let (ids, current) = (language::installed(), language::current());
        let same = self
            .layouts
            .iter()
            .map(|layout| layout.id)
            .eq(ids.iter().copied());
        if same && current == self.current {
            return false;
        }
        if !same {
            self.layouts = language::describe(&ids);
        }
        self.current = current;
        true
    }
}

impl Speed {
    /// From two readings and the time between them. A reading that went back
    /// belongs to an adapter that was taken out.
    fn between(before: (u64, u64), now: (u64, u64), time: Duration) -> Self {
        let rate = |before: u64, now: u64| {
            let bytes = now.saturating_sub(before) as f64;
            (bytes / time.as_secs_f64().max(0.001)).round() as u64
        };
        Self {
            down: rate(before.0, now.0),
            up: rate(before.1, now.1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Wanted {
    language: bool,
    speed: bool,
}

/// The thread ends when this lets go of it.
#[derive(Default)]
pub struct Gauges(Mutex<Option<Sender<Wanted>>>);

/// Says which of them are on screen.
#[tauri::command(async)]
pub fn watch_gauges(
    app: AppHandle,
    gauges: State<Gauges>,
    language: bool,
    speed: bool,
) -> Result<()> {
    let wanted = Wanted { language, speed };
    let mut running = gauges.0.lock().unwrap_or_else(PoisonError::into_inner);
    if !language && !speed {
        *running = None;
        return Ok(());
    }
    if running
        .as_ref()
        .is_some_and(|sender| sender.send(wanted).is_ok())
    {
        return Ok(());
    }
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("gauges".into())
        .spawn(move || run(&app, wanted, &receiver))?;
    *running = Some(sender);
    Ok(())
}

fn run(app: &AppHandle, mut wanted: Wanted, receiver: &Receiver<Wanted>) {
    let mut language = Language::default();
    let mut reading: Option<((u64, u64), Instant)> = None;
    let mut told = None;
    loop {
        if wanted.language && language.look() {
            events::language(app, &language);
        }
        if !wanted.speed {
            reading = None;
        } else if reading.is_none_or(|(_, at)| at.elapsed() >= SPEED_EVERY) {
            let now = traffic::totals().map(|totals| (totals, Instant::now()));
            if let (Some((before, at)), Some((now, _))) = (reading, now) {
                let speed = Speed::between(before, now, at.elapsed());
                if told.replace(speed) != Some(speed) {
                    events::speed(app, speed);
                }
            }
            reading = now;
        }
        match receiver.recv_timeout(pause(wanted, language.layouts.len(), reading)) {
            Ok(now) => wanted = now,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// How long there is nothing to do.
fn pause(wanted: Wanted, layouts: usize, reading: Option<((u64, u64), Instant)>) -> Duration {
    let language = match layouts {
        _ if !wanted.language => LONELY_EVERY,
        0 | 1 => LONELY_EVERY,
        _ => LANGUAGE_EVERY,
    };
    let speed = match reading {
        _ if !wanted.speed => LONELY_EVERY,
        Some((_, at)) => SPEED_EVERY.saturating_sub(at.elapsed()),
        None => SPEED_EVERY,
    };
    language.min(speed)
}

#[tauri::command(async)]
pub fn language() -> Language {
    let mut language = Language::default();
    language.look();
    language
}

/// Types with this layout from now on.
#[tauri::command(async)]
pub fn choose_language(id: i64) -> Result<()> {
    language::choose(id)
}

#[tauri::command]
pub fn set_microphone_muted(island: State<Island>, muted: bool) {
    island.audio.set_microphone_muted(muted);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_is_what_came_through_in_the_time_it_took() {
        let speed = Speed::between((1000, 50), (3000, 50), Duration::from_secs(2));
        assert_eq!((speed.down, speed.up), (1000, 0));
        let unplugged = Speed::between((5000, 9), (100, 10), Duration::from_secs(1));
        assert_eq!((unplugged.down, unplugged.up), (0, 1));
        Speed::between((0, 0), (1, 1), Duration::ZERO);
    }

    #[test]
    fn looks_only_as_often_as_needed() {
        let wanted = |language, speed| Wanted { language, speed };
        assert_eq!(pause(wanted(true, false), 2, None), LANGUAGE_EVERY);
        assert_eq!(pause(wanted(true, false), 1, None), LONELY_EVERY);
        let now = Some(((0, 0), Instant::now()));
        let speed = pause(wanted(false, true), 2, now);
        assert!(speed <= SPEED_EVERY && speed > SPEED_EVERY / 2);
        assert_eq!(pause(wanted(true, true), 3, now), LANGUAGE_EVERY);
    }

    #[test]
    fn a_language_is_news_once() {
        let mut language = Language::default();
        language.look();
        assert!(!language.layouts.is_empty());
    }
}
