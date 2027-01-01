//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Calendars the user follows by their secret link, as Google Calendar and
//! Outlook give them out. They are only read, never written to.
//!
//! Nothing is asked for until the user adds one. The links are stored encrypted
//! for the user's Windows account and never leave this module again, not even
//! for the log. Events are kept in memory only.

mod dates;
mod ics;
mod repeat;

use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::{
    dock::DockState,
    events,
    platform::{audio, clock, http, time_zones},
    utils::{
        sealed::{Opened, Sealed},
        Error, Result,
    },
};
use ics::{Event, DAY_MINUTES};

const MINUTE: u64 = 60_000;
/// How often the events are asked for again.
const INTERVAL: u64 = 30 * MINUTE;
/// How soon after a failure, and twice as long after every further one.
const RETRY: u64 = MINUTE;
/// How long before an event the island tells of it, in seconds.
const NOTICE: i64 = 10 * 60;
/// And how long after it began, when nobody could see the island before.
const LATE: i64 = 5 * 60;
/// Days around today whose events are kept.
const DAYS_BACK: i64 = 62;
const DAYS_AHEAD: i64 = 400;
const MOST_CALENDARS: usize = 8;
/// How many colours `src/utils/events.ts` has.
const COLOURS: u8 = 8;
const LONGEST_LINK: usize = 2048;
const LONGEST_NAME: usize = 40;
const LONGEST_FILE: usize = 10 * 1024 * 1024;

const NOT_A_LINK: Error =
    Error::told("That is not a calendar link. It begins with https:// or webcal://");
const NOT_A_CALENDAR: Error = Error::told(
    "There is no calendar behind that link. Copy the secret address in iCal format instead",
);

#[derive(Clone, Serialize, Deserialize)]
struct Calendar {
    id: u64,
    name: String,
    /// A number, so that each theme can have its own shade of it.
    colour: u8,
    link: String,
    #[serde(skip)]
    events: Vec<Event>,
    /// Milliseconds since 1970; zero until it was read.
    #[serde(skip)]
    updated_at: u64,
    #[serde(skip)]
    problem: Option<String>,
    /// When to ask again, in milliseconds since 1970.
    #[serde(skip)]
    due: u64,
    #[serde(skip)]
    failures: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarView {
    id: u64,
    name: String,
    colour: u8,
    /// Where it comes from. The rest of the link is secret.
    site: String,
    events: usize,
    updated_at: u64,
    /// Why there is nothing newer, in words for the user.
    problem: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CalendarsView {
    calendars: Vec<CalendarView>,
    problem: Option<&'static str>,
}

/// Times are in minutes since 1970 on the user's own clock.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventView {
    title: String,
    start: i64,
    end: i64,
    all_day: bool,
    calendar: String,
    colour: u8,
}

/// What begins soon.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoonView {
    title: String,
    start: i64,
    colour: u8,
    /// How many others begin soon as well.
    more: usize,
}

impl Calendar {
    fn view(&self) -> CalendarView {
        CalendarView {
            id: self.id,
            name: self.name.clone(),
            colour: self.colour,
            site: site(&self.link).to_owned(),
            events: self.events.len(),
            updated_at: self.updated_at,
            problem: self.problem.clone(),
        }
    }

    fn is_due(&self, now: u64) -> bool {
        // Further away than it can be means that the clock was put back.
        now >= self.due || self.due - now > INTERVAL
    }

    /// One that could not be read keeps the events it had.
    fn take_in(&mut self, answer: Result<Vec<Event>>, now: u64) {
        match answer {
            Ok(events) => {
                self.events = events;
                self.updated_at = now;
                self.problem = None;
                self.failures = 0;
            }
            Err(error) => {
                self.problem = Some(error.to_string());
                self.failures = self.failures.saturating_add(1);
            }
        }
        self.due = now + wait_after(self.failures);
    }
}

fn site(link: &str) -> &str {
    let rest = link.strip_prefix("https://").unwrap_or_default();
    rest.split(['/', '?', ':']).next().unwrap_or_default()
}

/// The link as it is asked for: `webcal://` means https, and nothing else is
/// taken.
fn read_link(text: &str) -> Option<String> {
    let text = text.trim();
    if text.len() > LONGEST_LINK || text.contains(char::is_whitespace) {
        return None;
    }
    let rest = ["https://", "webcal://", "webcals://"]
        .iter()
        .find_map(|scheme| {
            let start = text.get(..scheme.len())?;
            start
                .eq_ignore_ascii_case(scheme)
                .then(|| &text[scheme.len()..])
        })?;
    let link = format!("https://{rest}");
    let host = site(&link);
    (host.contains('.') && !host.starts_with('.')).then_some(link)
}

/// For a calendar that does not say what it is called.
fn name_for(link: &str) -> &'static str {
    let site = site(link).to_ascii_lowercase();
    let is = |domain: &str| site == domain || site.ends_with(&format!(".{domain}"));
    if is("google.com") {
        "Google Calendar"
    } else if is("outlook.com") || is("live.com") || is("office365.com") || is("office.com") {
        "Outlook"
    } else if is("icloud.com") {
        "iCloud"
    } else {
        "Calendar"
    }
}

fn tidy_name(name: &str) -> Option<String> {
    let plain = name.chars().filter(|letter| !letter.is_control());
    let name: String = plain.take(LONGEST_NAME).collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// Asks for a calendar. Blocks.
fn fetch(link: &str, now: u64) -> Result<(Option<String>, Vec<Event>)> {
    let body = http::get_address(link, LONGEST_FILE)?;
    let text = String::from_utf8_lossy(&body);
    let today = local_seconds(now).div_euclid(dates::DAY);
    let (from, to) = (today - DAYS_BACK, today + DAYS_AHEAD);
    let events = ics::read(&text, from * DAY_MINUTES, to * DAY_MINUTES);
    Ok((ics::name(&text), events.ok_or(NOT_A_CALENDAR)?))
}

/// What the user's clock shows, for milliseconds since 1970.
fn local_seconds(now: u64) -> i64 {
    let now = (now / 1000) as i64;
    time_zones::local(now).unwrap_or(now)
}

/// How far the user's clock is from UTC. Events have to be read again after
/// that changes.
fn offset(now: u64) -> i64 {
    local_seconds(now) - (now / 1000) as i64
}

fn wait_after(failures: u32) -> u64 {
    match failures {
        0 => INTERVAL,
        failures => (RETRY << (failures - 1).min(10)).min(INTERVAL),
    }
}

struct Live {
    calendars: Vec<Calendar>,
    problem: Option<&'static str>,
    file: Sealed,
    /// The user looked at the events a moment ago.
    looked_at: bool,
    offset: i64,
    /// Events the user was told of, by their start and title.
    told: HashSet<(i64, String)>,
}

impl Live {
    fn open(path: PathBuf) -> Self {
        let (file, opened) = Sealed::open(path, "list of calendars");
        let problem = matches!(opened, Opened::Unreadable)
            .then_some("Your calendars could not be read. Please add them again");
        Self {
            calendars: match opened {
                Opened::Read(calendars) => calendars,
                _ => Vec::new(),
            },
            problem,
            file,
            looked_at: false,
            offset: offset(clock::now()),
            told: HashSet::new(),
        }
    }

    /// Makes a change only once it is safely on disk.
    fn replace(&mut self, calendars: Vec<Calendar>) -> Result<()> {
        self.file
            .save((!calendars.is_empty()).then_some(&calendars))?;
        self.calendars = calendars;
        self.problem = None;
        Ok(())
    }

    fn room_for(&self, link: &str) -> Result<()> {
        if self.calendars.iter().any(|known| known.link == link) {
            return Err(Error::told("You follow that calendar already"));
        }
        if self.calendars.len() >= MOST_CALENDARS {
            return Err(Error::told(
                "There are too many calendars. Remove one first",
            ));
        }
        Ok(())
    }

    fn free_colour(&self) -> u8 {
        let taken = |colour: &u8| self.calendars.iter().any(|known| known.colour == *colour);
        (0..COLOURS)
            .find(|colour| !taken(colour))
            .unwrap_or(self.calendars.len() as u8 % COLOURS)
    }

    /// The links to ask now, each on its own schedule. Without reminders, that is
    /// only worth it for someone who looks.
    fn take_due(&mut self, reminds: bool, now: u64) -> Vec<(u64, String)> {
        let looked_at = std::mem::take(&mut self.looked_at);
        self.calendars
            .iter()
            .filter(|calendar| (reminds || looked_at) && calendar.is_due(now))
            .map(|calendar| (calendar.id, calendar.link.clone()))
            .collect()
    }

    /// Takes in what was fetched. A calendar may have been removed meanwhile.
    fn take_in(&mut self, fetched: Vec<(u64, Result<Vec<Event>>)>, now: u64) {
        for (id, answer) in fetched {
            if let Some(calendar) = self.calendars.iter_mut().find(|known| known.id == id) {
                calendar.take_in(answer, now);
            }
        }
    }

    /// Events that begin soon, or just did, and were not told of yet, by the
    /// user's clock.
    fn take_soon(&mut self, clock: i64) -> Option<SoonView> {
        self.told.retain(|(start, _)| start * 60 > clock - LATE);
        let mut soon: Vec<(&Event, u8)> = Vec::new();
        for calendar in &self.calendars {
            for event in &calendar.events {
                let left = event.start * 60 - clock;
                let near = !event.all_day && left > -LATE && left <= NOTICE;
                // The same meeting may be in two calendars.
                if near && self.told.insert((event.start, event.title.clone())) {
                    soon.push((event, calendar.colour));
                }
            }
        }
        let (event, colour) = *soon.iter().min_by_key(|(event, _)| event.start)?;
        Some(SoonView {
            title: event.title.clone(),
            start: event.start,
            colour,
            more: soon.len() - 1,
        })
    }

    /// Seconds until the next event has to be told of.
    fn next_notice(&self, clock: i64) -> Option<i64> {
        let events = self.calendars.iter().flat_map(|calendar| &calendar.events);
        events
            .filter(|event| !event.all_day)
            .map(|event| event.start * 60 - NOTICE - clock)
            .filter(|left| *left > 0)
            .min()
    }
}

enum News {
    Changed,
    Soon(SoonView),
}

struct Shared {
    live: Mutex<Live>,
    changed: Condvar,
    tell: Box<dyn Fn(News) + Send + Sync>,
    /// Whether the user wants to be told before events.
    reminds: Box<dyn Fn() -> bool + Send + Sync>,
    /// Whether the island can be seen. Until then, events wait.
    is_seen: Box<dyn Fn() -> bool + Send + Sync>,
}

pub struct Calendars(Arc<Shared>);

pub fn start(app: &AppHandle) -> Result<()> {
    let path = app.path().app_local_data_dir()?.join("calendars.bin");
    let (teller, asker, looker) = (app.clone(), app.clone(), app.clone());
    let shared = Arc::new(Shared {
        live: Mutex::new(Live::open(path)),
        changed: Condvar::new(),
        tell: Box::new(move |news| match news {
            News::Changed => events::calendars(&teller),
            News::Soon(event) => {
                events::event_soon(&teller, &event);
                audio::chime();
            }
        }),
        reminds: Box::new(move || {
            let preferences = asker.state::<DockState>().preferences();
            preferences.calendar_reminders
        }),
        is_seen: Box::new(move || looker.state::<DockState>().is_visible()),
    });
    let worker = shared.clone();
    thread::Builder::new()
        .name("calendars".into())
        .spawn(move || worker.run())?;
    app.manage(Calendars(shared));
    Ok(())
}

/// The computer woke up, its clock was changed, the dock can be seen again, or
/// the user wants to be told before events from now on.
pub fn recheck(app: &AppHandle) {
    if let Some(calendars) = app.try_state::<Calendars>() {
        let mut live = calendars.0.live();
        let offset = offset(clock::now());
        if live.offset != offset {
            live.offset = offset;
            live.calendars
                .iter_mut()
                .for_each(|calendar| calendar.due = 0);
        }
        calendars.0.changed.notify_one();
    }
}

/// Tries again at once what did not get through.
pub fn reconnected(app: &AppHandle) {
    if let Some(calendars) = app.try_state::<Calendars>() {
        let mut live = calendars.0.live();
        for calendar in &mut live.calendars {
            if calendar.failures > 0 {
                (calendar.failures, calendar.due) = (0, 0);
            }
        }
        calendars.0.changed.notify_one();
    }
}

impl Shared {
    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn run(&self) {
        let mut live = self.live();
        loop {
            if live.calendars.is_empty() {
                let woken = self.changed.wait(live);
                live = woken.unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            let now = clock::now();
            let reminds = (self.reminds)();
            let links = live.take_due(reminds, now);
            if !links.is_empty() {
                drop(live); // The user must not wait for the internet.
                let fetched = links
                    .into_iter()
                    .map(|(id, link)| (id, fetch(&link, now).map(|(_, events)| events)))
                    .collect();
                live = self.live();
                live.take_in(fetched, clock::now());
                (self.tell)(News::Changed);
                continue;
            }
            if !reminds {
                // Until somebody looks, or wants to be reminded.
                let woken = self.changed.wait(live);
                live = woken.unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            let clock = local_seconds(now);
            let due = live.calendars.iter().map(|calendar| calendar.due).min();
            let mut wait = due.unwrap_or(now).saturating_sub(now);
            // Whoever brings the dock back says so, and it is told then.
            if (self.is_seen)() {
                if let Some(event) = live.take_soon(clock) {
                    (self.tell)(News::Soon(event));
                }
            }
            if let Some(left) = live.next_notice(clock) {
                wait = wait.min(left as u64 * 1000);
            }
            let wait = Duration::from_millis(wait.max(500));
            let woken = self.changed.wait_timeout(live, wait);
            live = woken.unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// Somebody looks at the events, which should not be older than usual.
    fn look(&self) -> MutexGuard<'_, Live> {
        let mut live = self.live();
        live.looked_at = true;
        self.changed.notify_one();
        live
    }

    fn view(&self) -> CalendarsView {
        let live = self.look();
        CalendarsView {
            calendars: live.calendars.iter().map(Calendar::view).collect(),
            problem: live.problem,
        }
    }

    /// Follows one more, after looking whether it is a calendar at all. Blocks.
    fn add(&self, text: &str) -> Result<()> {
        let link = read_link(text).ok_or(NOT_A_LINK)?;
        self.live().room_for(&link)?;
        let now = clock::now();
        let (name, events) = fetch(&link, now)?;
        let mut live = self.live();
        live.room_for(&link)?; // It may have been added twice meanwhile.
        let name = name.and_then(|name| tidy_name(&name));
        let mut calendars = live.calendars.clone();
        calendars.push(Calendar {
            id: live
                .calendars
                .iter()
                .map(|known| known.id)
                .max()
                .unwrap_or(0)
                + 1,
            name: name.unwrap_or_else(|| name_for(&link).into()),
            colour: live.free_colour(),
            link,
            events,
            updated_at: now,
            problem: None,
            due: now + INTERVAL,
            failures: 0,
        });
        live.replace(calendars)?;
        self.news(live)
    }

    fn change(&self, id: u64, name: &str, colour: u8) -> Result<()> {
        let mut live = self.live();
        let mut calendars = live.calendars.clone();
        if let Some(calendar) = calendars.iter_mut().find(|known| known.id == id) {
            if let Some(name) = tidy_name(name) {
                calendar.name = name;
            }
            calendar.colour = colour.min(COLOURS - 1);
        }
        live.replace(calendars)?;
        self.news(live)
    }

    fn remove(&self, id: u64) -> Result<()> {
        let mut live = self.live();
        let mut calendars = live.calendars.clone();
        calendars.retain(|known| known.id != id);
        live.replace(calendars)?;
        self.news(live)
    }

    fn news(&self, live: MutexGuard<Live>) -> Result<()> {
        drop(live);
        self.changed.notify_one();
        (self.tell)(News::Changed);
        Ok(())
    }
}

#[tauri::command(async)]
pub fn calendars(calendars: State<Calendars>) -> CalendarsView {
    calendars.0.view()
}

/// The events of all of them, two months back and a year ahead.
#[tauri::command(async)]
pub fn calendar_events(calendars: State<Calendars>) -> Vec<EventView> {
    let live = calendars.0.look();
    let events = live.calendars.iter().flat_map(|calendar| {
        calendar.events.iter().map(|event| EventView {
            title: event.title.clone(),
            start: event.start,
            end: event.end,
            all_day: event.all_day,
            calendar: calendar.name.clone(),
            colour: calendar.colour,
        })
    });
    events.collect()
}

#[tauri::command(async)]
pub fn add_calendar(calendars: State<Calendars>, link: String) -> Result<CalendarsView> {
    calendars.0.add(&link)?;
    Ok(calendars.0.view())
}

#[tauri::command(async)]
pub fn change_calendar(
    calendars: State<Calendars>,
    id: u64,
    name: String,
    colour: u8,
) -> Result<CalendarsView> {
    calendars.0.change(id, &name, colour)?;
    Ok(calendars.0.view())
}

/// Forgets a calendar, its link and its events.
#[tauri::command(async)]
pub fn remove_calendar(calendars: State<Calendars>, id: u64) -> Result<CalendarsView> {
    calendars.0.remove(id)?;
    Ok(calendars.0.view())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let id = std::process::id();
        let folder = std::env::temp_dir().join(format!("fluxdock-test-{id}-calendars-{name}"));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn event(start: i64, all_day: bool) -> Event {
        Event {
            title: format!("e{start}"),
            start,
            end: start + 30,
            all_day,
        }
    }

    fn calendar(id: u64) -> Calendar {
        Calendar {
            id,
            name: format!("c{id}"),
            colour: id as u8,
            link: format!("https://a.com/secret{id}"),
            events: Vec::new(),
            updated_at: 0,
            problem: None,
            due: 0,
            failures: 0,
        }
    }

    /// Three calendars that were never read from or written to disk.
    fn three(name: &str) -> Live {
        let mut live = Live::open(folder(name).join("calendars.bin"));
        live.calendars = vec![calendar(1), calendar(2), calendar(3)];
        live
    }

    #[test]
    fn only_web_links_are_taken_and_webcal_means_https() {
        let google = "https://calendar.google.com/calendar/ical/x/private-y/basic.ics";
        assert_eq!(read_link(google).as_deref(), Some(google));
        assert_eq!(
            read_link("  webcal://p01.example.com/a.ics ").as_deref(),
            Some("https://p01.example.com/a.ics")
        );
        assert_eq!(
            read_link("HTTPS://Example.com/x").as_deref(),
            Some("https://Example.com/x")
        );
        for wrong in [
            "",
            "http://example.com/a.ics",
            "file:///C:/x.ics",
            "https://",
            "https:///x",
            "call mum at 6",
            "https://a b.com",
            "javascript:alert(1)",
            "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}",
        ] {
            assert_eq!(read_link(wrong), None, "{wrong}");
        }
        let long = format!("https://e.com/{}", "a".repeat(LONGEST_LINK));
        assert_eq!(read_link(&long), None);
    }

    #[test]
    fn a_calendar_without_a_name_is_named_after_where_it_comes_from() {
        assert_eq!(name_for("https://calendar.google.com/x"), "Google Calendar");
        assert_eq!(name_for("https://outlook.live.com/owa/x"), "Outlook");
        assert_eq!(name_for("https://outlook.office365.com/x"), "Outlook");
        assert_eq!(name_for("https://notgoogle.com/x"), "Calendar");
    }

    #[test]
    fn links_are_stored_encrypted_and_never_shown() {
        let folder = folder("stored");
        let path = folder.join("calendars.bin");
        let mut live = Live::open(path.clone());
        live.replace(vec![calendar(1)]).unwrap();
        let data = fs::read(&path).unwrap();
        assert!(!data.windows(6).any(|part| part == b"secret"));
        let again = Live::open(path.clone());
        assert_eq!(again.calendars[0].link, "https://a.com/secret1");
        let view = serde_json::to_string(&again.calendars[0].view()).unwrap();
        assert!(view.contains("a.com") && !view.contains("secret"), "{view}");
        live.replace(Vec::new()).unwrap();
        assert!(!path.exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_failed_attempt_is_repeated_soon_and_less_often_each_time() {
        let minutes: Vec<u64> = (0..=6).map(|times| wait_after(times) / MINUTE).collect();
        assert_eq!(minutes, [30, 1, 2, 4, 8, 16, 30]);
        assert_eq!(wait_after(u32::MAX), INTERVAL);
    }

    #[test]
    fn what_was_fetched_goes_where_it_belongs() {
        let mut live = three("fetched");
        let now = 1_800_000_000_000;
        live.take_in(
            vec![(1, Ok(vec![event(10, false)])), (2, Ok(Vec::new()))],
            now,
        );
        assert_eq!(live.calendars[0].due, now + INTERVAL);
        // The second was removed meanwhile, and the first cannot be read now.
        live.calendars.remove(1);
        let fetched = vec![
            (1, Err(Error::Unreachable)),
            (2, Ok(vec![event(20, false)])),
            (3, Ok(vec![event(30, false)])),
        ];
        live.take_in(fetched, now + 1);
        let starts = |calendar: &Calendar| calendar.events.iter().map(|e| e.start).collect();
        let starts: Vec<Vec<i64>> = live.calendars.iter().map(starts).collect();
        assert_eq!(starts, [[10], [30]]);
        assert!(live.calendars[0].problem.is_some());
        // Only the one that failed is asked again soon.
        let due = |live: &Live| live.calendars.iter().map(|c| c.due).collect::<Vec<_>>();
        assert_eq!(due(&live), [now + 1 + RETRY, now + 1 + INTERVAL]);
        let first = &live.calendars[0];
        assert!(first.is_due(first.due) && !first.is_due(now + 2) && first.is_due(5));
        let ids = |links: Vec<(u64, String)>| links.iter().map(|(id, _)| *id).collect::<Vec<_>>();
        assert_eq!(ids(live.take_due(true, now + 1 + RETRY)), [1]);
        assert_eq!(ids(live.take_due(true, now + 1 + INTERVAL)), [1, 3]);
    }

    #[test]
    fn without_reminders_only_who_looks_is_worth_asking_for() {
        let mut live = three("looked-at");
        assert!(live.take_due(false, 1000).is_empty());
        live.looked_at = true;
        assert_eq!(live.take_due(false, 1000).len(), 3);
        assert!(live.take_due(false, 1000).is_empty());
    }

    #[test]
    fn what_began_unseen_is_told_of_for_a_few_minutes() {
        let mut live = three("late");
        live.calendars[0].events = vec![event(990, false), event(997, false), event(1005, false)];
        let soon = live.take_soon(1000 * 60).unwrap();
        assert_eq!((soon.start, soon.more), (997, 1));
        assert_eq!(live.take_soon(1001 * 60), None);
    }

    #[test]
    fn each_event_is_told_of_once_within_ten_minutes_of_its_start() {
        let mut live = three("soon");
        live.calendars[0].events = vec![event(990, false), event(1000, false), event(1003, true)];
        live.calendars[1].events = vec![event(1005, false), event(1011, false)];
        live.calendars[2].events = vec![event(1005, false), event(1008, false)];
        let clock = 1000 * 60;
        let soon = live.take_soon(clock).unwrap();
        // The one that begins right now as well.
        assert_eq!((soon.start, soon.colour, soon.more), (1000, 1, 2));
        assert_eq!(live.take_soon(clock), None);
        assert_eq!(live.next_notice(clock), Some(60));
        let soon = live.take_soon(clock + 60).unwrap();
        assert_eq!((soon.start, soon.more), (1011, 0));
        assert_eq!(live.next_notice(clock + 60), None);
    }

    #[test]
    fn the_same_link_twice_or_one_too_many_is_refused() {
        let mut live = three("room");
        assert!(live.room_for("https://a.com/secret2").is_err());
        assert!(live.room_for("https://a.com/other").is_ok());
        assert_eq!(live.free_colour(), 0);
        live.calendars.extend((4..=8).map(calendar));
        assert!(live.room_for("https://a.com/other").is_err());
    }

    #[test]
    #[ignore = "asks Google for its public calendar of holidays"]
    fn reads_a_public_calendar() {
        let link = "webcal://calendar.google.com/calendar/ical/en.uk%23holiday%40group.v.calendar.google.com/public/basic.ics";
        let link = read_link(link).unwrap();
        let (name, events) = fetch(&link, clock::now()).unwrap();
        println!("{name:?}: {} events", events.len());
        assert!(!events.is_empty() && events.iter().all(|event| event.all_day));
        // A page is no calendar, even behind a redirect.
        let page = fetch("https://calendar.google.com/", clock::now());
        assert!(matches!(page, Err(Error::Told(_) | Error::BadAnswer)));
    }
}
