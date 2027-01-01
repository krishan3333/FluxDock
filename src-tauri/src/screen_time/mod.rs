//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//! Screen time: how long each application was in front while someone was there,
//! and how long it ran behind others meanwhile.
//!
//! Off until the user turns it on. Then one thread waits for the next
//! application to come forward, and looks up every half minute to see whether
//! anyone is still there. What it counts never leaves this computer.

mod history;
mod store;

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use self::{
    history::{day_number, AppTime, Day, DayTime, History, HourTime, Known, Span},
    store::Store,
};
use crate::{
    applications::AppIdentity,
    dock::DockState,
    island::Island,
    platform::{
        awake, clock,
        presence::{self, InFront, Presence},
    },
    utils::{Error, Result},
};

/// How often to see whether someone is there.
const LOOK: Duration = Duration::from_secs(30);
/// A longer gap between two looks was sleep.
const LONGEST: Duration = Duration::from_secs(45);
/// Nobody is there after this long without keys or mouse, unless something
/// keeps the screen on.
const AWAY: Duration = Duration::from_secs(120);
/// Windows announces a new window before it answers with it.
const SETTLE: Duration = Duration::from_millis(120);
/// What runs in the background changes slowly.
const SCAN: Duration = Duration::from_secs(60);
/// Old days are deleted so long after a start or midnight, because Windows may
/// still have to put the clock right.
const SETTLED: Duration = Duration::from_secs(10 * 60);
/// The longest time anyone looks at, and then some.
const LONGEST_SPAN: Day = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeepTime {
    TwoWeeks,
    ThreeMonths,
    OneYear,
    TwoYears,
}

impl KeepTime {
    /// With today.
    pub fn days(self) -> Day {
        match self {
            Self::TwoWeeks => 14,
            Self::ThreeMonths => 92,
            Self::OneYear => 366,
            Self::TwoYears => 731,
        }
    }
}

/// Times are in milliseconds, days are counted from 1 January 1970.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenTimeView {
    today: Day,
    /// Minutes since midnight.
    minute: u32,
    /// The first day of all that are kept.
    first: Option<Day>,
    days: Vec<DayTime>,
    /// Of a single day only, as is the day before it.
    hours: Vec<HourTime>,
    hours_before: Vec<u64>,
    apps: Vec<AppTime>,
    totals: Vec<u64>,
    /// Some of it could not be read.
    incomplete: bool,
}

enum Wake {
    /// Another application came to the front.
    Front,
    Stop,
}

struct Worker {
    wake: Sender<Wake>,
    thread: JoinHandle<()>,
}

struct Shared {
    store: Mutex<Store>,
}

impl Shared {
    fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct ScreenTime {
    shared: Arc<Shared>,
    worker: Mutex<Option<Worker>>,
    /// As they were last listed, for their icons.
    known: Mutex<HashMap<String, AppIdentity>>,
}

pub fn start(app: &AppHandle) -> Result<()> {
    let folder: PathBuf = app.path().app_local_data_dir()?.join("screen-time");
    let shared = Arc::new(Shared {
        store: Mutex::new(Store::new(folder)),
    });
    app.manage(ScreenTime {
        shared,
        worker: Mutex::default(),
        known: Mutex::default(),
    });
    let screen_time = app.state::<ScreenTime>();
    if app.state::<DockState>().preferences().screen_time {
        return screen_time.turn_on(app);
    }
    // What was counted before it was turned off is not kept any longer for that.
    if !screen_time.shared.store().is_empty() {
        let app = app.clone();
        thread::spawn(move || {
            thread::sleep(SETTLED);
            app.state::<ScreenTime>().forget_old(&app);
        });
    }
    Ok(())
}

/// The user turned it on or off.
pub fn set_active(app: &AppHandle, on: bool) {
    let screen_time = app.state::<ScreenTime>();
    if !on {
        screen_time.turn_off();
    } else if let Err(error) = screen_time.turn_on(app) {
        log::error!("Could not start counting screen time: {error}");
    }
}

/// Called for every new active window, so it only passes that on.
pub fn front_changed(app: &AppHandle) {
    if let Some(screen_time) = app.try_state::<ScreenTime>() {
        if let Some(worker) = screen_time.worker().as_ref() {
            let _ = worker.wake.send(Wake::Front);
        }
    }
}

/// The dock is about to end.
pub fn finish(app: &AppHandle) {
    if let Some(screen_time) = app.try_state::<ScreenTime>() {
        screen_time.shared.store().save();
    }
}

/// One of the applications that were last listed.
pub fn identity(app: &AppHandle, id: &str) -> Result<AppIdentity> {
    let screen_time = app.state::<ScreenTime>();
    let known = screen_time.known();
    known.get(id).cloned().ok_or(Error::UnknownApp)
}

impl ScreenTime {
    fn worker(&self) -> MutexGuard<'_, Option<Worker>> {
        self.worker.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn known(&self) -> MutexGuard<'_, HashMap<String, AppIdentity>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn turn_on(&self, app: &AppHandle) -> Result<()> {
        let mut worker = self.worker();
        if worker.is_some() {
            return Ok(());
        }
        let (wake, woken) = mpsc::channel();
        let app = app.clone();
        let shared = self.shared.clone();
        let thread = thread::Builder::new()
            .name("screen-time".into())
            .spawn(move || run(&app, &shared, &woken))?;
        *worker = Some(Worker { wake, thread });
        Ok(())
    }

    fn turn_off(&self) {
        let worker = self.worker().take();
        if let Some(Worker { wake, thread }) = worker {
            let _ = wake.send(Wake::Stop);
            // Otherwise it could still write while the next one starts.
            let _ = thread.join();
        }
    }

    fn forget_old(&self, app: &AppHandle) {
        let keep = app.state::<DockState>().preferences().screen_time_keep;
        let today = today().0;
        self.shared.store().forget_old(today, keep.days());
    }

    fn view(&self, chart: Span, totals: &[Span]) -> Result<ScreenTimeView> {
        let too_long = |(from, to): &Span| to.saturating_sub(*from) > LONGEST_SPAN;
        if too_long(&chart) || totals.len() > 4 || totals.iter().any(too_long) {
            return Err(Error::Explained("That is too long to look at"));
        }
        let (today, minute) = today();
        let spans = || totals.iter().chain([&chart]);
        let from = spans().map(|span| span.0 - 1).min().unwrap_or(today);
        let to = spans().map(|span| span.1).max().unwrap_or(today);
        let (months, incomplete, first) = {
            let store = self.shared.store();
            let (months, incomplete) = store.months(from, to);
            (months, incomplete, store.first_day(today))
        };
        let history = History::new(months);
        let one_day = chart.0 == chart.1;
        let apps = history.each_app(chart);
        *self.known() = apps
            .iter()
            .map(|(known, time)| (time.id.clone(), known.app.clone()))
            .collect();
        let hours = |day| {
            if one_day {
                history.each_hour(day)
            } else {
                Vec::new()
            }
        };
        Ok(ScreenTimeView {
            today,
            minute,
            first,
            days: history.each_day(chart),
            hours: hours(chart.0),
            hours_before: hours(chart.0 - 1).iter().map(|hour| hour.time).collect(),
            apps: apps.into_iter().map(|(_, time)| time).collect(),
            totals: totals.iter().map(|span| history.total(*span)).collect(),
            incomplete,
        })
    }
}

/// Today and the minutes since midnight.
fn today() -> (Day, u32) {
    let now = clock::local();
    let day = day_number(now.year.into(), now.month as u8, now.day as u8);
    (day, u32::from(now.hour) * 60 + u32::from(now.minute))
}

/// Something plays, so someone probably watches. The dock's own switch for
/// keeping the screen on says nothing about that.
fn is_playing(app: &AppHandle) -> bool {
    if awake::is_on() {
        let island = app.try_state::<Island>();
        return island.is_some_and(|island| island.is_playing());
    }
    presence::keeps_screen_on()
}

fn is_someone_there(passed: Duration, idle: Duration, playing: impl FnOnce() -> bool) -> bool {
    passed <= LONGEST && (idle < AWAY || playing())
}

/// What counts between two looks.
#[derive(Default)]
struct Counter {
    front: Option<Known>,
    /// Every application that was in front lately, by its name.
    known: HashMap<String, Known>,
    running: HashSet<String>,
    /// As `Store::deleted` was the last time.
    deleted: u32,
}

impl Counter {
    fn see(&mut self, seen: Option<InFront>) {
        self.front = seen.map(|InFront { app, file }| Known { app, file });
        if let Some(front) = &self.front {
            let name = front.app.name.clone();
            self.known.insert(name, front.clone());
        }
    }

    fn files(&self) -> HashMap<String, String> {
        let file = |known: &Known| Some((known.file.clone()?, known.app.name.clone()));
        self.known.values().filter_map(file).collect()
    }

    fn count(&mut self, store: &mut Store, (day, minute): (Day, u32), passed: Duration) {
        if store.deleted != self.deleted {
            // What still runs would be back at once.
            self.deleted = store.deleted;
            self.running.clear();
            self.known.clear();
        }
        let time = passed.as_millis() as u32;
        let front = self.front.as_ref();
        let behind: Vec<_> = self
            .running
            .iter()
            .filter(|name| front.is_none_or(|front| front.app.name != **name))
            .filter_map(|name| self.known.get(name))
            .collect();
        if front.is_none() && behind.is_empty() {
            return;
        }
        store.change(day, |month| {
            if let Some(front) = front {
                month.add_front(day, (minute / 60) as u8, front, time);
            }
            for known in behind {
                month.add_behind(day, known, time);
            }
        });
    }
}

fn run(app: &AppHandle, shared: &Shared, woken: &Receiver<Wake>) {
    let mut presence = Presence::new();
    let mut counter = Counter::default();
    let (mut date, _) = today();
    {
        let store = shared.store();
        counter.deleted = store.deleted;
        for month in store.months(date - KeepTime::TwoWeeks.days(), date).0 {
            let apps = month.apps();
            let named = apps.map(|known| (known.app.name.clone(), known.clone()));
            counter.known.extend(named);
        }
    }
    counter.see(presence.in_front());
    let mut last = Instant::now();
    let mut scanned: Option<Instant> = None;
    let mut forget_at = Some(last + SETTLED);
    loop {
        let wake = woken.recv_timeout(LOOK);
        let now = Instant::now();
        let passed = now - std::mem::replace(&mut last, now);
        let there = is_someone_there(passed, presence::idle(), || is_playing(app));
        let time = today();
        match wake {
            Ok(Wake::Front) => {
                if there {
                    counter.count(&mut shared.store(), time, passed);
                }
                // Several may follow at once; only the last one matters.
                for _ in 0..8 {
                    match woken.recv_timeout(SETTLE) {
                        Ok(Wake::Front) => {}
                        Ok(Wake::Stop) => return shared.store().close(),
                        Err(_) => break,
                    }
                }
                counter.see(presence.in_front());
            }
            Err(RecvTimeoutError::Timeout) => {
                let seen = presence.in_front();
                let same = seen.as_ref().map(|seen| &seen.app)
                    == counter.front.as_ref().map(|front| &front.app);
                if !same {
                    // It went away unnoticed, as when the screen was locked.
                    counter.see(None);
                }
                if there {
                    counter.count(&mut shared.store(), time, passed);
                    if scanned.is_none_or(|scanned| scanned.elapsed() >= SCAN) {
                        counter.running = presence.running(&counter.files());
                        scanned = Some(now);
                    }
                }
                counter.see(seen);
            }
            Ok(Wake::Stop) | Err(RecvTimeoutError::Disconnected) => {
                let mut store = shared.store();
                if there {
                    counter.count(&mut store, time, passed);
                }
                return store.close();
            }
        }
        if time.0 != date {
            date = time.0;
            forget_at = Some(now + SETTLED);
        }
        if forget_at.is_some_and(|at| now >= at) {
            forget_at = None;
            app.state::<ScreenTime>().forget_old(app);
        }
    }
}

/// `from` and `to` are the days to show; `totals` are others to add up.
#[tauri::command(async)]
pub fn screen_time(
    app: AppHandle,
    from: Day,
    to: Day,
    totals: Vec<Span>,
) -> Result<ScreenTimeView> {
    app.state::<ScreenTime>().view((from, to), &totals)
}

#[tauri::command(async)]
pub fn delete_screen_time(app: AppHandle) -> Result<()> {
    app.state::<ScreenTime>().shared.store().delete()
}

#[cfg(test)]
mod tests {
    use super::{history::tests::app, *};

    fn store(name: &str) -> Store {
        let name = format!("fluxdock-test-{}-counter-{name}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&folder);
        Store::new(folder)
    }

    fn seen(name: &str) -> Option<InFront> {
        let Known { app, file } = app(name);
        Some(InFront { app, file })
    }

    fn apps(store: &Store, day: Day) -> Vec<(String, u64, u64)> {
        let apps = History::new(store.months(day, day).0).each_app((day, day));
        apps.into_iter()
            .map(|(_, app)| (app.name, app.front, app.behind))
            .collect()
    }

    #[test]
    fn nobody_is_there_without_input_unless_something_plays() {
        let there = |passed, idle, playing| {
            let seconds = Duration::from_secs;
            is_someone_there(seconds(passed), seconds(idle), || playing)
        };
        assert!(there(30, 0, false) && there(30, 119, false));
        assert!(!there(30, 120, false));
        assert!(there(30, 7200, true));
        // The computer slept.
        assert!(!there(3600, 0, true));
    }

    #[test]
    fn what_is_in_front_is_told_from_what_runs_behind() {
        let mut store = store("front");
        let mut counter = Counter::default();
        let second = Duration::from_secs(1);
        counter.see(seen("Music"));
        counter.count(&mut store, (100, 9 * 60 + 59), second);
        counter.running = HashSet::from(["Music".into(), "Editor".into(), "Unknown".into()]);
        counter.see(seen("Editor"));
        counter.count(&mut store, (100, 10 * 60), second * 2);
        // The desktop, with the music still on.
        counter.see(None);
        counter.count(&mut store, (100, 10 * 60), second);
        assert_eq!(
            apps(&store, 100),
            [("Editor".into(), 2000, 1000), ("Music".into(), 1000, 3000)]
        );
        let hours = History::new(store.months(100, 100).0).each_hour(100);
        assert_eq!((hours[9].time, hours[10].time), (1000, 2000));

        // After everything was deleted, only what is used from then on is back.
        store.delete().unwrap();
        counter.count(&mut store, (100, 11 * 60), second);
        assert!(store.is_empty());
        counter.see(seen("Editor"));
        counter.count(&mut store, (100, 11 * 60), second);
        assert_eq!(apps(&store, 100), [("Editor".into(), 1000, 0)]);
        store.delete().unwrap();
    }

    #[test]
    fn today_is_a_day_of_this_century() {
        let (day, minute) = today();
        assert!((day_number(2025, 1, 1)..day_number(2100, 1, 1)).contains(&day));
        assert!(minute < 24 * 60);
    }
}
