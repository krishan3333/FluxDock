//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Brightness of screens on a cable, which is the screen's own setting. It is
//! asked for over that cable (DDC/CI), which is slow, and some adapters blank
//! the picture when they do not understand the question. So one that never
//! answers is soon left alone, also the next time the dock starts.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use windows::Win32::{
    Devices::Display::{
        DestroyPhysicalMonitors, DisplayConfigGetDeviceInfo, GetMonitorBrightness,
        GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR,
        GetVCPFeatureAndVCPFeatureReply, SetMonitorBrightness, SetVCPFeature,
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS,
        DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
        DISPLAYCONFIG_TARGET_DEVICE_NAME, PHYSICAL_MONITOR, QDC_ONLY_ACTIVE_PATHS,
    },
    Graphics::Gdi::HMONITOR,
};

use super::{projecting, screen};
use crate::utils::{Error, Result};

/// The code for brightness in the standard the screens follow.
const LUMINANCE: u8 = 0x10;
/// The standard gives a screen 50 ms between two questions.
const PAUSE: Duration = Duration::from_millis(60);
/// One that gave no answer may only have been waking up. It is asked once more.
const SECOND_CHANCE: Duration = Duration::from_secs(60);

/// A screen that answers.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub id: String,
    pub name: String,
    /// Percent of what the screen can do.
    pub level: u8,
}

/// How a screen is spoken to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    HighLevel,
    /// For those, often on DisplayPort, where the other fails.
    Direct,
}

/// What a screen said about itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Range {
    way: Way,
    low: u32,
    high: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reply {
    Silence,
    /// It understood, but has no brightness to change.
    Useless,
    Usable {
        low: u32,
        now: u32,
        high: u32,
    },
}

impl Reply {
    fn new(answered: i32, low: u32, now: u32, high: u32) -> Self {
        match answered {
            0 => Self::Silence,
            _ if high > low => Self::Usable { low, now, high },
            _ => Self::Useless,
        }
    }
}

fn percent(low: u32, now: u32, high: u32) -> u8 {
    let share = f64::from(now.clamp(low, high) - low) / f64::from(high - low);
    (share * 100.0).round() as u8
}

fn level_at(range: Range, percent: u8) -> u32 {
    let share = f64::from(percent.min(100)) / 100.0;
    range.low + (f64::from(range.high - range.low) * share).round() as u32
}

/// Some do not catch the first question.
fn twice<T>(mut ask: impl FnMut() -> Option<T>) -> Option<T> {
    ask().or_else(|| {
        thread::sleep(PAUSE);
        ask()
    })
}

/// The screens behind one part of the desktop; more than one while they show
/// the same.
struct Monitors(Vec<PHYSICAL_MONITOR>);

impl Drop for Monitors {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyPhysicalMonitors(&self.0);
        }
    }
}

impl Monitors {
    fn of(monitor: HMONITOR) -> Result<Self> {
        let mut count = 0;
        unsafe {
            GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count)?;
            let mut found = vec![PHYSICAL_MONITOR::default(); count as usize];
            GetPhysicalMonitorsFromHMONITOR(monitor, &mut found)?;
            Ok(Self(found))
        }
    }
}

fn read(monitor: &PHYSICAL_MONITOR, way: Way) -> Reply {
    let (mut low, mut now, mut high) = (0, 0, 0);
    let screen = monitor.hPhysicalMonitor;
    let answered = unsafe {
        match way {
            Way::HighLevel => GetMonitorBrightness(screen, &mut low, &mut now, &mut high),
            Way::Direct => {
                GetVCPFeatureAndVCPFeatureReply(screen, LUMINANCE, None, &mut now, Some(&mut high))
            }
        }
    };
    Reply::new(answered, low, now, high)
}

fn write(monitor: &PHYSICAL_MONITOR, range: Range, percent: u8) -> bool {
    let (screen, level) = (monitor.hPhysicalMonitor, level_at(range, percent));
    twice(|| {
        let done = unsafe {
            match range.way {
                Way::HighLevel => SetMonitorBrightness(screen, level),
                Way::Direct => SetVCPFeature(screen, LUMINANCE, level),
            }
        };
        (done != 0).then_some(())
    })
    .is_some()
}

/// Its range and level, and whether it answered at all. The first way is tried
/// only once, for the adapters that blank the picture each time it fails.
fn ask(monitor: &PHYSICAL_MONITOR) -> (Option<(Range, u8)>, bool) {
    let found = |way, reply| match reply {
        Reply::Usable { low, now, high } => {
            Some((Range { way, low, high }, percent(low, now, high)))
        }
        _ => None,
    };
    let first = read(monitor, Way::HighLevel);
    let usable = found(Way::HighLevel, first).or_else(|| {
        thread::sleep(PAUSE);
        twice(|| found(Way::Direct, read(monitor, Way::Direct)))
    });
    let answered = usable.is_some() || first != Reply::Silence;
    (usable, answered)
}

struct Silent {
    since: Instant,
    /// Asking again is of no use while it stays connected.
    done: bool,
}

#[derive(Default)]
struct Memory {
    silent: HashMap<String, Silent>,
    worked: HashSet<String>,
    /// By the id of the screen.
    ranges: HashMap<String, Range>,
    failures: Option<Failures>,
}

static MEMORY: Mutex<Option<Memory>> = Mutex::new(None);

impl Memory {
    fn may_ask(&self, device: &str, now: Instant) -> bool {
        self.silent.get(device).is_none_or(|silent| {
            !silent.done && now.saturating_duration_since(silent.since) >= SECOND_CHANCE
        })
    }

    fn note(&mut self, device: &str, now: Instant, usable: bool, answered: bool) {
        let before = self.silent.remove(device).is_some();
        if usable {
            self.worked.insert(device.to_owned());
        } else if !self.worked.contains(device) {
            // One that worked before is only asleep.
            let done = answered || before;
            let silent = Silent { since: now, done };
            self.silent.insert(device.to_owned(), silent);
        }
    }

    /// Another screen may be at the same place next time.
    fn forget_except(&mut self, connected: &[Connected]) {
        let here = |device: &String| connected.iter().any(|one| one.device == *device);
        self.silent.retain(|device, _| here(device));
        self.worked.retain(here);
    }
}

/// How often each screen did not answer at all, in different runs of the dock.
#[derive(Default)]
struct Failures {
    file: PathBuf,
    counts: BTreeMap<String, u8>,
    /// Those asked in this run.
    asked: HashSet<String>,
}

impl Failures {
    fn load(file: &Path) -> Self {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        Self {
            file: file.to_owned(),
            counts: parse(&text, env!("CARGO_PKG_VERSION")),
            asked: HashSet::new(),
        }
    }

    fn gave_up(&self, device: &str) -> bool {
        // A second failure counts from the next start.
        self.counts.get(device).is_some_and(|&count| count >= 2) && !self.asked.contains(device)
    }

    /// True when there is something new to write down.
    fn note(&mut self, device: &str, answered: bool) -> bool {
        let first = self.asked.insert(device.to_owned());
        if answered {
            return self.counts.remove(device).is_some();
        }
        if first {
            let count = self.counts.entry(device.to_owned()).or_default();
            *count = (*count + 1).min(2);
        }
        first
    }

    fn save(&self) -> std::io::Result<()> {
        let lines = self
            .counts
            .iter()
            .map(|(id, count)| format!("{count}\t{id}\n"));
        let text = format!(
            "{}\n{}",
            env!("CARGO_PKG_VERSION"),
            lines.collect::<String>()
        );
        std::fs::write(&self.file, text)
    }
}

/// After an update every screen gets one more try. A damaged file counts as none.
fn parse(text: &str, version: &str) -> BTreeMap<String, u8> {
    let mut lines = text.lines();
    let current = lines.next() == Some(version);
    lines
        .filter_map(|line| {
            let (count, device) = line.split_once('\t')?;
            let count: u8 = count.parse().ok().filter(|count| (1..=2).contains(count))?;
            Some((device.to_owned(), if current { count } else { 1 }))
        })
        .collect()
}

/// A part of the desktop and the screen it is on.
struct Connected {
    monitor: HMONITOR,
    device: String,
    name: String,
}

/// Screens that are part of the computer are left out; they never answer.
fn connected() -> Vec<Connected> {
    let names = names();
    screen::monitors()
        .into_iter()
        .filter_map(|monitor| {
            let known = names.iter().find(|named| named.adapter == monitor.adapter);
            if known.is_some_and(|named| named.built_in) {
                return None;
            }
            let name = known.map(|named| named.name.clone());
            Some(Connected {
                monitor: monitor.handle,
                device: monitor.id,
                name: name
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| "Screen".into()),
            })
        })
        .collect()
}

struct Named {
    /// Such as `\\.\DISPLAY1`.
    adapter: String,
    name: String,
    built_in: bool,
}

fn names() -> Vec<Named> {
    let paths = projecting::paths(QDC_ONLY_ACTIVE_PATHS, None)
        .inspect_err(|error| log::warn!("Could not ask for the names of the screens: {error}"));
    paths.unwrap_or_default().iter().filter_map(name).collect()
}

fn name(path: &DISPLAYCONFIG_PATH_INFO) -> Option<Named> {
    let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
            size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
            adapterId: path.sourceInfo.adapterId,
            id: path.sourceInfo.id,
        },
        ..Default::default()
    };
    let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
            size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
            adapterId: path.targetInfo.adapterId,
            id: path.targetInfo.id,
        },
        ..Default::default()
    };
    let found = unsafe {
        DisplayConfigGetDeviceInfo(&mut source.header) == 0
            && DisplayConfigGetDeviceInfo(&mut target.header) == 0
    };
    found.then(|| Named {
        adapter: screen::text(&source.viewGdiDeviceName),
        name: screen::text(&target.monitorFriendlyDeviceName),
        built_in: [
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS,
        ]
        .contains(&target.outputTechnology),
    })
}

fn id_of(device: &str, index: usize) -> String {
    format!("{index}|{device}")
}

/// Held while talking to a screen, because two questions at once confuse it.
fn memory() -> MutexGuard<'static, Option<Memory>> {
    MEMORY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The screens that answer. What is known about the others is kept in `file`.
pub fn screens(file: &Path) -> Vec<Screen> {
    let mut memory = memory();
    let memory = memory.get_or_insert_default();
    let connected = connected();
    memory.forget_except(&connected);
    let failures = memory.failures.take();
    let mut failures = failures.unwrap_or_else(|| Failures::load(file));
    let mut changed = false;
    let mut screens = Vec::new();
    for one in &connected {
        let now = Instant::now();
        if failures.gave_up(&one.device) || !memory.may_ask(&one.device, now) {
            continue;
        }
        let Ok(monitors) = Monitors::of(one.monitor) else {
            continue;
        };
        let (mut usable, mut answered) = (false, false);
        for (index, monitor) in monitors.0.iter().enumerate() {
            if index > 0 {
                thread::sleep(PAUSE);
            }
            let (found, replied) = ask(monitor);
            answered |= replied;
            if let Some((range, level)) = found {
                usable = true;
                let id = id_of(&one.device, index);
                memory.ranges.insert(id.clone(), range);
                let name = one.name.clone();
                screens.push(Screen { id, name, level });
            }
        }
        memory.note(&one.device, now, usable, answered);
        changed |= failures.note(&one.device, answered);
    }
    if changed {
        if let Err(error) = failures.save() {
            log::warn!("Could not write down which screens answer: {error}");
        }
    }
    memory.failures = Some(failures);
    screens
}

/// Only for a screen that was listed by `screens`.
pub fn set(id: &str, percent: u8) -> Result<()> {
    let mut memory = memory();
    let ranges = memory.as_mut().map(|memory| &mut memory.ranges);
    let range = ranges.and_then(|ranges| ranges.get_mut(id));
    let range = range.ok_or(Error::Brightness)?;
    for one in connected() {
        let Ok(monitors) = Monitors::of(one.monitor) else {
            continue;
        };
        let mut each = monitors.0.iter().enumerate();
        let Some((_, monitor)) = each.find(|(index, _)| id_of(&one.device, *index) == id) else {
            continue;
        };
        if write(monitor, *range, percent) {
            return Ok(());
        }
        // Its range may be another one this way.
        if range.way == Way::HighLevel {
            let Some(Reply::Usable { low, high, .. }) = twice(|| {
                Some(read(monitor, Way::Direct)).filter(|it| matches!(it, Reply::Usable { .. }))
            }) else {
                return Err(Error::Brightness);
            };
            let way = Way::Direct;
            let direct = Range { way, low, high };
            if write(monitor, direct, percent) {
                *range = direct;
                return Ok(());
            }
        }
    }
    Err(Error::Brightness)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_follows_the_range_of_the_screen() {
        let range = |low, high| {
            let way = Way::HighLevel;
            Range { way, low, high }
        };
        assert_eq!(level_at(range(0, 100), 50), 50);
        assert_eq!(level_at(range(20, 120), 25), 45);
        assert_eq!(level_at(range(0, 200), 255), 200);
        assert_eq!(percent(20, 45, 120), 25);
        assert_eq!(percent(0, 900, 200), 100);
        assert_eq!(Reply::new(1, 5, 5, 5), Reply::Useless);
        assert_eq!(Reply::new(0, 0, 5, 9), Reply::Silence);
    }

    /// How often it is asked, when that is tried at these seconds.
    fn asked(seconds: &[u64], answers: &[(bool, bool)]) -> usize {
        let start = Instant::now();
        let mut memory = Memory::default();
        let mut count = 0;
        for &second in seconds {
            let now = start + Duration::from_secs(second);
            if memory.may_ask("it", now) {
                let (usable, answered) = answers[count];
                memory.note("it", now, usable, answered);
                count += 1;
            }
        }
        count
    }

    #[test]
    fn a_silent_screen_gets_one_more_chance() {
        let (silence, works, useless) = ((false, false), (true, true), (false, true));
        assert_eq!(asked(&[0, 30, 61, 62], &[silence, works, works]), 3);
        assert_eq!(asked(&[0, 61, 200, 9000], &[silence, silence]), 2);
        assert_eq!(asked(&[0, 61, 9000], &[useless]), 1);
        // One that worked before may be asleep.
        assert_eq!(asked(&[0, 1, 2], &[works, silence, works]), 3);
    }

    #[test]
    fn a_screen_is_left_alone_after_two_runs_without_an_answer() {
        let run = |counts| Failures {
            counts,
            ..Default::default()
        };
        let mut first = run(BTreeMap::new());
        assert!(first.note("it", false));
        assert!(!first.note("it", false));
        let mut second = run(first.counts);
        assert!(!second.gave_up("it"));
        assert!(second.note("it", false));
        assert!(!second.gave_up("it"));
        let mut third = run(second.counts);
        assert!(third.gave_up("it") && !third.gave_up("other"));
        assert!(third.note("it", true));
        assert!(third.counts.is_empty());
    }

    #[test]
    fn an_update_gives_every_screen_one_more_try() {
        let text = "1.0\n2\tMONITOR\\ONE\nnonsense\n9\tMONITOR\\TWO\n1\tMONITOR\\THREE\n";
        let read = |version| parse(text, version).into_values().collect::<Vec<_>>();
        assert_eq!(read("1.0"), [2, 1]);
        assert_eq!(read("1.1"), [1, 1]);
        assert!(parse("", "1.0").is_empty());
    }

    #[test]
    #[ignore = "asks the real screens for their brightness"]
    fn reads_this_computer() {
        for named in names() {
            println!(
                "{} {} built in {}",
                named.adapter, named.name, named.built_in
            );
        }
        let file = std::env::temp_dir().join("fluxdock-screens-test.txt");
        let started = Instant::now();
        for screen in screens(&file) {
            println!("{} {}%", screen.name, screen.level);
        }
        println!("{:?}", started.elapsed());
        let _ = std::fs::remove_file(file);
    }
}
